use super::model::{
    CreateWorkstreamRequest, CreateWorkstreamResponse, Workstream, WorkstreamError, WorkstreamName,
};
use super::service;
use crate::state::AppState;
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};

fn map_err(err: WorkstreamError) -> (StatusCode, String) {
    match err {
        WorkstreamError::InvalidName => (
            StatusCode::BAD_REQUEST,
            "workstream name cannot be empty".to_string(),
        ),
        WorkstreamError::NotFound => (StatusCode::NOT_FOUND, "workstream not found".to_string()),
        WorkstreamError::Internal(msg) => (StatusCode::INTERNAL_SERVER_ERROR, msg),
    }
}

pub async fn create(
    State(state): State<AppState>,
    Json(body): Json<CreateWorkstreamRequest>,
) -> Result<(StatusCode, Json<CreateWorkstreamResponse>), (StatusCode, String)> {
    let name = WorkstreamName::parse(body.name).map_err(map_err)?;
    let mut conn = state.db.lock().unwrap();
    let created =
        service::create_workstream(&mut conn, &state.workspaces_dir, name).map_err(map_err)?;
    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn list(
    State(state): State<AppState>,
) -> Result<Json<Vec<Workstream>>, (StatusCode, String)> {
    let conn = state.db.lock().unwrap();
    let items = service::list_workstreams(&conn).map_err(map_err)?;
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
