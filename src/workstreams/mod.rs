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
        .route("/workstreams/{id}", get(routes::get_one))
}
