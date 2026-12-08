use axum::{Router, routing::get};
use harness_api::{
    agents, db,
    runtime::{CodexRuntime, ProcessCodexRuntime},
    state::AppState,
    tickets, workstreams,
};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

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
    std::fs::create_dir_all("tickets").expect("Could not create tickets dir");

    let conn = db::open_db();
    let version: usize = conn
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .expect("Could not read user_version");
    assert!(
        version > 0,
        "Database is not migrated. Run `make db` first."
    );

    let db = Arc::new(Mutex::new(conn));
    let tool_handler = Arc::new(agents::tools::SpawnWorkerToolHandler::new(db.clone()));
    let runtime: Arc<dyn CodexRuntime> = ProcessCodexRuntime::new(db.clone(), tool_handler);

    let state = AppState {
        db,
        workspaces_dir: PathBuf::from("workspaces"),
        tickets_dir: PathBuf::from("tickets"),
        runtime: runtime.clone(),
    };

    let app = Router::new()
        .route("/health", get(health))
        .merge(workstreams::router())
        .merge(agents::router())
        .merge(tickets::router())
        .with_state(state);

    let port = std::env::var("PORT").unwrap_or_else(|_| "3000".to_string());
    let addr = format!("127.0.0.1:{port}");
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .unwrap_or_else(|e| panic!("Could not bind {addr}: {e}"));
    println!("Listening on http://{addr} (DB schema v{version})");

    // 2. Serving
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .expect("Server error");

    // 3. Shutdown
    runtime.shutdown_all().await;
    println!("Clean shutdown complete.");
}
