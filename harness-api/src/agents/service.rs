use super::model::{
    Agent, AgentDetail, AgentError, AgentName, AgentStatus, PromptText, StartTurnResponse,
};
use super::repo;
use crate::runtime::{
    CodexRuntime, ModelOption, RuntimeError, ThreadHistory, ThreadStartConfig, TurnOptions,
    WorkstreamEvent,
};
use crate::shared;
use crate::workstreams::{repo as workstreams_repo, service as workstreams_service};
use rusqlite::Connection;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

fn resolve_cwd(workspace_path: &str) -> String {
    fs::canonicalize(workspace_path)
        .unwrap_or_else(|_| PathBuf::from(workspace_path))
        .to_string_lossy()
        .into_owned()
}

pub fn spawn_worker(
    conn: &Connection,
    workstream_id: &str,
    name: AgentName,
) -> Result<Agent, AgentError> {
    let orch_id = repo::find_orchestrator_id(conn, workstream_id)
        .map_err(|e| AgentError::Internal(e.to_string()))?
        .ok_or(AgentError::WorkstreamNotFound)?;

    let can_spawn = repo::has_permission(conn, &orch_id, "worker:spawn")
        .map_err(|e| AgentError::Internal(e.to_string()))?;
    if !can_spawn {
        return Err(AgentError::Forbidden);
    }

    let now = shared::now_utc();
    let worker = Agent {
        id: shared::new_id(),
        workstream_id: workstream_id.to_string(),
        parent_agent_id: Some(orch_id),
        name: name.into_inner(),
        role_name: "worker".to_string(),
        thread_id: None,
        status: AgentStatus::Idle,
        created_at: now.clone(),
        updated_at: now,
    };

    repo::insert(conn, &worker).map_err(|e| AgentError::Internal(e.to_string()))?;
    Ok(worker)
}

pub async fn spawn_worker_with_runtime(
    db: &Arc<Mutex<Connection>>,
    runtime: &dyn CodexRuntime,
    workstream_id: &str,
    name: AgentName,
    prompt: Option<PromptText>,
) -> Result<Agent, AgentError> {
    let (mut worker, workspace_path, permissions) = {
        let conn = db.lock().unwrap();
        let worker = spawn_worker(&conn, workstream_id, name)?;
        let ws = workstreams_repo::find_by_id(&conn, workstream_id)
            .map_err(|e| AgentError::Internal(e.to_string()))?
            .ok_or(AgentError::WorkstreamNotFound)?;
        let permissions = repo::list_permissions(&conn, &worker.id)
            .map_err(|e| AgentError::Internal(e.to_string()))?;
        (worker, ws.workspace_path, permissions)
    };

    let config = ThreadStartConfig::for_agent(resolve_cwd(&workspace_path), &permissions, None);
    let thread_id = runtime
        .start_thread(workstream_id, &worker.id, config)
        .await
        .map_err(|e| AgentError::Internal(e.to_string()))?;

    let now = shared::now_utc();
    {
        let conn = db.lock().unwrap();
        repo::update_thread_id(&conn, &worker.id, &thread_id, &now)
            .map_err(|e| AgentError::Internal(e.to_string()))?;
    }
    worker.thread_id = Some(thread_id.clone());
    worker.updated_at = now;

    runtime.publish_event(
        workstream_id,
        WorkstreamEvent::AgentSpawned {
            workstream_id: workstream_id.to_string(),
            agent: worker.clone(),
        },
    );

    if let Some(prompt_text) = prompt {
        let run_ts = shared::now_utc();
        {
            let conn = db.lock().unwrap();
            repo::update_status(&conn, &worker.id, AgentStatus::Running, &run_ts)
                .map_err(|e| AgentError::Internal(e.to_string()))?;
        }
        worker.status = AgentStatus::Running;
        worker.updated_at = run_ts;

        runtime.publish_event(
            workstream_id,
            WorkstreamEvent::AgentStatus {
                workstream_id: workstream_id.to_string(),
                agent_id: worker.id.clone(),
                status: AgentStatus::Running,
            },
        );

        if let Err(err) = runtime
            .start_turn(
                workstream_id,
                &worker.id,
                &thread_id,
                prompt_text.as_str(),
                TurnOptions::default(),
            )
            .await
        {
            let err_ts = shared::now_utc();
            {
                let conn = db.lock().unwrap();
                let _ = repo::update_status(&conn, &worker.id, AgentStatus::Error, &err_ts);
            }
            runtime.publish_event(
                workstream_id,
                WorkstreamEvent::AgentStatus {
                    workstream_id: workstream_id.to_string(),
                    agent_id: worker.id.clone(),
                    status: AgentStatus::Error,
                },
            );
            return Err(AgentError::Internal(err.to_string()));
        }
    }

    Ok(worker)
}

pub fn list_by_workstream(
    conn: &Connection,
    workstream_id: &str,
) -> Result<Vec<Agent>, AgentError> {
    repo::list_by_workstream(conn, workstream_id).map_err(|e| AgentError::Internal(e.to_string()))
}

pub fn get_agent_detail(conn: &Connection, agent_id: &str) -> Result<AgentDetail, AgentError> {
    let agent = repo::find_by_id(conn, agent_id)
        .map_err(|e| AgentError::Internal(e.to_string()))?
        .ok_or(AgentError::AgentNotFound)?;

    let permissions =
        repo::list_permissions(conn, agent_id).map_err(|e| AgentError::Internal(e.to_string()))?;

    Ok(AgentDetail { agent, permissions })
}

pub async fn list_models(runtime: &dyn CodexRuntime) -> Result<Vec<ModelOption>, AgentError> {
    runtime
        .list_models()
        .await
        .map_err(|e| AgentError::Internal(e.to_string()))
}

pub async fn start_turn(
    db: &Arc<Mutex<Connection>>,
    runtime: &dyn CodexRuntime,
    agent_id: &str,
    prompt: PromptText,
    options: TurnOptions,
) -> Result<StartTurnResponse, AgentError> {
    let (agent, workspace_path, permissions) = {
        let conn = db.lock().unwrap();
        let agent = repo::find_by_id(&conn, agent_id)
            .map_err(|e| AgentError::Internal(e.to_string()))?
            .ok_or(AgentError::AgentNotFound)?;

        if agent.status == AgentStatus::Running {
            return Err(AgentError::Conflict);
        }

        let ws = workstreams_repo::find_by_id(&conn, &agent.workstream_id)
            .map_err(|e| AgentError::Internal(e.to_string()))?
            .ok_or(AgentError::WorkstreamNotFound)?;

        let permissions = repo::list_permissions(&conn, &agent.id)
            .map_err(|e| AgentError::Internal(e.to_string()))?;

        let now = shared::now_utc();
        repo::update_status(&conn, &agent.id, AgentStatus::Running, &now)
            .map_err(|e| AgentError::Internal(e.to_string()))?;

        (agent, ws.workspace_path, permissions)
    };

    runtime.publish_event(
        &agent.workstream_id,
        WorkstreamEvent::AgentStatus {
            workstream_id: agent.workstream_id.clone(),
            agent_id: agent.id.clone(),
            status: AgentStatus::Running,
        },
    );

    let dev_instructions = if agent.role_name == "orchestrator" {
        Some(workstreams_service::orchestrator_developer_instructions(
            &agent.workstream_id,
        ))
    } else {
        None
    };
    let config =
        ThreadStartConfig::for_agent(resolve_cwd(&workspace_path), &permissions, dev_instructions);

    let outcome: Result<(String, String), RuntimeError> = match agent.thread_id {
        None => match runtime
            .start_thread(&agent.workstream_id, &agent.id, config)
            .await
        {
            Ok(tid) => {
                let now = shared::now_utc();
                {
                    let conn = db.lock().unwrap();
                    let _ = repo::update_thread_id(&conn, &agent.id, &tid, &now);
                }
                runtime
                    .start_turn(
                        &agent.workstream_id,
                        &agent.id,
                        &tid,
                        prompt.as_str(),
                        options,
                    )
                    .await
                    .map(|turn_id| (tid, turn_id))
            }
            Err(e) => Err(e),
        },
        Some(existing_tid) => match runtime
            .start_turn(
                &agent.workstream_id,
                &agent.id,
                &existing_tid,
                prompt.as_str(),
                options.clone(),
            )
            .await
        {
            Ok(turn_id) => Ok((existing_tid, turn_id)),
            Err(RuntimeError::ThreadNotLoaded) => {
                match runtime
                    .resume_thread(&agent.workstream_id, &agent.id, &existing_tid, config)
                    .await
                {
                    Ok(resumed_tid) => runtime
                        .start_turn(
                            &agent.workstream_id,
                            &agent.id,
                            &resumed_tid,
                            prompt.as_str(),
                            options,
                        )
                        .await
                        .map(|turn_id| (resumed_tid, turn_id)),
                    Err(e) => Err(e),
                }
            }
            Err(e) => Err(e),
        },
    };

    match outcome {
        Ok((thread_id, turn_id)) => Ok(StartTurnResponse {
            agent_id: agent.id,
            thread_id,
            turn_id,
            status: AgentStatus::Running,
        }),
        Err(err) => {
            let now = shared::now_utc();
            {
                let conn = db.lock().unwrap();
                let _ = repo::update_status(&conn, &agent.id, AgentStatus::Error, &now);
            }
            runtime.publish_event(
                &agent.workstream_id,
                WorkstreamEvent::AgentStatus {
                    workstream_id: agent.workstream_id.clone(),
                    agent_id: agent.id,
                    status: AgentStatus::Error,
                },
            );
            Err(AgentError::Internal(err.to_string()))
        }
    }
}

pub async fn get_agent_thread(
    db: &Arc<Mutex<Connection>>,
    runtime: &dyn CodexRuntime,
    agent_id: &str,
) -> Result<ThreadHistory, AgentError> {
    let agent = {
        let conn = db.lock().unwrap();
        repo::find_by_id(&conn, agent_id)
            .map_err(|e| AgentError::Internal(e.to_string()))?
            .ok_or(AgentError::AgentNotFound)?
    };

    let Some(thread_id) = agent.thread_id else {
        return Ok(ThreadHistory {
            agent_id: agent.id,
            thread_id: None,
            turns: Vec::new(),
        });
    };

    runtime
        .read_thread(&agent.workstream_id, &agent.id, &thread_id)
        .await
        .map_err(|e| AgentError::Internal(e.to_string()))
}
