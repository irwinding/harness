use super::model::{
    ApprovalDecision, CreateWorkstreamResponse, RepoPath, ResolveApprovalResponse, Workstream,
    WorkstreamError, WorkstreamName, WorkstreamStatus, WorkstreamUpdate,
};
use super::repo;
use crate::agents::{
    model::{Agent, AgentStatus, format_available_models_section},
    repo as agents_repo,
    tools::spawn_worker_tool_spec,
};
use crate::runtime::{CodexRuntime, ModelOption, RuntimeError, ThreadStartConfig};
use crate::shared;
use rusqlite::Connection;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub fn resolve_workstream_paths(workstream: &Workstream) -> (String, String, Vec<String>) {
    let canonical_workspace = fs::canonicalize(&workstream.workspace_path)
        .unwrap_or_else(|_| PathBuf::from(&workstream.workspace_path))
        .to_string_lossy()
        .into_owned();

    match &workstream.repo_path {
        Some(repo_path) => {
            let canonical_repo = fs::canonicalize(repo_path)
                .unwrap_or_else(|_| PathBuf::from(repo_path))
                .to_string_lossy()
                .into_owned();
            let writable_roots = if canonical_repo == canonical_workspace {
                Vec::new()
            } else {
                vec![canonical_workspace.clone()]
            };
            (canonical_repo, canonical_workspace, writable_roots)
        }
        None => (canonical_workspace.clone(), canonical_workspace, Vec::new()),
    }
}

pub fn orchestrator_developer_instructions(
    workstream_id: &str,
    shared_workspace_path: &str,
    repo_path: Option<&str>,
    models: &[ModelOption],
) -> String {
    let base = match repo_path {
        Some(repo) => format!(
            "You are the orchestrator agent for workstream {workstream_id}. \
             Your working directory is the anchored repository at {repo}. \
             Your workstream Shared File Space is at {shared_workspace_path} — store shared plans, \
             hand-offs, and scratch artifacts there instead of polluting the repository. \
             When parallel read-only inspection, research, or scoped analysis helps, call the `spawn_worker` tool \
             with a short worker `name`, focused `prompt`, and optional `model` and `effort`."
        ),
        None => format!(
            "You are the orchestrator agent for workstream {workstream_id}. \
             You have read/write access to this workstream's Shared File Space at {shared_workspace_path}. \
             When parallel read-only inspection, research, or scoped analysis helps, call the `spawn_worker` tool \
             with a short worker `name`, focused `prompt`, and optional `model` and `effort`."
        ),
    };

    let routing = "\n\nWorker model and reasoning effort routing:\n\
        - Quick lookups, searches, simple checks: faster/lighter model + `low` or `medium` effort\n\
        - Standard scoped implementation or analysis: default/mid model + `medium` or `high` effort\n\
        - Complex debugging, multi-file reasoning, architecture: strongest model + `high` or `xhigh` effort";

    match format_available_models_section(models) {
        Some(models_section) => format!("{base}{routing}\n\n{models_section}"),
        None => format!("{base}{routing}"),
    }
}

pub fn create_workstream(
    conn: &mut Connection,
    workspaces_dir: &Path,
    name: WorkstreamName,
    repo_path: RepoPath,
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
        repo_path: Some(repo_path.into_inner()),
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

pub async fn create_workstream_with_runtime(
    db: &Arc<Mutex<Connection>>,
    runtime: &dyn CodexRuntime,
    workspaces_dir: &Path,
    name: WorkstreamName,
    repo_path: RepoPath,
) -> Result<CreateWorkstreamResponse, WorkstreamError> {
    let (mut created, permissions) = {
        let mut conn = db.lock().unwrap();
        let created = create_workstream(&mut conn, workspaces_dir, name, repo_path)?;
        let permissions = agents_repo::list_permissions(&conn, &created.orchestrator.id)
            .map_err(|e| WorkstreamError::Internal(e.to_string()))?;
        (created, permissions)
    };

    let (cwd, shared_workspace_path, writable_roots) =
        resolve_workstream_paths(&created.workstream);
    let models = runtime.list_models().await.unwrap_or_default();

    let config = ThreadStartConfig::for_agent(
        cwd,
        writable_roots,
        &permissions,
        Some(orchestrator_developer_instructions(
            &created.workstream.id,
            &shared_workspace_path,
            created.workstream.repo_path.as_deref(),
            &models,
        )),
    )
    .with_dynamic_tools(vec![spawn_worker_tool_spec()]);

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
