use axum::{Router, routing::get};
use harness_api::db;
use rusqlite::Connection;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
struct AppState {
    #[allow(dead_code)]
    db: Arc<Mutex<Connection>>,
}

async fn health() -> &'static str {
    "ok"
}

async fn shutdown_signal() {
    tokio::signal::ctrl_c()
        .await
        .expect("Failed to install Ctrl+C handler");
    println!("\nCtrl+C received, shutting down...");
}

#[tokio::main]
async fn main() {
    // 1. Startup
    std::fs::create_dir_all("workspaces").expect("Could not create workspaces dir");

    let conn = db::open_db();
    let version: usize = conn
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .expect("Could not read user_version");
    assert!(
        version > 0,
        "Database is not migrated. Run `make db` first."
    );

    let state = AppState {
        db: Arc::new(Mutex::new(conn)),
    };

    let app = Router::new()
        .route("/health", get(health))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000")
        .await
        .expect("Could not bind port 3000");
    println!("Listening on http://127.0.0.1:3000 (DB schema v{version})");

    // 2. Serving
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .expect("Server error");

    // 3. Shutdown
    println!("Clean shutdown complete.");
}
