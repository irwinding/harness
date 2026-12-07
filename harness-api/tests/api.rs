use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use harness_api::{
    agents, db,
    runtime::{
        ApprovalDecisionKind, ApprovalKind, MockApprovalRequest, MockCodexRuntime, SandboxMode,
    },
    shared,
    state::AppState,
    tickets, workstreams,
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tower::ServiceExt;

struct TestApp {
    router: Router,
    state: AppState,
    mock_runtime: Arc<MockCodexRuntime>,
    temp_dir: PathBuf,
}

impl TestApp {
    fn new() -> Self {
        let mut conn = db::open_in_memory();
        db::run_migrations(&mut conn);

        let temp_dir = std::env::temp_dir().join(format!("harness-api-test-{}", shared::new_id()));
        std::fs::create_dir_all(&temp_dir).expect("create temp workspaces dir");

        let workspaces_dir = temp_dir.join("workspaces");
        let tickets_dir = temp_dir.join("tickets");
        std::fs::create_dir_all(&workspaces_dir).expect("create temp workspaces dir");
        std::fs::create_dir_all(&tickets_dir).expect("create temp tickets dir");

        let mock_runtime = Arc::new(MockCodexRuntime::new());
        let state = AppState {
            db: Arc::new(Mutex::new(conn)),
            workspaces_dir,
            tickets_dir,
            runtime: mock_runtime.clone(),
        };

        let router = Router::new()
            .merge(workstreams::router())
            .merge(agents::router())
            .merge(tickets::router())
            .with_state(state.clone());

        Self {
            router,
            state,
            mock_runtime,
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
    assert!(created["orchestrator"]["thread_id"].as_str().is_some());

    // Orchestrator thread was started with workspace-write sandbox derived from DB RBAC
    let starts = app.mock_runtime.recorded_thread_starts();
    assert_eq!(starts.len(), 1);
    assert_eq!(starts[0].config.sandbox, SandboxMode::WorkspaceWrite);
    assert_eq!(starts[0].config.approval_policy, "on-request");
    assert!(starts[0].config.developer_instructions.is_some());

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

    // Blank optional prompt -> 400
    let (status, _) = app
        .request(
            "POST",
            &format!("/workstreams/{ws_id}/workers"),
            Some(json!({ "name": "Inspect logs", "prompt": "   " })),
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

    // Valid worker spawn without prompt -> 201 (idle, thread_id populated, read-only sandbox)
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
    assert!(worker["thread_id"].as_str().is_some());

    // Valid worker spawn with prompt -> 201 (running)
    let (status, prompted_body) = app
        .request(
            "POST",
            &format!("/workstreams/{ws_id}/workers"),
            Some(json!({ "name": "Read Cargo.toml", "prompt": "List dependencies" })),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let prompted: Value = serde_json::from_str(&prompted_body).unwrap();
    assert_eq!(prompted["status"], "running");

    // Verify workers got read-only sandbox from DB RBAC
    let starts = app.mock_runtime.recorded_thread_starts();
    assert_eq!(starts.len(), 3);
    assert_eq!(starts[1].config.sandbox, SandboxMode::ReadOnly);
    assert_eq!(starts[2].config.sandbox, SandboxMode::ReadOnly);

    // List agents in workstream -> orchestrator + 2 workers
    let (status, agents_body) = app
        .request("GET", &format!("/workstreams/{ws_id}/agents"), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    let agents_list: Value = serde_json::from_str(&agents_body).unwrap();
    assert_eq!(agents_list.as_array().unwrap().len(), 3);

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

#[tokio::test]
async fn agent_turns_conflict_lazy_resume_and_thread_history() {
    let app = TestApp::new();

    let (_, ws_body) = app
        .request("POST", "/workstreams", Some(json!({ "name": "Turn test" })))
        .await;
    let created: Value = serde_json::from_str(&ws_body).unwrap();
    let orch_id = created["orchestrator"]["id"].as_str().unwrap();
    let orch_thread_id = created["orchestrator"]["thread_id"].as_str().unwrap();

    // Blank prompt -> 400
    let (status, _) = app
        .request(
            "POST",
            &format!("/agents/{orch_id}/turns"),
            Some(json!({ "prompt": "   " })),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Missing agent -> 404
    let (status, _) = app
        .request(
            "POST",
            "/agents/missing-agent/turns",
            Some(json!({ "prompt": "Hello" })),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Simulate runtime restart so thread must be lazily resumed
    app.mock_runtime.unload_all_threads();

    // Valid turn -> 202 Accepted
    let (status, turn_body) = app
        .request(
            "POST",
            &format!("/agents/{orch_id}/turns"),
            Some(json!({ "prompt": "Inspect Cargo.toml" })),
        )
        .await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let turn_resp: Value = serde_json::from_str(&turn_body).unwrap();
    assert_eq!(turn_resp["agent_id"], orch_id);
    assert_eq!(turn_resp["thread_id"], orch_thread_id);
    assert_eq!(turn_resp["status"], "running");
    assert!(turn_resp["turn_id"].as_str().is_some());

    // Verify lazy thread/resume occurred
    assert_eq!(
        app.mock_runtime.resumed_threads(),
        vec![orch_thread_id.to_string()]
    );

    // Second concurrent turn while running -> 409 Conflict
    let (status, _) = app
        .request(
            "POST",
            &format!("/agents/{orch_id}/turns"),
            Some(json!({ "prompt": "Another turn" })),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT);

    // GET /agents/{id}/thread returns normalized turn history
    let (status, history_body) = app
        .request("GET", &format!("/agents/{orch_id}/thread"), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    let history: Value = serde_json::from_str(&history_body).unwrap();
    assert_eq!(history["agent_id"], orch_id);
    assert_eq!(history["thread_id"], orch_thread_id);
    assert_eq!(history["turns"].as_array().unwrap().len(), 1);
    assert_eq!(history["turns"][0]["items"][0]["kind"], "user_message");
    assert_eq!(
        history["turns"][0]["items"][0]["text"],
        "Inspect Cargo.toml"
    );
    assert_eq!(history["turns"][0]["items"][1]["kind"], "agent_message");

    // GET /agents/{id}/thread when thread_id is null returns empty turns
    {
        let conn = app.state.db.lock().unwrap();
        conn.execute(
            "UPDATE agents SET thread_id = NULL WHERE id = ?1",
            [orch_id],
        )
        .unwrap();
    }
    let (status, empty_body) = app
        .request("GET", &format!("/agents/{orch_id}/thread"), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    let empty_hist: Value = serde_json::from_str(&empty_body).unwrap();
    assert_eq!(empty_hist["agent_id"], orch_id);
    assert!(empty_hist["thread_id"].is_null());
    assert_eq!(empty_hist["turns"], json!([]));
}

#[tokio::test]
async fn approval_resolution_and_sse_streaming() {
    let app = TestApp::new();

    let (_, ws_body) = app
        .request(
            "POST",
            "/workstreams",
            Some(json!({ "name": "Approval SSE" })),
        )
        .await;
    let created: Value = serde_json::from_str(&ws_body).unwrap();
    let ws_id = created["workstream"]["id"].as_str().unwrap();
    let orch_id = created["orchestrator"]["id"].as_str().unwrap();
    let orch_thread_id = created["orchestrator"]["thread_id"].as_str().unwrap();

    // Missing workstream on SSE -> 404
    let (status, _) = app
        .request("GET", "/workstreams/missing/events", None)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Open SSE stream
    let sse_resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/workstreams/{ws_id}/events"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(sse_resp.status(), StatusCode::OK);
    let content_type = sse_resp
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(content_type.starts_with("text/event-stream"));

    // Invalid decision -> 400
    let (status, _) = app
        .request(
            "POST",
            &format!("/workstreams/{ws_id}/approvals/42"),
            Some(json!({ "decision": "maybe" })),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Missing pending approval -> 404
    let (status, _) = app
        .request(
            "POST",
            &format!("/workstreams/{ws_id}/approvals/42"),
            Some(json!({ "decision": "accept" })),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Push a pending approval and resolve it
    app.mock_runtime.push_pending_approval(MockApprovalRequest {
        workstream_id: ws_id,
        agent_id: orch_id,
        thread_id: orch_thread_id,
        request_id: "42",
        kind: ApprovalKind::Command,
        title: "cargo test",
        detail: "Run test suite",
    });

    let (status, resolve_body) = app
        .request(
            "POST",
            &format!("/workstreams/{ws_id}/approvals/42"),
            Some(json!({ "decision": "accept" })),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let resolved: Value = serde_json::from_str(&resolve_body).unwrap();
    assert_eq!(resolved["request_id"], "42");
    assert_eq!(resolved["decision"], "accept");
    assert_eq!(
        app.mock_runtime.resolved_approvals(),
        vec![(
            ws_id.to_string(),
            "42".to_string(),
            ApprovalDecisionKind::Accept
        )]
    );

    // Read the first two SSE frames from the stream (approval.requested + approval.resolved)
    let mut body = sse_resp.into_body();
    let mut collected = String::new();
    while !collected.contains("approval.resolved") {
        let frame = tokio::time::timeout(std::time::Duration::from_secs(2), body.frame())
            .await
            .expect("timed out waiting for SSE frame")
            .expect("stream ended early")
            .expect("frame error");
        if let Ok(data) = frame.into_data() {
            collected.push_str(&String::from_utf8_lossy(&data));
        }
    }

    assert!(collected.contains("event: approval.requested"));
    assert!(collected.contains("\"request_id\":\"42\""));
    assert!(collected.contains("event: approval.resolved"));
    assert!(collected.contains("\"decision\":\"accept\""));
}

#[tokio::test]
async fn tickets_crud_filters_and_local_markdown_sync() {
    let app = TestApp::new();

    // Create a workstream to link a ticket to
    let (_, ws_body) = app
        .request(
            "POST",
            "/workstreams",
            Some(json!({ "name": "Ticket Link WS" })),
        )
        .await;
    let ws_created: Value = serde_json::from_str(&ws_body).unwrap();
    let ws_id = ws_created["workstream"]["id"].as_str().unwrap().to_string();

    // Validation errors -> 400
    let (status, _) = app
        .request("POST", "/tickets", Some(json!({ "title": "   " })))
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _) = app
        .request(
            "POST",
            "/tickets",
            Some(json!({ "title": "Bad status", "status": "unknown" })),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _) = app
        .request(
            "POST",
            "/tickets",
            Some(json!({ "title": "Bad priority", "priority": "critical" })),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _) = app
        .request(
            "POST",
            "/tickets",
            Some(json!({ "title": "Missing WS", "workstream_id": "nonexistent-ws" })),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // 1. Create first ticket -> 201, key HAR-1, writes local .md file
    let (status, body1) = app
        .request(
            "POST",
            "/tickets",
            Some(json!({
                "title": "  Design local-first spec editor  ",
                "description_md": "# Spec\n\n- [ ] Rich editing\n- [ ] Markdown toggle",
                "status": "in_progress",
                "priority": "high",
                "workstream_id": ws_id
            })),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let t1: Value = serde_json::from_str(&body1).unwrap();
    let t1_id = t1["id"].as_str().unwrap();
    assert_eq!(t1["number"], 1);
    assert_eq!(t1["key"], "HAR-1");
    assert_eq!(t1["title"], "Design local-first spec editor");
    assert_eq!(t1["status"], "in_progress");
    assert_eq!(t1["priority"], "high");
    assert_eq!(t1["workstream_id"], ws_id);
    assert_eq!(t1["file_path"], "tickets/HAR-1.md");
    assert_eq!(
        t1["description_md"],
        "# Spec\n\n- [ ] Rich editing\n- [ ] Markdown toggle"
    );

    let md1_path = app.state.tickets_dir.join("HAR-1.md");
    assert!(md1_path.is_file());
    let md1_raw = std::fs::read_to_string(&md1_path).unwrap();
    assert!(md1_raw.contains("key: HAR-1"));
    assert!(md1_raw.contains("status: in_progress"));
    assert!(md1_raw.contains("- [ ] Rich editing"));

    // 2. Create second ticket with defaults -> HAR-2
    let (status, body2) = app
        .request(
            "POST",
            "/tickets",
            Some(json!({ "title": "Second ticket" })),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let t2: Value = serde_json::from_str(&body2).unwrap();
    let t2_id = t2["id"].as_str().unwrap();
    assert_eq!(t2["number"], 2);
    assert_eq!(t2["key"], "HAR-2");
    assert_eq!(t2["status"], "todo");
    assert_eq!(t2["priority"], "medium");
    assert!(t2["workstream_id"].is_null());

    // 3. List all + filter by status + filter by workstream_id
    let (status, all_body) = app.request("GET", "/tickets", None).await;
    assert_eq!(status, StatusCode::OK);
    let all: Value = serde_json::from_str(&all_body).unwrap();
    assert_eq!(all.as_array().unwrap().len(), 2);
    assert_eq!(all[0]["key"], "HAR-2");
    assert_eq!(all[1]["key"], "HAR-1");

    let (status, filtered_status_body) = app
        .request("GET", "/tickets?status=in_progress", None)
        .await;
    assert_eq!(status, StatusCode::OK);
    let filtered_status: Value = serde_json::from_str(&filtered_status_body).unwrap();
    assert_eq!(filtered_status.as_array().unwrap().len(), 1);
    assert_eq!(filtered_status[0]["id"], t1_id);

    let (status, filtered_ws_body) = app
        .request("GET", &format!("/tickets?workstream_id={ws_id}"), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    let filtered_ws: Value = serde_json::from_str(&filtered_ws_body).unwrap();
    assert_eq!(filtered_ws.as_array().unwrap().len(), 1);
    assert_eq!(filtered_ws[0]["id"], t1_id);

    // 4. External edit on local .md file is reflected by GET /tickets/{id}
    let edited_md = md1_raw.replace("- [ ] Rich editing", "- [x] Rich editing (edited locally)");
    std::fs::write(&md1_path, edited_md).unwrap();

    let (status, fetched_body) = app.request("GET", &format!("/tickets/{t1_id}"), None).await;
    assert_eq!(status, StatusCode::OK);
    let fetched: Value = serde_json::from_str(&fetched_body).unwrap();
    assert_eq!(
        fetched["description_md"],
        "# Spec\n\n- [x] Rich editing (edited locally)\n- [ ] Markdown toggle"
    );

    // 5. PATCH updates metadata + markdown body and rewrites disk file (including clearing workstream_id)
    let (status, patched_body) = app
        .request(
            "PATCH",
            &format!("/tickets/{t1_id}"),
            Some(json!({
                "title": "Updated spec title",
                "status": "in_review",
                "priority": "urgent",
                "workstream_id": null,
                "description_md": "## Final spec\n\nReady for review."
            })),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let patched: Value = serde_json::from_str(&patched_body).unwrap();
    assert_eq!(patched["title"], "Updated spec title");
    assert_eq!(patched["status"], "in_review");
    assert_eq!(patched["priority"], "urgent");
    assert!(patched["workstream_id"].is_null());
    assert_eq!(
        patched["description_md"],
        "## Final spec\n\nReady for review."
    );

    let md1_updated = std::fs::read_to_string(&md1_path).unwrap();
    assert!(md1_updated.contains("status: in_review"));
    assert!(md1_updated.contains("priority: urgent"));
    assert!(md1_updated.contains("workstream_id: null"));
    assert!(md1_updated.contains("## Final spec\n\nReady for review."));

    // 6. DELETE removes DB row and local .md file
    let (status, _) = app
        .request("DELETE", &format!("/tickets/{t1_id}"), None)
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert!(!md1_path.exists());

    let (status, _) = app.request("GET", &format!("/tickets/{t1_id}"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, _) = app
        .request("DELETE", &format!("/tickets/{t1_id}"), None)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Second ticket still exists
    let (status, _) = app.request("GET", &format!("/tickets/{t2_id}"), None).await;
    assert_eq!(status, StatusCode::OK);
}
