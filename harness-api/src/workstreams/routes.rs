use super::model::{
    ApprovalDecision, CreateWorkstreamRequest, CreateWorkstreamResponse, FileContentQuery,
    FileContentResponse, FileContentTarget, ListFilesQuery, ListFilesResponse,
    ListWorkstreamsQuery, OpenInIdeRequest, OpenInIdeResponse, OpenInIdeTarget,
    PickDirectoryResponse, RelativeWorkspacePath, RepoPath, ResolveApprovalRequest,
    ResolveApprovalResponse, UpdateWorkstreamRequest, Workstream, WorkstreamError, WorkstreamName,
    WorkstreamUpdate,
};
use super::service;
use crate::state::AppState;
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
    response::sse::{Event, KeepAlive, Sse},
};
use std::convert::Infallible;
use tokio_stream::StreamExt;
use tokio_stream::wrappers::BroadcastStream;

fn map_err(err: WorkstreamError) -> (StatusCode, String) {
    match err {
        WorkstreamError::InvalidName => (
            StatusCode::BAD_REQUEST,
            "workstream name cannot be empty".to_string(),
        ),
        WorkstreamError::InvalidRepoPath(msg) => (StatusCode::BAD_REQUEST, msg),
        WorkstreamError::InvalidFilePath(msg) => (StatusCode::BAD_REQUEST, msg),
        WorkstreamError::EmptyUpdate => (
            StatusCode::BAD_REQUEST,
            "at least one of 'name' or 'status' must be provided".to_string(),
        ),
        WorkstreamError::InvalidApprovalDecision => (
            StatusCode::BAD_REQUEST,
            "decision must be 'accept' or 'decline'".to_string(),
        ),
        WorkstreamError::NotFound => (StatusCode::NOT_FOUND, "workstream not found".to_string()),
        WorkstreamError::FileNotFound(msg) => (StatusCode::NOT_FOUND, msg),
        WorkstreamError::ApprovalNotFound => (
            StatusCode::NOT_FOUND,
            "pending approval not found".to_string(),
        ),
        WorkstreamError::Internal(msg) => (StatusCode::INTERNAL_SERVER_ERROR, msg),
    }
}

pub async fn create(
    State(state): State<AppState>,
    Json(body): Json<CreateWorkstreamRequest>,
) -> Result<(StatusCode, Json<CreateWorkstreamResponse>), (StatusCode, String)> {
    let name = WorkstreamName::parse(body.name).map_err(map_err)?;
    let repo_path = RepoPath::parse(body.repo_path).map_err(map_err)?;
    let created = service::create_workstream_with_runtime(
        &state.db,
        state.runtime.as_ref(),
        &state.workspaces_dir,
        name,
        repo_path,
    )
    .await
    .map_err(map_err)?;
    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn list(
    State(state): State<AppState>,
    Query(query): Query<ListWorkstreamsQuery>,
) -> Result<Json<Vec<Workstream>>, (StatusCode, String)> {
    let conn = state.db.lock().unwrap();
    let items = service::list_workstreams(&conn, query.include_archived).map_err(map_err)?;
    Ok(Json(items))
}

pub async fn get_one(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Workstream>, (StatusCode, String)> {
    let conn = state.db.lock().unwrap();
    let item = service::get_workstream(&conn, &id).map_err(map_err)?;
    Ok(Json(item))
}

pub async fn update(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<UpdateWorkstreamRequest>,
) -> Result<Json<Workstream>, (StatusCode, String)> {
    let parsed = WorkstreamUpdate::parse(body).map_err(map_err)?;
    let updated = service::update_workstream(&state.db, state.runtime.as_ref(), &id, parsed)
        .await
        .map_err(map_err)?;
    Ok(Json(updated))
}

pub async fn events(
    State(state): State<AppState>,
    Path(workstream_id): Path<String>,
) -> Result<Sse<impl tokio_stream::Stream<Item = Result<Event, Infallible>>>, (StatusCode, String)>
{
    {
        let conn = state.db.lock().unwrap();
        service::get_workstream(&conn, &workstream_id).map_err(map_err)?;
    }

    let rx = state.runtime.subscribe(&workstream_id);
    let stream = BroadcastStream::new(rx).filter_map(|item| match item {
        Ok(ev) => Some(Ok(Event::default()
            .event(ev.event_name())
            .data(ev.to_json_data()))),
        Err(_) => None,
    });

    Ok(Sse::new(stream).keep_alive(KeepAlive::default()))
}

pub async fn resolve_approval(
    State(state): State<AppState>,
    Path((workstream_id, request_id)): Path<(String, String)>,
    Json(body): Json<ResolveApprovalRequest>,
) -> Result<Json<ResolveApprovalResponse>, (StatusCode, String)> {
    let decision = ApprovalDecision::parse(&body.decision).map_err(map_err)?;
    let resolved = service::resolve_approval(
        &state.db,
        state.runtime.as_ref(),
        &workstream_id,
        &request_id,
        decision,
    )
    .await
    .map_err(map_err)?;
    Ok(Json(resolved))
}

pub async fn list_files(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<ListFilesQuery>,
) -> Result<Json<ListFilesResponse>, (StatusCode, String)> {
    let rel_path = RelativeWorkspacePath::parse_optional(query.path).map_err(map_err)?;
    let conn = state.db.lock().unwrap();
    let response = service::list_files(&conn, &id, rel_path).map_err(map_err)?;
    Ok(Json(response))
}

pub async fn get_file_content(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<FileContentQuery>,
) -> Result<Json<FileContentResponse>, (StatusCode, String)> {
    let target = FileContentTarget::parse(query).map_err(map_err)?;
    let conn = state.db.lock().unwrap();
    let response = service::get_file_content(&conn, &id, target).map_err(map_err)?;
    Ok(Json(response))
}

pub async fn open_in_ide(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<OpenInIdeRequest>,
) -> Result<Json<OpenInIdeResponse>, (StatusCode, String)> {
    let target = OpenInIdeTarget::parse(body).map_err(map_err)?;
    let response = service::open_in_ide(&state.db, &id, target)
        .await
        .map_err(map_err)?;
    Ok(Json(response))
}

#[cfg(target_os = "macos")]
pub async fn pick_directory() -> Result<Json<PickDirectoryResponse>, (StatusCode, String)> {
    let output = tokio::process::Command::new("osascript")
        .arg("-e")
        .arg(r#"tell application "System Events" to activate"#)
        .arg("-e")
        .arg(r#"POSIX path of (choose folder with prompt "Select workstream folder")"#)
        .output()
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    if output.status.success() {
        let raw = String::from_utf8_lossy(&output.stdout);
        let trimmed = raw.trim();
        let normalized = if trimmed.len() > 1 {
            trimmed.trim_end_matches('/')
        } else {
            trimmed
        };
        let path = if normalized.is_empty() {
            None
        } else {
            Some(normalized.to_string())
        };
        return Ok(Json(PickDirectoryResponse { path }));
    }

    let stderr = String::from_utf8_lossy(&output.stderr);
    if stderr.contains("-128") || stderr.contains("User canceled") {
        return Ok(Json(PickDirectoryResponse { path: None }));
    }

    Err((StatusCode::INTERNAL_SERVER_ERROR, stderr.trim().to_string()))
}

#[cfg(not(target_os = "macos"))]
pub async fn pick_directory() -> Result<Json<PickDirectoryResponse>, (StatusCode, String)> {
    Err((
        StatusCode::NOT_IMPLEMENTED,
        "native folder picker is only supported on macOS".to_string(),
    ))
}
