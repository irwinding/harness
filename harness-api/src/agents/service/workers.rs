use crate::agents::{
    model::{
        Agent, AgentError, AgentName, AgentStatus, PromptText, SpawnedWorker,
        resolve_worker_turn_options,
    },
    repo,
};
use crate::runtime::{CodexRuntime, ThreadItemView, ThreadStartConfig, WorkstreamEvent};
use crate::shared;
use crate::workstreams::{repo as workstreams_repo, service as workstreams_service};
use rusqlite::Connection;
use std::sync::{Arc, Mutex};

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
    requested_model: Option<String>,
    requested_effort: Option<String>,
) -> Result<SpawnedWorker, AgentError> {
    let (mut worker, ws, permissions) = {
        let conn = db.lock().unwrap();
        let worker = spawn_worker(&conn, workstream_id, name)?;
        let ws = workstreams_repo::find_by_id(&conn, workstream_id)
            .map_err(|e| AgentError::Internal(e.to_string()))?
            .ok_or(AgentError::WorkstreamNotFound)?;
        let permissions = repo::list_permissions(&conn, &worker.id)
            .map_err(|e| AgentError::Internal(e.to_string()))?;
        (worker, ws, permissions)
    };

    let available_models = runtime.list_models().await.unwrap_or_default();
    let turn_options = resolve_worker_turn_options(
        requested_model.as_deref(),
        requested_effort.as_deref(),
        &available_models,
    );

    let (cwd, _, writable_roots) = workstreams_service::resolve_workstream_paths(&ws);
    // Workers never receive dynamicTools (spawn_worker is orchestrator-only).
    let config = ThreadStartConfig::for_agent(cwd, writable_roots, &permissions, None);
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

    let mut turn_id = None;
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

        match runtime
            .start_turn(
                workstream_id,
                &worker.id,
                &thread_id,
                prompt_text.as_str(),
                turn_options.clone(),
            )
            .await
        {
            Ok(started_turn_id) => {
                let now = shared::now_utc();
                let user_item = ThreadItemView {
                    id: format!("user-{started_turn_id}"),
                    kind: "user_message".to_string(),
                    text: Some(prompt_text.as_str().to_string()),
                    command: None,
                    status: None,
                    output: None,
                };
                {
                    let conn = db.lock().unwrap();
                    let _ = repo::upsert_turn(
                        &conn,
                        &started_turn_id,
                        &worker.id,
                        &thread_id,
                        "running",
                        &now,
                    );
                    let _ = repo::upsert_turn_item(
                        &conn,
                        &started_turn_id,
                        &worker.id,
                        &user_item,
                        &now,
                    );
                }
                turn_id = Some(started_turn_id);
            }
            Err(err) => {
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
    }

    Ok(SpawnedWorker {
        agent: worker,
        turn_id,
        model: turn_options.model,
        effort: turn_options.effort,
    })
}
