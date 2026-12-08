pub mod conversation;
pub mod workers;

pub use conversation::*;
pub use workers::*;

use super::model::{Agent, AgentDetail, AgentError};
use super::repo;
use crate::runtime::{CodexRuntime, ModelOption};
use rusqlite::Connection;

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
