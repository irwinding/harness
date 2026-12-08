use super::model::{
    ApprovalDecision, CreateWorkstreamResponse, ResolveApprovalResponse, WorkspacePath, Workstream,
    WorkstreamError, WorkstreamName, WorkstreamStatus, WorkstreamUpdate,
};
use super::repo;
use crate::agents::{
    model::{Agent, AgentStatus},
    repo as agents_repo,
};
use crate::runtime::{CodexRuntime, RuntimeError, ThreadStartConfig};
use crate::shared;
use rusqlite::Connection;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub fn orchestrator_developer_instructions(workstream_id: &str) -> String {
    format!(
        "You are the orchestrator agent for workstream {workstream_id}. \
         You have read/write access to this workstream's isolated workspace. \
         When parallel read-only inspection or research helps, call the `spawn_worker` MCP tool \
         with a short worker `name` and focused `prompt`."
    )
}

pub fn create_workstream(
    conn: &mut Connection,
    workspaces_dir: &Path,
    name: WorkstreamName,
    workspace_path: Option<WorkspacePath>,
) -> Result<CreateWorkstreamResponse, WorkstreamError> {
    let ws_id = shared::new_id();
    let orch_id = shared::new_id();
    let now = shared::now_utc();
    let (workspace_path, created_scratchpad) = match workspace_path {
        Some(anchored) => (anchored.into_inner(), false),
        None => {
            let path = workspaces_dir.join(&ws_id).to_string_lossy().into_owned();
            fs::create_dir_all(&path).map_err(|e| WorkstreamError::Internal(e.to_string()))?;
            (path, true)
        }
    };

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
        if created_scratchpad {
            let _ = fs::remove_dir(&workspace_path);
        }
        return Err(WorkstreamError::Internal(e.to_string()));
    }

    Ok(CreateWorkstreamResponse {
        workstream,
        orchestrator,
    })
}

pub async fn create_workstream_with_runtime(
    db: &Arc<Mutex<Connection>>,
    runtime: &dyn CodexRuntime,
    workspaces_dir: &Path,
    name: WorkstreamName,
    workspace_path: Option<WorkspacePath>,
) -> Result<CreateWorkstreamResponse, WorkstreamError> {
    let (mut created, permissions) = {
        let mut conn = db.lock().unwrap();
        let created = create_workstream(&mut conn, workspaces_dir, name, workspace_path)?;
        let permissions = agents_repo::list_permissions(&conn, &created.orchestrator.id)
            .map_err(|e| WorkstreamError::Internal(e.to_string()))?;
        (created, permissions)
    };

    let cwd = fs::canonicalize(&created.workstream.workspace_path)
        .unwrap_or_else(|_| PathBuf::from(&created.workstream.workspace_path))
        .to_string_lossy()
        .into_owned();

    let config = ThreadStartConfig::for_agent(
        cwd,
        &permissions,
        Some(orchestrator_developer_instructions(&created.workstream.id)),
    );

    let thread_id = runtime
        .start_thread(&created.workstream.id, &created.orchestrator.id, config)
        .await
        .map_err(|e| WorkstreamError::Internal(e.to_string()))?;

    let now = shared::now_utc();
    {
        let conn = db.lock().unwrap();
        agents_repo::update_thread_id(&conn, &created.orchestrator.id, &thread_id, &now)
            .map_err(|e| WorkstreamError::Internal(e.to_string()))?;
    }

    created.orchestrator.thread_id = Some(thread_id);
    created.orchestrator.updated_at = now;
    Ok(created)
}

pub fn list_workstreams(
    conn: &Connection,
    include_archived: bool,
) -> Result<Vec<Workstream>, WorkstreamError> {
    repo::list_all(conn, include_archived).map_err(|e| WorkstreamError::Internal(e.to_string()))
}

pub fn get_workstream(conn: &Connection, id: &str) -> Result<Workstream, WorkstreamError> {
    repo::find_by_id(conn, id)
        .map_err(|e| WorkstreamError::Internal(e.to_string()))?
        .ok_or(WorkstreamError::NotFound)
}

pub async fn update_workstream(
    db: &Arc<Mutex<Connection>>,
    runtime: &dyn CodexRuntime,
    id: &str,
    update: WorkstreamUpdate,
) -> Result<Workstream, WorkstreamError> {
    let now = shared::now_utc();
    let name = update.name.map(WorkstreamName::into_inner);
    let should_shutdown = update.status == Some(WorkstreamStatus::Archived);

    let updated = {
        let conn = db.lock().unwrap();
        repo::update(&conn, id, name.as_deref(), update.status, &now)
            .map_err(|e| WorkstreamError::Internal(e.to_string()))?
            .ok_or(WorkstreamError::NotFound)?
    };

    if should_shutdown {
        runtime.shutdown_workstream(id).await;
    }

    Ok(updated)
}

pub async fn resolve_approval(
    db: &Arc<Mutex<Connection>>,
    runtime: &dyn CodexRuntime,
    workstream_id: &str,
    request_id: &str,
    decision: ApprovalDecision,
) -> Result<ResolveApprovalResponse, WorkstreamError> {
    {
        let conn = db.lock().unwrap();
        get_workstream(&conn, workstream_id)?;
    }

    runtime
        .resolve_approval(workstream_id, request_id, decision.kind())
        .await
        .map_err(|err| match err {
            RuntimeError::ApprovalNotFound => WorkstreamError::ApprovalNotFound,
            other => WorkstreamError::Internal(other.to_string()),
        })?;

    Ok(ResolveApprovalResponse {
        request_id: request_id.to_string(),
        decision: decision.as_str().to_string(),
    })
}
