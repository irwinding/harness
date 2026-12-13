use crate::agents::{
    model::{
        AgentError, AgentStatus, InterruptTurnResponse, PromptText, StartTurnResponse,
        merge_thread_turns,
    },
    repo, tools,
};
use crate::runtime::{
    CodexRuntime, RuntimeError, ThreadHistory, ThreadItemView, ThreadStartConfig, TurnOptions,
    WorkstreamEvent,
};
use crate::shared;
use crate::workstreams::{repo as workstreams_repo, service as workstreams_service};
use rusqlite::Connection;
use std::sync::{Arc, Mutex};

fn should_fallback_to_new_thread(err: &RuntimeError) -> bool {
    match err {
        RuntimeError::ThreadNotLoaded => true,
        RuntimeError::ProtocolError(msg) => {
            let lower = msg.to_ascii_lowercase();
            lower.contains("no rollout found")
                || lower.contains("thread not loaded")
                || lower.contains("thread is not loaded")
                || lower.contains("thread not found")
        }
        _ => false,
    }
}

fn persist_started_turn(
    db: &Arc<Mutex<Connection>>,
    agent_id: &str,
    thread_id: &str,
    turn_id: &str,
    prompt: &str,
) {
    let now = shared::now_utc();
    let user_item = ThreadItemView {
        id: format!("user-{turn_id}"),
        kind: "user_message".to_string(),
        text: Some(prompt.to_string()),
        command: None,
        status: None,
        output: None,
    };
    let conn = db.lock().unwrap();
    let _ = repo::upsert_turn(&conn, turn_id, agent_id, thread_id, "running", &now);
    let _ = repo::upsert_turn_item(&conn, turn_id, agent_id, &user_item, &now);
}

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

        let ws = workstreams_repo::find_by_id(&conn, &agent.workstream_id)
            .map_err(|e| AgentError::Internal(e.to_string()))?
            .ok_or(AgentError::WorkstreamNotFound)?;

        let permissions = repo::list_permissions(&conn, &agent.id)
            .map_err(|e| AgentError::Internal(e.to_string()))?;

        (agent, ws, permissions)
    };

    if agent.status == AgentStatus::Running {
        let Some(tid) = agent.thread_id.clone() else {
            return Err(AgentError::Conflict);
        };
        match runtime
            .steer_turn(&agent.workstream_id, &agent.id, &tid, prompt.as_str())
            .await
        {
            Ok(turn_id) => {
                return Ok(StartTurnResponse {
                    agent_id: agent.id,
                    thread_id: tid,
                    turn_id,
                    status: AgentStatus::Running,
                });
            }
            Err(RuntimeError::NoActiveTurn) => {
                // Active turn already completed; fall through cleanly to start a new turn.
            }
            Err(err) => {
                return Err(AgentError::Internal(err.to_string()));
            }
        }
    }

    {
        let now = shared::now_utc();
        let conn = db.lock().unwrap();
        repo::update_status(&conn, &agent.id, AgentStatus::Running, &now)
            .map_err(|e| AgentError::Internal(e.to_string()))?;
    }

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
        );
        ThreadStartConfig::for_agent(cwd, writable_roots, &permissions, Some(dev_instructions))
            .with_dynamic_tools(vec![tools::spawn_worker_tool_spec(&models)])
    } else {
        ThreadStartConfig::for_agent(cwd, writable_roots, &permissions, None)
    };

    let mut options = options;
    options.writable_roots = config.writable_roots.clone();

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
                    .resume_thread(
                        &agent.workstream_id,
                        &agent.id,
                        &existing_tid,
                        config.clone(),
                    )
                    .await
                {
                    Ok(resumed_tid) => {
                        if resumed_tid != existing_tid {
                            let now = shared::now_utc();
                            let conn = db.lock().unwrap();
                            let _ = repo::update_thread_id(&conn, &agent.id, &resumed_tid, &now);
                        }
                        runtime
                            .start_turn(
                                &agent.workstream_id,
                                &agent.id,
                                &resumed_tid,
                                prompt.as_str(),
                                options,
                            )
                            .await
                            .map(|turn_id| (resumed_tid, turn_id))
                    }
                    Err(resume_err) if should_fallback_to_new_thread(&resume_err) => {
                        match runtime
                            .start_thread(&agent.workstream_id, &agent.id, config)
                            .await
                        {
                            Ok(new_tid) => {
                                let now = shared::now_utc();
                                {
                                    let conn = db.lock().unwrap();
                                    let _ =
                                        repo::update_thread_id(&conn, &agent.id, &new_tid, &now);
                                }
                                runtime
                                    .start_turn(
                                        &agent.workstream_id,
                                        &agent.id,
                                        &new_tid,
                                        prompt.as_str(),
                                        options,
                                    )
                                    .await
                                    .map(|turn_id| (new_tid, turn_id))
                            }
                            Err(e) => Err(e),
                        }
                    }
                    Err(e) => Err(e),
                }
            }
            Err(e) => Err(e),
        },
    };

    match outcome {
        Ok((thread_id, turn_id)) => {
            persist_started_turn(db, &agent.id, &thread_id, &turn_id, prompt.as_str());
            Ok(StartTurnResponse {
                agent_id: agent.id,
                thread_id,
                turn_id,
                status: AgentStatus::Running,
            })
        }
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

pub async fn interrupt_turn(
    db: &Arc<Mutex<Connection>>,
    runtime: &dyn CodexRuntime,
    agent_id: &str,
) -> Result<InterruptTurnResponse, AgentError> {
    let agent = {
        let conn = db.lock().unwrap();
        repo::find_by_id(&conn, agent_id)
            .map_err(|e| AgentError::Internal(e.to_string()))?
            .ok_or(AgentError::AgentNotFound)?
    };

    let mut next_status = agent.status;
    let should_mark_idle = match agent.thread_id.as_deref() {
        Some(thread_id) => match runtime
            .interrupt_turn(&agent.workstream_id, thread_id)
            .await
        {
            Ok(()) => false,
            Err(RuntimeError::NoActiveTurn) => agent.status == AgentStatus::Running,
            Err(err) => return Err(AgentError::Internal(err.to_string())),
        },
        None => agent.status == AgentStatus::Running,
    };

    if should_mark_idle {
        let now = shared::now_utc();
        {
            let conn = db.lock().unwrap();
            let _ = repo::update_status(&conn, &agent.id, AgentStatus::Idle, &now);
        }
        next_status = AgentStatus::Idle;
        runtime.publish_event(
            &agent.workstream_id,
            WorkstreamEvent::AgentStatus {
                workstream_id: agent.workstream_id.clone(),
                agent_id: agent.id.clone(),
                status: AgentStatus::Idle,
            },
        );
    }

    Ok(InterruptTurnResponse {
        agent_id: agent.id,
        status: next_status,
    })
}

pub async fn get_agent_thread(
    db: &Arc<Mutex<Connection>>,
    runtime: &dyn CodexRuntime,
    agent_id: &str,
) -> Result<ThreadHistory, AgentError> {
    let (agent, persisted_turns) = {
        let conn = db.lock().unwrap();
        let agent = repo::find_by_id(&conn, agent_id)
            .map_err(|e| AgentError::Internal(e.to_string()))?
            .ok_or(AgentError::AgentNotFound)?;
        let persisted_turns = repo::list_turns_for_agent(&conn, &agent.id)
            .map_err(|e| AgentError::Internal(e.to_string()))?;
        (agent, persisted_turns)
    };

    let Some(thread_id) = agent.thread_id else {
        return Ok(ThreadHistory {
            agent_id: agent.id,
            thread_id: None,
            turns: Vec::new(),
        });
    };

    let (resolved_thread_id, live_turns) = match runtime
        .read_thread(&agent.workstream_id, &agent.id, &thread_id)
        .await
    {
        Ok(history) => (history.thread_id.or(Some(thread_id)), history.turns),
        Err(RuntimeError::ThreadNotLoaded) => (Some(thread_id), Vec::new()),
        Err(e) => return Err(AgentError::Internal(e.to_string())),
    };

    let turns = merge_thread_turns(persisted_turns, live_turns);
    Ok(ThreadHistory {
        agent_id: agent.id,
        thread_id: resolved_thread_id,
        turns,
    })
}
