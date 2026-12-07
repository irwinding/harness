use super::model::{Agent, AgentDetail, AgentError, AgentName, AgentStatus};
use super::repo;
use crate::shared;
use rusqlite::Connection;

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
