use super::model::{Agent, AgentDetail, AgentError, AgentName, CreateWorkerRequest};
use super::service;
use crate::state::AppState;
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};

fn map_err(err: AgentError) -> (StatusCode, String) {
    match err {
        AgentError::InvalidName => (
            StatusCode::BAD_REQUEST,
            "agent name cannot be empty".to_string(),
        ),
        AgentError::WorkstreamNotFound => {
            (StatusCode::NOT_FOUND, "workstream not found".to_string())
        }
        AgentError::AgentNotFound => (StatusCode::NOT_FOUND, "agent not found".to_string()),
        AgentError::Forbidden => (
            StatusCode::FORBIDDEN,
            "orchestrator lacks worker:spawn permission".to_string(),
        ),
        AgentError::Internal(msg) => (StatusCode::INTERNAL_SERVER_ERROR, msg),
    }
}

pub async fn create_worker(
    State(state): State<AppState>,
    Path(workstream_id): Path<String>,
    Json(body): Json<CreateWorkerRequest>,
) -> Result<(StatusCode, Json<Agent>), (StatusCode, String)> {
    let name = AgentName::parse(body.name).map_err(map_err)?;
    let conn = state.db.lock().unwrap();
    let worker = service::spawn_worker(&conn, &workstream_id, name).map_err(map_err)?;
    Ok((StatusCode::CREATED, Json(worker)))
}

pub async fn list_for_workstream(
    State(state): State<AppState>,
    Path(workstream_id): Path<String>,
) -> Result<Json<Vec<Agent>>, (StatusCode, String)> {
    let conn = state.db.lock().unwrap();
    let agents = service::list_by_workstream(&conn, &workstream_id).map_err(map_err)?;
    Ok(Json(agents))
}

pub async fn get_one(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<AgentDetail>, (StatusCode, String)> {
    let conn = state.db.lock().unwrap();
    let detail = service::get_agent_detail(&conn, &id).map_err(map_err)?;
    Ok(Json(detail))
}
