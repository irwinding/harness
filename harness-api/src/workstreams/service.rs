use super::model::{
    ApprovalDecision, CreateWorkstreamResponse, FileContentResponse, FileContentTarget, FileEntry,
    FileEntryKind, FileRoot, ListFilesResponse, MAX_PREVIEW_BYTES, OpenInIdeResponse,
    OpenInIdeTarget, RelativeWorkspacePath, RepoPath, ResolveApprovalResponse, Workstream,
    WorkstreamError, WorkstreamName, WorkstreamStatus, WorkstreamUpdate, decode_file_preview,
    format_relative_path, is_ignored_entry, resolve_contained_abs_path, resolve_shared_path,
};
use super::repo;
use crate::agents::{
    model::{Agent, AgentStatus},
    repo as agents_repo,
    tools::spawn_worker_tool_spec,
};
use crate::runtime::{CodexRuntime, RuntimeError, ThreadStartConfig};
use crate::shared;
use rusqlite::Connection;
use std::cmp::Ordering;
use std::fs;
use std::io::{self, Read};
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
) -> String {
    match repo_path {
        Some(repo) => format!(
            "You are the orchestrator agent for workstream {workstream_id}. \
             Your working directory is the anchored repository at {repo}. \
             Your workstream Shared File Space is at {shared_workspace_path}. \
             Reserve {shared_workspace_path} strictly for curated knowledge and durable documents \
             that the user or other agents will read later: specs, design docs, plans, \
             architecture or research notes, decision records, summaries, hand-offs, and final \
             reports (prefer Markdown). \
             Unless the user explicitly names another destination file, save durable non-repo \
             documents inside {shared_workspace_path} rather than external paths such as global \
             profiles or vaults. \
             Keep repository code changes in {repo}. \
             Never put cloned repositories, scratch or helper scripts, tool or package caches \
             (such as uv-cache, .pytest_cache, .ruff_cache, __pycache__, or node_modules), build \
             outputs, or raw/intermediate data dumps in {shared_workspace_path}; place temporary \
             files, caches, and disposable checkouts in /tmp."
        ),
        None => format!(
            "You are the orchestrator agent for workstream {workstream_id}. \
             Your workstream Shared File Space is at {shared_workspace_path}. \
             Reserve {shared_workspace_path} strictly for curated knowledge and durable documents \
             that the user or other agents will read later: specs, design docs, plans, \
             architecture or research notes, decision records, summaries, hand-offs, and final \
             reports (prefer Markdown). \
             Unless the user explicitly names another destination file, save durable documents \
             inside {shared_workspace_path} rather than external paths such as global profiles or \
             vaults. \
             Never put cloned repositories, scratch or helper scripts, tool or package caches \
             (such as uv-cache, .pytest_cache, .ruff_cache, __pycache__, or node_modules), build \
             outputs, or raw/intermediate data dumps in {shared_workspace_path}; place temporary \
             files, caches, and disposable checkouts in /tmp."
        ),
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
        )),
    )
    .with_dynamic_tools(vec![spawn_worker_tool_spec(&models)]);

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

pub fn list_files(
    conn: &Connection,
    workstream_id: &str,
    rel_path: RelativeWorkspacePath,
) -> Result<ListFilesResponse, WorkstreamError> {
    let workstream = get_workstream(conn, workstream_id)?;
    let (canonical_base, canonical_target) =
        resolve_shared_path(&workstream.workspace_path, &rel_path)?;

    if !canonical_target.is_dir() {
        return Err(WorkstreamError::InvalidFilePath(
            "path is not a directory".to_string(),
        ));
    }

    let read_dir =
        fs::read_dir(&canonical_target).map_err(|e| WorkstreamError::Internal(e.to_string()))?;

    let mut entries: Vec<FileEntry> = Vec::new();
    for entry_result in read_dir {
        let entry = entry_result.map_err(|e| WorkstreamError::Internal(e.to_string()))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_ignored_entry(&name) {
            continue;
        }

        let entry_path = entry.path();
        let Ok(canonical_entry) = fs::canonicalize(&entry_path) else {
            continue;
        };
        if !canonical_entry.starts_with(&canonical_base) {
            continue;
        }
        let Ok(metadata) = fs::metadata(&canonical_entry) else {
            continue;
        };

        let (kind, size) = if metadata.is_dir() {
            (FileEntryKind::Dir, None)
        } else {
            (FileEntryKind::File, Some(metadata.len()))
        };

        entries.push(FileEntry {
            name,
            path: format_relative_path(&canonical_base, &canonical_entry),
            kind,
            size,
        });
    }

    entries.sort_by(|a, b| match (a.kind, b.kind) {
        (FileEntryKind::Dir, FileEntryKind::File) => Ordering::Less,
        (FileEntryKind::File, FileEntryKind::Dir) => Ordering::Greater,
        _ => a
            .name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.name.cmp(&b.name)),
    });

    Ok(ListFilesResponse {
        root: FileRoot::Shared,
        base_path: canonical_base.to_string_lossy().into_owned(),
        path: rel_path.into_inner(),
        entries,
    })
}

pub fn get_file_content(
    conn: &Connection,
    workstream_id: &str,
    target: FileContentTarget,
) -> Result<FileContentResponse, WorkstreamError> {
    let workstream = get_workstream(conn, workstream_id)?;

    let (root, canonical_base, canonical_target) = match target {
        FileContentTarget::RelativeShared(rel) => {
            let (base, file_path) = resolve_shared_path(&workstream.workspace_path, &rel)?;
            (FileRoot::Shared, base, file_path)
        }
        FileContentTarget::Absolute(abs) => resolve_contained_abs_path(
            &workstream.workspace_path,
            workstream.repo_path.as_deref(),
            &abs,
        )?,
    };

    let metadata = fs::metadata(&canonical_target).map_err(|err| {
        if err.kind() == io::ErrorKind::NotFound {
            WorkstreamError::FileNotFound("file not found".to_string())
        } else {
            WorkstreamError::Internal(err.to_string())
        }
    })?;

    if !metadata.is_file() {
        return Err(WorkstreamError::InvalidFilePath(
            "path is not a file".to_string(),
        ));
    }

    let size = metadata.len();
    let file =
        fs::File::open(&canonical_target).map_err(|e| WorkstreamError::Internal(e.to_string()))?;
    let mut buffer = Vec::new();
    file.take((MAX_PREVIEW_BYTES + 1) as u64)
        .read_to_end(&mut buffer)
        .map_err(|e| WorkstreamError::Internal(e.to_string()))?;

    let (truncated, is_binary, content) = decode_file_preview(&buffer, size);

    Ok(FileContentResponse {
        root,
        path: format_relative_path(&canonical_base, &canonical_target),
        abs_path: canonical_target.to_string_lossy().into_owned(),
        size,
        truncated,
        is_binary,
        content,
    })
}

pub async fn open_in_ide(
    db: &Arc<Mutex<Connection>>,
    workstream_id: &str,
    target: OpenInIdeTarget,
) -> Result<OpenInIdeResponse, WorkstreamError> {
    let canonical_target = {
        let conn = db.lock().unwrap();
        let workstream = get_workstream(&conn, workstream_id)?;
        let (_, _, resolved) = resolve_contained_abs_path(
            &workstream.workspace_path,
            workstream.repo_path.as_deref(),
            &target.abs_path,
        )?;
        resolved
    };

    let abs_str = canonical_target.to_string_lossy().into_owned();
    launch_in_ide(&abs_str, target.line).await?;

    Ok(OpenInIdeResponse { opened: true })
}

#[cfg(target_os = "macos")]
async fn launch_in_ide(abs_path: &str, line: Option<u32>) -> Result<(), WorkstreamError> {
    let mut cursor_cmd = tokio::process::Command::new("cursor");
    if let Some(line_num) = line {
        cursor_cmd
            .arg("--goto")
            .arg(format!("{abs_path}:{line_num}"));
    } else {
        cursor_cmd.arg(abs_path);
    }

    match cursor_cmd.status().await {
        Ok(status) if status.success() => return Ok(()),
        Ok(_) => {}
        Err(err) if err.kind() == io::ErrorKind::NotFound => {}
        Err(err) => return Err(WorkstreamError::Internal(err.to_string())),
    }

    if Path::new("/Applications/Cursor.app").exists() {
        let status = tokio::process::Command::new("open")
            .args(["-a", "Cursor", abs_path])
            .status()
            .await
            .map_err(|e| WorkstreamError::Internal(e.to_string()))?;
        if status.success() {
            return Ok(());
        }
    }

    let status = tokio::process::Command::new("open")
        .arg(abs_path)
        .status()
        .await
        .map_err(|e| WorkstreamError::Internal(e.to_string()))?;

    if status.success() {
        Ok(())
    } else {
        Err(WorkstreamError::Internal(
            "failed to open file in IDE".to_string(),
        ))
    }
}

#[cfg(not(target_os = "macos"))]
async fn launch_in_ide(_abs_path: &str, _line: Option<u32>) -> Result<(), WorkstreamError> {
    Err(WorkstreamError::Internal(
        "open in IDE is only supported on macOS".to_string(),
    ))
}

#[cfg(test)]
mod tests {
    use super::orchestrator_developer_instructions;

    #[test]
    fn orchestrator_developer_instructions_with_repo_reserves_shared_space_for_curated_docs() {
        let instructions = orchestrator_developer_instructions(
            "ws-123",
            "/tmp/workspaces/ws-123",
            Some("/tmp/repo"),
        );

        assert_eq!(
            instructions,
            "You are the orchestrator agent for workstream ws-123. \
             Your working directory is the anchored repository at /tmp/repo. \
             Your workstream Shared File Space is at /tmp/workspaces/ws-123. \
             Reserve /tmp/workspaces/ws-123 strictly for curated knowledge and durable documents \
             that the user or other agents will read later: specs, design docs, plans, \
             architecture or research notes, decision records, summaries, hand-offs, and final \
             reports (prefer Markdown). \
             Unless the user explicitly names another destination file, save durable non-repo \
             documents inside /tmp/workspaces/ws-123 rather than external paths such as global \
             profiles or vaults. \
             Keep repository code changes in /tmp/repo. \
             Never put cloned repositories, scratch or helper scripts, tool or package caches \
             (such as uv-cache, .pytest_cache, .ruff_cache, __pycache__, or node_modules), build \
             outputs, or raw/intermediate data dumps in /tmp/workspaces/ws-123; place temporary \
             files, caches, and disposable checkouts in /tmp."
        );
    }

    #[test]
    fn orchestrator_developer_instructions_without_repo_reserves_shared_space_for_curated_docs() {
        let instructions =
            orchestrator_developer_instructions("ws-456", "/tmp/workspaces/ws-456", None);

        assert_eq!(
            instructions,
            "You are the orchestrator agent for workstream ws-456. \
             Your workstream Shared File Space is at /tmp/workspaces/ws-456. \
             Reserve /tmp/workspaces/ws-456 strictly for curated knowledge and durable documents \
             that the user or other agents will read later: specs, design docs, plans, \
             architecture or research notes, decision records, summaries, hand-offs, and final \
             reports (prefer Markdown). \
             Unless the user explicitly names another destination file, save durable documents \
             inside /tmp/workspaces/ws-456 rather than external paths such as global profiles or \
             vaults. \
             Never put cloned repositories, scratch or helper scripts, tool or package caches \
             (such as uv-cache, .pytest_cache, .ruff_cache, __pycache__, or node_modules), build \
             outputs, or raw/intermediate data dumps in /tmp/workspaces/ws-456; place temporary \
             files, caches, and disposable checkouts in /tmp."
        );
    }
}
