pub mod model;
pub mod repo;
pub mod routes;
pub mod service;

use crate::state::AppState;
use axum::{
    Router,
    routing::{get, post},
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/workstreams", post(routes::create).get(routes::list))
        .route(
            "/workstreams/{id}",
            get(routes::get_one).patch(routes::update),
        )
        .route("/workstreams/{workstream_id}/events", get(routes::events))
        .route(
            "/workstreams/{workstream_id}/approvals/{request_id}",
            post(routes::resolve_approval),
        )
        .route("/fs/pick-directory", post(routes::pick_directory))
}
