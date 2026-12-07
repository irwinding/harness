use super::model::{
    CreateWorkstreamResponse, Workstream, WorkstreamError, WorkstreamName, WorkstreamStatus,
};
use super::repo;
use crate::agents::model::{Agent, AgentStatus};
use crate::shared;
use rusqlite::Connection;
use std::fs;
use std::path::Path;

pub fn create_workstream(
    conn: &mut Connection,
    workspaces_dir: &Path,
    name: WorkstreamName,
) -> Result<CreateWorkstreamResponse, WorkstreamError> {
    let ws_id = shared::new_id();
    let orch_id = shared::new_id();
    let now = shared::now_utc();
    let workspace_path = workspaces_dir.join(&ws_id).to_string_lossy().into_owned();

    fs::create_dir_all(&workspace_path).map_err(|e| WorkstreamError::Internal(e.to_string()))?;

    let workstream = Workstream {
        id: ws_id.clone(),
        name: name.into_inner(),
        workspace_path: workspace_path.clone(),
        status: WorkstreamStatus::Active,
        created_at: now.clone(),
        updated_at: now.clone(),
    };

    let orchestrator = Agent {
        id: orch_id,
        workstream_id: ws_id,
        parent_agent_id: None,
        name: "orchestrator".to_string(),
        role_name: "orchestrator".to_string(),
        thread_id: None,
        status: AgentStatus::Idle,
        created_at: now.clone(),
        updated_at: now,
    };

    if let Err(e) = repo::insert_with_orchestrator(conn, &workstream, &orchestrator) {
        let _ = fs::remove_dir(&workspace_path);
        return Err(WorkstreamError::Internal(e.to_string()));
    }

    Ok(CreateWorkstreamResponse {
        workstream,
        orchestrator,
    })
}

pub fn list_workstreams(conn: &Connection) -> Result<Vec<Workstream>, WorkstreamError> {
    repo::list_all(conn).map_err(|e| WorkstreamError::Internal(e.to_string()))
}

pub fn get_workstream(conn: &Connection, id: &str) -> Result<Workstream, WorkstreamError> {
    repo::find_by_id(conn, id)
        .map_err(|e| WorkstreamError::Internal(e.to_string()))?
        .ok_or(WorkstreamError::NotFound)
}
