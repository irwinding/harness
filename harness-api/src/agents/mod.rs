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
        .route(
            "/workstreams/{workstream_id}/workers",
            post(routes::create_worker),
        )
        .route(
            "/workstreams/{workstream_id}/agents",
            get(routes::list_for_workstream),
        )
        .route("/models", get(routes::list_models))
        .route("/agents/{id}", get(routes::get_one))
        .route("/agents/{id}/turns", post(routes::start_turn))
        .route("/agents/{id}/thread", get(routes::get_thread))
}
