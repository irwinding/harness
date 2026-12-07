use super::model::{
    CreateTicketRequest, ListTicketsQuery, Ticket, TicketError, TicketFilter, TicketPriority,
    TicketStatus, TicketSummary, TicketTitle, TicketUpdate, UpdateTicketRequest,
    normalize_optional_id,
};
use super::service;
use crate::state::AppState;
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};

fn map_err(err: TicketError) -> (StatusCode, String) {
    match err {
        TicketError::InvalidTitle => (
            StatusCode::BAD_REQUEST,
            "ticket title cannot be empty".to_string(),
        ),
        TicketError::InvalidStatus => (
            StatusCode::BAD_REQUEST,
            "status must be one of: todo, in_progress, in_review, done, canceled".to_string(),
        ),
        TicketError::InvalidPriority => (
            StatusCode::BAD_REQUEST,
            "priority must be one of: low, medium, high, urgent".to_string(),
        ),
        TicketError::WorkstreamNotFound => (
            StatusCode::BAD_REQUEST,
            "referenced workstream does not exist".to_string(),
        ),
        TicketError::NotFound => (StatusCode::NOT_FOUND, "ticket not found".to_string()),
        TicketError::Internal(msg) => (StatusCode::INTERNAL_SERVER_ERROR, msg),
    }
}

pub async fn create(
    State(state): State<AppState>,
    Json(body): Json<CreateTicketRequest>,
) -> Result<(StatusCode, Json<Ticket>), (StatusCode, String)> {
    let title = TicketTitle::parse(body.title).map_err(map_err)?;
    let status = match body.status {
        Some(raw) => TicketStatus::parse(&raw).map_err(map_err)?,
        None => TicketStatus::Todo,
    };
    let priority = match body.priority {
        Some(raw) => TicketPriority::parse(&raw).map_err(map_err)?,
        None => TicketPriority::Medium,
    };
    let workstream_id = normalize_optional_id(body.workstream_id);
    let description_md = body.description_md.unwrap_or_default();

    let mut conn = state.db.lock().unwrap();
    let created = service::create_ticket(
        &mut conn,
        &state.tickets_dir,
        title,
        description_md,
        status,
        priority,
        workstream_id,
    )
    .map_err(map_err)?;

    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn list(
    State(state): State<AppState>,
    Query(query): Query<ListTicketsQuery>,
) -> Result<Json<Vec<TicketSummary>>, (StatusCode, String)> {
    let status = match normalize_optional_id(query.status) {
        Some(raw) => Some(TicketStatus::parse(&raw).map_err(map_err)?),
        None => None,
    };
    let workstream_id = normalize_optional_id(query.workstream_id);

    let conn = state.db.lock().unwrap();
    let items = service::list_tickets(
        &conn,
        TicketFilter {
            status,
            workstream_id,
        },
    )
    .map_err(map_err)?;
    Ok(Json(items))
}

pub async fn get_one(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Ticket>, (StatusCode, String)> {
    let conn = state.db.lock().unwrap();
    let item = service::get_ticket(&conn, &state.tickets_dir, &id).map_err(map_err)?;
    Ok(Json(item))
}

pub async fn update(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<UpdateTicketRequest>,
) -> Result<Json<Ticket>, (StatusCode, String)> {
    let title = match body.title {
        Some(raw) => Some(TicketTitle::parse(raw).map_err(map_err)?),
        None => None,
    };
    let status = match body.status {
        Some(raw) => Some(TicketStatus::parse(&raw).map_err(map_err)?),
        None => None,
    };
    let priority = match body.priority {
        Some(raw) => Some(TicketPriority::parse(&raw).map_err(map_err)?),
        None => None,
    };
    let workstream_id = body.workstream_id.map(normalize_optional_id);

    let conn = state.db.lock().unwrap();
    let updated = service::update_ticket(
        &conn,
        &state.tickets_dir,
        &id,
        TicketUpdate {
            title,
            description_md: body.description_md,
            status,
            priority,
            workstream_id,
        },
    )
    .map_err(map_err)?;
    Ok(Json(updated))
}

pub async fn delete(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<StatusCode, (StatusCode, String)> {
    let conn = state.db.lock().unwrap();
    service::delete_ticket(&conn, &state.tickets_dir, &id).map_err(map_err)?;
    Ok(StatusCode::NO_CONTENT)
}
