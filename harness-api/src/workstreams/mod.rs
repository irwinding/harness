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
        .route("/workstreams/{id}/files", get(routes::list_files))
        .route(
            "/workstreams/{id}/files/content",
            get(routes::get_file_content),
        )
        .route(
            "/workstreams/{id}/files/open-in-ide",
            post(routes::open_in_ide),
        )
        .route("/workstreams/{workstream_id}/events", get(routes::events))
        .route(
            "/workstreams/{workstream_id}/approvals/{request_id}",
            post(routes::resolve_approval),
        )
        .route("/fs/pick-directory", post(routes::pick_directory))
}
