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
        .route("/tickets", post(routes::create).get(routes::list))
        .route(
            "/tickets/{id}",
            get(routes::get_one)
                .patch(routes::update)
                .delete(routes::delete),
        )
}
