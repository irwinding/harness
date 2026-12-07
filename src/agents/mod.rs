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
        .route("/agents/{id}", get(routes::get_one))
}
