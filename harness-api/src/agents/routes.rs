use super::model::{
    Agent, AgentDetail, AgentError, AgentName, CreateWorkerRequest, PromptText, StartTurnRequest,
    StartTurnResponse,
};
use super::service;
use crate::runtime::ThreadHistory;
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
        AgentError::InvalidPrompt => (
            StatusCode::BAD_REQUEST,
            "prompt cannot be empty".to_string(),
        ),
        AgentError::WorkstreamNotFound => {
            (StatusCode::NOT_FOUND, "workstream not found".to_string())
        }
        AgentError::AgentNotFound => (StatusCode::NOT_FOUND, "agent not found".to_string()),
        AgentError::Forbidden => (
            StatusCode::FORBIDDEN,
            "orchestrator lacks worker:spawn permission".to_string(),
        ),
        AgentError::Conflict => (
            StatusCode::CONFLICT,
            "agent already has a running turn".to_string(),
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
    let prompt = body
        .prompt
        .map(PromptText::parse)
        .transpose()
        .map_err(map_err)?;

    let worker = service::spawn_worker_with_runtime(
        &state.db,
        state.runtime.as_ref(),
        &workstream_id,
        name,
        prompt,
    )
    .await
    .map_err(map_err)?;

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

pub async fn start_turn(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<StartTurnRequest>,
) -> Result<(StatusCode, Json<StartTurnResponse>), (StatusCode, String)> {
    let prompt = PromptText::parse(body.prompt).map_err(map_err)?;
    let started = service::start_turn(&state.db, state.runtime.as_ref(), &id, prompt)
        .await
        .map_err(map_err)?;
    Ok((StatusCode::ACCEPTED, Json(started)))
}

pub async fn get_thread(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<ThreadHistory>, (StatusCode, String)> {
    let history = service::get_agent_thread(&state.db, state.runtime.as_ref(), &id)
        .await
        .map_err(map_err)?;
    Ok(Json(history))
}
