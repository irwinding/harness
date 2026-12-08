use crate::agents::{
    model::{AgentError, AgentStatus, PromptText, StartTurnResponse},
    repo, tools,
};
use crate::runtime::{
    CodexRuntime, RuntimeError, ThreadHistory, ThreadStartConfig, TurnOptions, WorkstreamEvent,
};
use crate::shared;
use crate::workstreams::{repo as workstreams_repo, service as workstreams_service};
use rusqlite::Connection;
use std::sync::{Arc, Mutex};

pub async fn start_turn(
    db: &Arc<Mutex<Connection>>,
    runtime: &dyn CodexRuntime,
    agent_id: &str,
    prompt: PromptText,
    options: TurnOptions,
) -> Result<StartTurnResponse, AgentError> {
    let (agent, ws, permissions) = {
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

        (agent, ws, permissions)
    };

    runtime.publish_event(
        &agent.workstream_id,
        WorkstreamEvent::AgentStatus {
            workstream_id: agent.workstream_id.clone(),
            agent_id: agent.id.clone(),
            status: AgentStatus::Running,
        },
    );

    let (cwd, shared_workspace_path, writable_roots) =
        workstreams_service::resolve_workstream_paths(&ws);
    let config = if agent.role_name == "orchestrator" {
        let models = runtime.list_models().await.unwrap_or_default();
        let dev_instructions = workstreams_service::orchestrator_developer_instructions(
            &agent.workstream_id,
            &shared_workspace_path,
            ws.repo_path.as_deref(),
            &models,
        );
        ThreadStartConfig::for_agent(cwd, writable_roots, &permissions, Some(dev_instructions))
            .with_dynamic_tools(vec![tools::spawn_worker_tool_spec()])
    } else {
        ThreadStartConfig::for_agent(cwd, writable_roots, &permissions, None)
    };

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
