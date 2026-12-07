use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
};
use harness_api::{agents, db, shared, state::AppState, workstreams};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tower::ServiceExt;

struct TestApp {
    router: Router,
    state: AppState,
    temp_dir: PathBuf,
}

impl TestApp {
    fn new() -> Self {
        let mut conn = db::open_in_memory();
        db::run_migrations(&mut conn);

        let temp_dir = std::env::temp_dir().join(format!("harness-api-test-{}", shared::new_id()));
        std::fs::create_dir_all(&temp_dir).expect("create temp workspaces dir");

        let state = AppState {
            db: Arc::new(Mutex::new(conn)),
            workspaces_dir: temp_dir.clone(),
        };

        let router = Router::new()
            .merge(workstreams::router())
            .merge(agents::router())
            .with_state(state.clone());

        Self {
            router,
            state,
            temp_dir,
        }
    }

    async fn request(&self, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, String) {
        let mut builder = Request::builder().method(method).uri(uri);
        let req_body = match body {
            Some(v) => {
                builder = builder.header("content-type", "application/json");
                Body::from(v.to_string())
            }
            None => Body::empty(),
        };

        let response = self
            .router
            .clone()
            .oneshot(builder.body(req_body).unwrap())
            .await
            .unwrap();

        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let text = String::from_utf8(bytes.to_vec()).unwrap();
        (status, text)
    }
}

impl Drop for TestApp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.temp_dir);
    }
}

#[tokio::test]
async fn create_list_and_get_workstream() {
    let app = TestApp::new();

    let (status, body) = app
        .request(
            "POST",
            "/workstreams",
            Some(json!({ "name": "  Investigate auth bug  " })),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);

    let created: Value = serde_json::from_str(&body).unwrap();
    let ws_id = created["workstream"]["id"].as_str().unwrap();
    let ws_path = created["workstream"]["workspace_path"].as_str().unwrap();

    assert_eq!(created["workstream"]["name"], "Investigate auth bug");
    assert_eq!(created["workstream"]["status"], "active");
    assert!(std::path::Path::new(ws_path).is_dir());

    assert_eq!(created["orchestrator"]["workstream_id"], ws_id);
    assert_eq!(created["orchestrator"]["role_name"], "orchestrator");
    assert_eq!(created["orchestrator"]["status"], "idle");

    let (status, list_body) = app.request("GET", "/workstreams", None).await;
    assert_eq!(status, StatusCode::OK);
    let list: Value = serde_json::from_str(&list_body).unwrap();
    assert_eq!(list.as_array().unwrap().len(), 1);

    let (status, one_body) = app
        .request("GET", &format!("/workstreams/{ws_id}"), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    let one: Value = serde_json::from_str(&one_body).unwrap();
    assert_eq!(one["id"], ws_id);

    let (status, _) = app
        .request("GET", "/workstreams/does-not-exist", None)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn create_workstream_rejects_blank_name() {
    let app = TestApp::new();

    let (status, _) = app
        .request("POST", "/workstreams", Some(json!({ "name": "   " })))
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn spawn_worker_and_resolve_rbac_permissions() {
    let app = TestApp::new();

    let (_, ws_body) = app
        .request("POST", "/workstreams", Some(json!({ "name": "Audit API" })))
        .await;
    let created: Value = serde_json::from_str(&ws_body).unwrap();
    let ws_id = created["workstream"]["id"].as_str().unwrap();
    let orch_id = created["orchestrator"]["id"].as_str().unwrap();

    // Blank worker name -> 400
    let (status, _) = app
        .request(
            "POST",
            &format!("/workstreams/{ws_id}/workers"),
            Some(json!({ "name": "  " })),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Missing workstream -> 404
    let (status, _) = app
        .request(
            "POST",
            "/workstreams/missing-ws/workers",
            Some(json!({ "name": "Worker" })),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Valid worker spawn -> 201
    let (status, worker_body) = app
        .request(
            "POST",
            &format!("/workstreams/{ws_id}/workers"),
            Some(json!({ "name": "Inspect logs" })),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let worker: Value = serde_json::from_str(&worker_body).unwrap();
    let worker_id = worker["id"].as_str().unwrap();
    assert_eq!(worker["parent_agent_id"], orch_id);
    assert_eq!(worker["role_name"], "worker");
    assert_eq!(worker["status"], "idle");

    // List agents in workstream -> orchestrator + worker
    let (status, agents_body) = app
        .request("GET", &format!("/workstreams/{ws_id}/agents"), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    let agents_list: Value = serde_json::from_str(&agents_body).unwrap();
    assert_eq!(agents_list.as_array().unwrap().len(), 2);

    // Orchestrator permissions from DB RBAC
    let (status, orch_detail_body) = app
        .request("GET", &format!("/agents/{orch_id}"), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    let orch_detail: Value = serde_json::from_str(&orch_detail_body).unwrap();
    assert_eq!(
        orch_detail["permissions"],
        json!(["worker:spawn", "workspace:read", "workspace:write"])
    );

    // Worker permissions from DB RBAC (read-only)
    let (status, worker_detail_body) = app
        .request("GET", &format!("/agents/{worker_id}"), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    let worker_detail: Value = serde_json::from_str(&worker_detail_body).unwrap();
    assert_eq!(worker_detail["permissions"], json!(["workspace:read"]));
}

#[tokio::test]
async fn spawn_worker_returns_403_when_rbac_permission_revoked() {
    let app = TestApp::new();

    let (_, ws_body) = app
        .request(
            "POST",
            "/workstreams",
            Some(json!({ "name": "Restricted" })),
        )
        .await;
    let created: Value = serde_json::from_str(&ws_body).unwrap();
    let ws_id = created["workstream"]["id"].as_str().unwrap();

    // Revoke worker:spawn from orchestrator in DB
    {
        let conn = app.state.db.lock().unwrap();
        conn.execute(
            "DELETE FROM role_permissions WHERE role_name = 'orchestrator' AND permission_name = 'worker:spawn'",
            [],
        )
        .unwrap();
    }

    let (status, _) = app
        .request(
            "POST",
            &format!("/workstreams/{ws_id}/workers"),
            Some(json!({ "name": "Should be blocked" })),
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}
