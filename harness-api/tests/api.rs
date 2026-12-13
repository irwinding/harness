use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use harness_api::{
    agents, db,
    runtime::{
        ApprovalDecisionKind, ApprovalKind, DynamicToolCallRequest, DynamicToolHandler,
        MockApprovalRequest, MockCodexRuntime, SandboxMode,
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
    repo_dir: PathBuf,
}

impl TestApp {
    fn new() -> Self {
        let mut conn = db::open_in_memory();
        db::run_migrations(&mut conn);

        let temp_dir = std::env::temp_dir().join(format!("harness-api-test-{}", shared::new_id()));
        std::fs::create_dir_all(&temp_dir).expect("create temp workspaces dir");

        let workspaces_dir = temp_dir.join("workspaces");
        let tickets_dir = temp_dir.join("tickets");
        let repo_dir = temp_dir.join("repo");
        std::fs::create_dir_all(&workspaces_dir).expect("create temp workspaces dir");
        std::fs::create_dir_all(&tickets_dir).expect("create temp tickets dir");
        std::fs::create_dir_all(&repo_dir).expect("create temp repo dir");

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
            repo_dir,
        }
    }

    fn repo_path(&self) -> String {
        self.repo_dir.to_string_lossy().into_owned()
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
            Some(json!({ "name": "  Investigate auth bug  ", "repo_path": app.repo_path() })),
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

    // Orchestrator thread was started with workspace-write sandbox derived from DB RBAC,
    // lean workstream developerInstructions, and spawn_worker dynamic tool carrying live models.
    let starts = app.mock_runtime.recorded_thread_starts();
    assert_eq!(starts.len(), 1);
    assert_eq!(starts[0].config.sandbox, SandboxMode::WorkspaceWrite);
    assert_eq!(starts[0].config.approval_policy, "on-request");
    assert_eq!(starts[0].config.dynamic_tools.len(), 1);
    let spawn_tool = &starts[0].config.dynamic_tools[0];
    assert_eq!(spawn_tool.name, "spawn_worker");
    assert!(spawn_tool.description.contains("quick lookups"));
    assert_eq!(
        spawn_tool.input_schema["properties"]["model"]["enum"],
        json!(["gpt-6.2-sol", "gpt-6.2-astra", "gpt-5.3-codex"])
    );
    let instructions = starts[0].config.developer_instructions.as_deref().unwrap();
    assert!(instructions.contains(ws_id));
    assert!(!instructions.contains("spawn_worker"));
    assert!(!instructions.contains("gpt-6.2-sol"));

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
        .request(
            "POST",
            "/workstreams",
            Some(json!({ "name": "   ", "repo_path": app.repo_path() })),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn spawn_worker_via_dynamic_tool_routes_model_effort_and_enforces_rbac() {
    let app = TestApp::new();
    let handler = agents::tools::SpawnWorkerToolHandler::new(app.state.db.clone());

    let (_, ws_body) = app
        .request(
            "POST",
            "/workstreams",
            Some(json!({ "name": "Audit API", "repo_path": app.repo_path() })),
        )
        .await;
    let created: Value = serde_json::from_str(&ws_body).unwrap();
    let ws_id = created["workstream"]["id"].as_str().unwrap();
    let orch_id = created["orchestrator"]["id"].as_str().unwrap();
    let orch_thread_id = created["orchestrator"]["thread_id"].as_str().unwrap();

    // Legacy HTTP endpoint POST /workstreams/{id}/workers is removed
    let (status, _) = app
        .request(
            "POST",
            &format!("/workstreams/{ws_id}/workers"),
            Some(json!({ "name": "Legacy", "prompt": "Should fail" })),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Blank worker name -> error tool response
    let resp = handler
        .handle(
            app.mock_runtime.as_ref(),
            DynamicToolCallRequest {
                workstream_id: ws_id.to_string(),
                call_id: "call_1".to_string(),
                thread_id: orch_thread_id.to_string(),
                turn_id: "turn_1".to_string(),
                tool: "spawn_worker".to_string(),
                arguments: json!({ "name": "   ", "prompt": "Check logs" }),
                namespace: None,
            },
        )
        .await;
    assert!(!resp.success);

    // Blank prompt -> error tool response
    let resp = handler
        .handle(
            app.mock_runtime.as_ref(),
            DynamicToolCallRequest {
                workstream_id: ws_id.to_string(),
                call_id: "call_2".to_string(),
                thread_id: orch_thread_id.to_string(),
                turn_id: "turn_1".to_string(),
                tool: "spawn_worker".to_string(),
                arguments: json!({ "name": "Inspect logs", "prompt": "   " }),
                namespace: None,
            },
        )
        .await;
    assert!(!resp.success);

    // Missing workstream -> error tool response
    let resp = handler
        .handle(
            app.mock_runtime.as_ref(),
            DynamicToolCallRequest {
                workstream_id: "missing-ws".to_string(),
                call_id: "call_3".to_string(),
                thread_id: orch_thread_id.to_string(),
                turn_id: "turn_1".to_string(),
                tool: "spawn_worker".to_string(),
                arguments: json!({ "name": "Worker", "prompt": "Run check" }),
                namespace: None,
            },
        )
        .await;
    assert!(!resp.success);

    // Valid worker spawn with explicit valid model + effort
    let resp = handler
        .handle(
            app.mock_runtime.as_ref(),
            DynamicToolCallRequest {
                workstream_id: ws_id.to_string(),
                call_id: "call_4".to_string(),
                thread_id: orch_thread_id.to_string(),
                turn_id: "turn_1".to_string(),
                tool: "spawn_worker".to_string(),
                arguments: json!({
                    "name": "Inspect logs",
                    "prompt": "Find error lines",
                    "model": "gpt-5.3-codex",
                    "effort": "low"
                }),
                namespace: None,
            },
        )
        .await;
    assert!(resp.success);
    let worker1: Value = serde_json::from_str(&resp.text).unwrap();
    let worker1_id = worker1["id"].as_str().unwrap();
    let worker1_thread_id = worker1["thread_id"].as_str().unwrap();
    assert_eq!(worker1["name"], "Inspect logs");
    assert_eq!(worker1["role_name"], "worker");
    assert_eq!(worker1["status"], "running");
    assert!(worker1["turn_id"].as_str().is_some());
    assert_eq!(worker1["model"], "gpt-5.3-codex");
    assert_eq!(worker1["effort"], "low");

    // Valid worker spawn with unknown model + unsupported effort falls back cleanly to None
    let resp = handler
        .handle(
            app.mock_runtime.as_ref(),
            DynamicToolCallRequest {
                workstream_id: ws_id.to_string(),
                call_id: "call_5".to_string(),
                thread_id: orch_thread_id.to_string(),
                turn_id: "turn_1".to_string(),
                tool: "spawn_worker".to_string(),
                arguments: json!({
                    "name": "Read Cargo.toml",
                    "prompt": "List dependencies",
                    "model": "nonexistent-model",
                    "effort": "ultra-max"
                }),
                namespace: None,
            },
        )
        .await;
    assert!(resp.success);
    let worker2: Value = serde_json::from_str(&resp.text).unwrap();
    assert_eq!(worker2["status"], "running");
    assert!(worker2["model"].is_null());
    assert!(worker2["effort"].is_null());

    // Worker thread attempting to call spawn_worker is denied via DB RBAC
    let worker_attempt = handler
        .handle(
            app.mock_runtime.as_ref(),
            DynamicToolCallRequest {
                workstream_id: ws_id.to_string(),
                call_id: "call_6".to_string(),
                thread_id: worker1_thread_id.to_string(),
                turn_id: "turn_2".to_string(),
                tool: "spawn_worker".to_string(),
                arguments: json!({
                    "name": "Nested worker",
                    "prompt": "Should be denied"
                }),
                namespace: None,
            },
        )
        .await;
    assert!(!worker_attempt.success);
    assert!(worker_attempt.text.contains("worker:spawn"));

    // Verify workers got read-only sandbox and NO dynamicTools
    let starts = app.mock_runtime.recorded_thread_starts();
    assert_eq!(starts.len(), 3);
    assert_eq!(starts[0].config.dynamic_tools.len(), 1);
    assert_eq!(starts[1].config.sandbox, SandboxMode::ReadOnly);
    assert!(starts[1].config.dynamic_tools.is_empty());
    assert_eq!(starts[2].config.sandbox, SandboxMode::ReadOnly);
    assert!(starts[2].config.dynamic_tools.is_empty());

    // Verify MockCodexRuntime received resolved model + effort on worker turns
    let turns = app.mock_runtime.recorded_turn_starts();
    assert_eq!(turns.len(), 2);
    assert_eq!(turns[0].model.as_deref(), Some("gpt-5.3-codex"));
    assert_eq!(turns[0].effort.as_deref(), Some("low"));
    assert_eq!(turns[1].model, None);
    assert_eq!(turns[1].effort, None);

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
        .request("GET", &format!("/agents/{worker1_id}"), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    let worker_detail: Value = serde_json::from_str(&worker_detail_body).unwrap();
    assert_eq!(worker_detail["permissions"], json!(["workspace:read"]));
}

#[tokio::test]
async fn spawn_worker_dynamic_tool_fails_when_rbac_permission_revoked() {
    let app = TestApp::new();
    let handler = agents::tools::SpawnWorkerToolHandler::new(app.state.db.clone());

    let (_, ws_body) = app
        .request(
            "POST",
            "/workstreams",
            Some(json!({ "name": "Restricted", "repo_path": app.repo_path() })),
        )
        .await;
    let created: Value = serde_json::from_str(&ws_body).unwrap();
    let ws_id = created["workstream"]["id"].as_str().unwrap();
    let orch_thread_id = created["orchestrator"]["thread_id"].as_str().unwrap();

    // Revoke worker:spawn from orchestrator in DB
    {
        let conn = app.state.db.lock().unwrap();
        conn.execute(
            "DELETE FROM role_permissions WHERE role_name = 'orchestrator' AND permission_name = 'worker:spawn'",
            [],
        )
        .unwrap();
    }

    let resp = handler
        .handle(
            app.mock_runtime.as_ref(),
            DynamicToolCallRequest {
                workstream_id: ws_id.to_string(),
                call_id: "call_denied".to_string(),
                thread_id: orch_thread_id.to_string(),
                turn_id: "turn_1".to_string(),
                tool: "spawn_worker".to_string(),
                arguments: json!({
                    "name": "Should be blocked",
                    "prompt": "Inspect files"
                }),
                namespace: None,
            },
        )
        .await;
    assert!(!resp.success);
    assert!(resp.text.contains("worker:spawn"));
}

#[tokio::test]
async fn agent_turns_conflict_lazy_resume_and_thread_history() {
    let app = TestApp::new();

    let (_, ws_body) = app
        .request(
            "POST",
            "/workstreams",
            Some(json!({ "name": "Turn test", "repo_path": app.repo_path() })),
        )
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

    // Second prompt while running steers the active turn -> 202 Accepted with same turn_id
    let first_turn_id = turn_resp["turn_id"].as_str().unwrap().to_string();
    let (status, steer_body) = app
        .request(
            "POST",
            &format!("/agents/{orch_id}/turns"),
            Some(json!({ "prompt": "Also check workspace dependencies" })),
        )
        .await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let steer_resp: Value = serde_json::from_str(&steer_body).unwrap();
    assert_eq!(steer_resp["agent_id"], orch_id);
    assert_eq!(steer_resp["thread_id"], orch_thread_id);
    assert_eq!(steer_resp["turn_id"], first_turn_id);
    assert_eq!(steer_resp["status"], "running");

    let steers = app.mock_runtime.recorded_turn_steers();
    assert_eq!(steers.len(), 1);
    assert_eq!(steers[0].turn_id, first_turn_id);
    assert_eq!(steers[0].prompt, "Also check workspace dependencies");

    // GET /agents/{id}/thread returns normalized turn history including the steered message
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
    assert_eq!(history["turns"][0]["items"][2]["kind"], "user_message");
    assert_eq!(
        history["turns"][0]["items"][2]["text"],
        "Also check workspace dependencies"
    );

    // If the active turn finished before steer_turn ran (NoActiveTurn), fall through to a new turn
    app.mock_runtime.clear_active_turn(orch_thread_id);
    let (status, fallback_body) = app
        .request(
            "POST",
            &format!("/agents/{orch_id}/turns"),
            Some(json!({ "prompt": "Start fresh turn" })),
        )
        .await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let fallback_resp: Value = serde_json::from_str(&fallback_body).unwrap();
    assert_ne!(fallback_resp["turn_id"], first_turn_id);
    assert_eq!(fallback_resp["status"], "running");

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
            Some(json!({ "name": "Approval SSE", "repo_path": app.repo_path() })),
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

    // 1. Create first ticket -> 201, key HAR-1, writes local .md file
    let (status, body1) = app
        .request(
            "POST",
            "/tickets",
            Some(json!({
                "title": "  Design local-first spec editor  ",
                "description_md": "# Spec\n\n- [ ] Rich editing\n- [ ] Markdown toggle",
                "status": "in_progress",
                "priority": "high"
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

    // 3. List all + filter by status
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

    // 5. PATCH updates metadata + markdown body and rewrites disk file
    let (status, patched_body) = app
        .request(
            "PATCH",
            &format!("/tickets/{t1_id}"),
            Some(json!({
                "title": "Updated spec title",
                "status": "in_review",
                "priority": "urgent",
                "description_md": "## Final spec\n\nReady for review."
            })),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let patched: Value = serde_json::from_str(&patched_body).unwrap();
    assert_eq!(patched["title"], "Updated spec title");
    assert_eq!(patched["status"], "in_review");
    assert_eq!(patched["priority"], "urgent");
    assert_eq!(
        patched["description_md"],
        "## Final spec\n\nReady for review."
    );

    let md1_updated = std::fs::read_to_string(&md1_path).unwrap();
    assert!(md1_updated.contains("status: in_review"));
    assert!(md1_updated.contains("priority: urgent"));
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

#[tokio::test]
async fn patch_workstream_renames_and_validates() {
    let app = TestApp::new();

    let (status, body) = app
        .request(
            "POST",
            "/workstreams",
            Some(json!({ "name": "Initial stream", "repo_path": app.repo_path() })),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let created: Value = serde_json::from_str(&body).unwrap();
    let ws_id = created["workstream"]["id"].as_str().unwrap();

    // Valid rename (trimmed)
    let (status, body) = app
        .request(
            "PATCH",
            &format!("/workstreams/{ws_id}"),
            Some(json!({ "name": "  Renamed stream  " })),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let updated: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(updated["id"], ws_id);
    assert_eq!(updated["name"], "Renamed stream");
    assert_eq!(updated["status"], "active");

    // Verify persisted via GET
    let (status, body) = app
        .request("GET", &format!("/workstreams/{ws_id}"), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    let fetched: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(fetched["name"], "Renamed stream");

    // Blank name -> 400
    let (status, _) = app
        .request(
            "PATCH",
            &format!("/workstreams/{ws_id}"),
            Some(json!({ "name": "   " })),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Empty body (neither name nor status) -> 400
    let (status, _) = app
        .request("PATCH", &format!("/workstreams/{ws_id}"), Some(json!({})))
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Missing workstream -> 404
    let (status, _) = app
        .request(
            "PATCH",
            "/workstreams/nonexistent-id",
            Some(json!({ "name": "Does not exist" })),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn patch_workstream_archives_and_filters_list() {
    let app = TestApp::new();

    let (_, body_a) = app
        .request(
            "POST",
            "/workstreams",
            Some(json!({ "name": "Stream A", "repo_path": app.repo_path() })),
        )
        .await;
    let created_a: Value = serde_json::from_str(&body_a).unwrap();
    let ws_a = created_a["workstream"]["id"].as_str().unwrap();
    let workspace_a = created_a["workstream"]["workspace_path"].as_str().unwrap();

    let (_, body_b) = app
        .request(
            "POST",
            "/workstreams",
            Some(json!({ "name": "Stream B", "repo_path": app.repo_path() })),
        )
        .await;
    let created_b: Value = serde_json::from_str(&body_b).unwrap();
    let ws_b = created_b["workstream"]["id"].as_str().unwrap();

    // Archive Stream A
    let (status, body) = app
        .request(
            "PATCH",
            &format!("/workstreams/{ws_a}"),
            Some(json!({ "status": "archived" })),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let archived: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(archived["status"], "archived");

    // Archiving shuts down runtime for Stream A and leaves workspace directory intact
    assert_eq!(
        app.mock_runtime.shutdown_workstreams(),
        vec![ws_a.to_string()]
    );
    assert!(std::path::Path::new(workspace_a).exists());

    // Default GET /workstreams returns only active workstreams
    let (status, body) = app.request("GET", "/workstreams", None).await;
    assert_eq!(status, StatusCode::OK);
    let active_list: Vec<Value> = serde_json::from_str(&body).unwrap();
    assert_eq!(active_list.len(), 1);
    assert_eq!(active_list[0]["id"], ws_b);

    // GET /workstreams?include_archived=true returns both
    let (status, body) = app
        .request("GET", "/workstreams?include_archived=true", None)
        .await;
    assert_eq!(status, StatusCode::OK);
    let all_list: Vec<Value> = serde_json::from_str(&body).unwrap();
    assert_eq!(all_list.len(), 2);
    assert!(
        all_list
            .iter()
            .any(|w| w["id"] == ws_a && w["status"] == "archived")
    );
    assert!(
        all_list
            .iter()
            .any(|w| w["id"] == ws_b && w["status"] == "active")
    );

    // GET /workstreams/{id} still returns archived workstream
    let (status, body) = app
        .request("GET", &format!("/workstreams/{ws_a}"), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    let fetched: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(fetched["status"], "archived");
}

#[tokio::test]
async fn list_models_and_forward_model_and_effort_on_start_turn() {
    let app = TestApp::new();

    // GET /models returns deterministic list from runtime
    let (status, models_body) = app.request("GET", "/models", None).await;
    assert_eq!(status, StatusCode::OK);
    let models: Value = serde_json::from_str(&models_body).unwrap();
    let arr = models.as_array().unwrap();
    assert!(arr.len() >= 2);
    assert_eq!(arr[0]["id"], "gpt-6.2-sol");
    assert_eq!(arr[0]["is_default"], true);
    assert!(
        arr[0]["supported_reasoning_efforts"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "high")
    );

    // Create workstream and orchestrator
    let (_, ws_body) = app
        .request(
            "POST",
            "/workstreams",
            Some(json!({ "name": "Model test", "repo_path": app.repo_path() })),
        )
        .await;
    let created: Value = serde_json::from_str(&ws_body).unwrap();
    let orch_id = created["orchestrator"]["id"].as_str().unwrap();

    // Blank model or effort -> 400
    let (status, _) = app
        .request(
            "POST",
            &format!("/agents/{orch_id}/turns"),
            Some(json!({ "prompt": "Hello", "model": "   " })),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _) = app
        .request(
            "POST",
            &format!("/agents/{orch_id}/turns"),
            Some(json!({ "prompt": "Hello", "effort": "  " })),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Valid turn with model + effort -> 202 and forwarded to runtime
    let (status, _) = app
        .request(
            "POST",
            &format!("/agents/{orch_id}/turns"),
            Some(json!({
                "prompt": "Explain ownership",
                "model": " gpt-6.2-astra ",
                "effort": " xhigh "
            })),
        )
        .await;
    assert_eq!(status, StatusCode::ACCEPTED);

    let recorded = app.mock_runtime.recorded_turn_starts();
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0].prompt, "Explain ownership");
    assert_eq!(recorded[0].model.as_deref(), Some("gpt-6.2-astra"));
    assert_eq!(recorded[0].effort.as_deref(), Some("xhigh"));
    assert_eq!(
        recorded[0].autonomy,
        Some(harness_api::agents::model::AutonomyLevel::Default)
    );

    // Explicit autonomy on an anchored workstream preserves writable_roots
    let repo_dir = app.temp_dir.join("autonomy-repo");
    std::fs::create_dir_all(&repo_dir).expect("create repo dir");
    let (status, created_body) = app
        .request(
            "POST",
            "/workstreams",
            Some(json!({
                "name": "Autonomy WS",
                "repo_path": repo_dir.to_string_lossy()
            })),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let created_ws: Value = serde_json::from_str(&created_body).unwrap();
    let anchored_orch_id = created_ws["orchestrator"]["id"].as_str().unwrap();
    let ws_space = created_ws["workstream"]["workspace_path"].as_str().unwrap();
    let canonical_ws_space = std::fs::canonicalize(ws_space)
        .unwrap()
        .to_string_lossy()
        .into_owned();

    let (status, _) = app
        .request(
            "POST",
            &format!("/agents/{anchored_orch_id}/turns"),
            Some(json!({
                "prompt": "Run checks",
                "autonomy": "workspace_auto"
            })),
        )
        .await;
    assert_eq!(status, StatusCode::ACCEPTED);

    let recorded = app.mock_runtime.recorded_turn_starts();
    assert_eq!(recorded.len(), 2);
    assert_eq!(
        recorded[1].autonomy,
        Some(harness_api::agents::model::AutonomyLevel::WorkspaceAuto)
    );
    assert_eq!(recorded[1].writable_roots, vec![canonical_ws_space]);

    // Invalid autonomy value is rejected with 4xx
    let (status, _) = app
        .request(
            "POST",
            &format!("/agents/{anchored_orch_id}/turns"),
            Some(json!({
                "prompt": "Invalid",
                "autonomy": "god_mode"
            })),
        )
        .await;
    assert!(status.is_client_error());
}

#[tokio::test]
async fn interrupt_agent_turn_forwards_to_runtime_and_handles_idle_gracefully() {
    let app = TestApp::new();
    let (status, created_body) = app
        .request(
            "POST",
            "/workstreams",
            Some(json!({
                "name": "Interrupt WS",
                "repo_path": app.temp_dir.to_string_lossy()
            })),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let created: Value = serde_json::from_str(&created_body).unwrap();
    let orch_id = created["orchestrator"]["id"].as_str().unwrap().to_string();

    // 1. Start a turn so the agent has an active turn
    let (status, body) = app
        .request(
            "POST",
            &format!("/agents/{orch_id}/turns"),
            Some(json!({ "prompt": "Long running task" })),
        )
        .await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let started: Value = serde_json::from_str(&body).unwrap();
    let expected_turn_id = started["turn_id"].as_str().unwrap().to_string();

    // 2. Interrupt the active turn -> 202 and runtime records interrupt
    let (status, body) = app
        .request("POST", &format!("/agents/{orch_id}/interrupt"), None)
        .await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let resp: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(resp["agent_id"], orch_id);

    let interrupts = app.mock_runtime.recorded_turn_interrupts();
    assert_eq!(interrupts.len(), 1);
    assert_eq!(interrupts[0].turn_id, expected_turn_id);

    // 3. Interrupting again when no active turn exists handles gracefully and marks idle
    let (status, body) = app
        .request("POST", &format!("/agents/{orch_id}/interrupt"), None)
        .await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let resp: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(resp["status"], "idle");

    // 4. Unknown agent -> 404
    let (status, _) = app
        .request("POST", "/agents/nonexistent/interrupt", None)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn create_workstreams_anchored_to_existing_directory_and_validate_paths() {
    let app = TestApp::new();

    let repo_dir = app.temp_dir.join("my-local-repo");
    std::fs::create_dir_all(&repo_dir).expect("create repo dir");
    let canonical_repo = std::fs::canonicalize(&repo_dir)
        .expect("canonicalize repo dir")
        .to_string_lossy()
        .into_owned();

    // 1. Create a workstream anchored to an existing directory
    let (status, body) = app
        .request(
            "POST",
            "/workstreams",
            Some(json!({
                "name": "Anchored 1",
                "repo_path": repo_dir.to_string_lossy()
            })),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let created_1: Value = serde_json::from_str(&body).unwrap();
    let ws1_id = created_1["workstream"]["id"].as_str().unwrap();
    let ws1_space = app
        .state
        .workspaces_dir
        .join(ws1_id)
        .to_string_lossy()
        .into_owned();
    let ws1_canonical_space = std::fs::canonicalize(&ws1_space)
        .unwrap()
        .to_string_lossy()
        .into_owned();
    assert_eq!(created_1["workstream"]["workspace_path"], ws1_space);
    assert_eq!(created_1["workstream"]["repo_path"], canonical_repo);
    assert!(std::path::Path::new(&ws1_space).is_dir());

    // 2. Create a second workstream anchored to the SAME repo_path (each gets its own Shared File Space)
    let (status, body) = app
        .request(
            "POST",
            "/workstreams",
            Some(json!({
                "name": "Anchored 2",
                "repo_path": format!("  {}  ", repo_dir.display())
            })),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let created_2: Value = serde_json::from_str(&body).unwrap();
    let ws2_id = created_2["workstream"]["id"].as_str().unwrap();
    let ws2_space = app
        .state
        .workspaces_dir
        .join(ws2_id)
        .to_string_lossy()
        .into_owned();
    let ws2_canonical_space = std::fs::canonicalize(&ws2_space)
        .unwrap()
        .to_string_lossy()
        .into_owned();
    assert_eq!(created_2["workstream"]["workspace_path"], ws2_space);
    assert_eq!(created_2["workstream"]["repo_path"], canonical_repo);
    assert_ne!(ws1_id, ws2_id);
    assert_ne!(ws1_space, ws2_space);

    // Verify Codex runtime received canonical repo_path as cwd, Shared File Space as writable_root,
    // and developerInstructions mentioning the Shared File Space
    let starts = app.mock_runtime.recorded_thread_starts();
    assert_eq!(starts.len(), 2);
    assert_eq!(starts[0].config.cwd, canonical_repo);
    assert_eq!(
        starts[0].config.writable_roots,
        vec![ws1_canonical_space.clone()]
    );
    assert!(
        starts[0]
            .config
            .developer_instructions
            .as_deref()
            .unwrap()
            .contains(&ws1_canonical_space)
    );
    assert_eq!(starts[1].config.cwd, canonical_repo);
    assert_eq!(starts[1].config.writable_roots, vec![ws2_canonical_space]);

    // 3. Spawning a read-only worker on an anchored workstream uses repo_path as cwd with no writable_roots or dynamicTools
    let handler = agents::tools::SpawnWorkerToolHandler::new(app.state.db.clone());
    let orch1_thread_id = created_1["orchestrator"]["thread_id"].as_str().unwrap();
    let resp = handler
        .handle(
            app.mock_runtime.as_ref(),
            DynamicToolCallRequest {
                workstream_id: ws1_id.to_string(),
                call_id: "call_anchored".to_string(),
                thread_id: orch1_thread_id.to_string(),
                turn_id: "turn_1".to_string(),
                tool: "spawn_worker".to_string(),
                arguments: json!({
                    "name": "Inspector",
                    "prompt": "Inspect repository layout"
                }),
                namespace: None,
            },
        )
        .await;
    assert!(resp.success);
    let starts = app.mock_runtime.recorded_thread_starts();
    assert_eq!(starts.len(), 3);
    assert_eq!(starts[2].config.cwd, canonical_repo);
    assert_eq!(starts[2].config.sandbox, SandboxMode::ReadOnly);
    assert!(starts[2].config.writable_roots.is_empty());
    assert!(starts[2].config.dynamic_tools.is_empty());

    // 4. Missing or blank repo_path is rejected with 400 Bad Request
    let (status, _) = app
        .request(
            "POST",
            "/workstreams",
            Some(json!({
                "name": "Missing repo_path field"
            })),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _) = app
        .request(
            "POST",
            "/workstreams",
            Some(json!({
                "name": "Blank repo_path",
                "repo_path": "   "
            })),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // 5. Reject non-existent path with 400 Bad Request
    let missing_path = app.temp_dir.join("does-not-exist");
    let (status, _) = app
        .request(
            "POST",
            "/workstreams",
            Some(json!({
                "name": "Missing dir",
                "repo_path": missing_path.to_string_lossy()
            })),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // 6. Reject regular file path with 400 Bad Request
    let file_path = app.temp_dir.join("not-a-dir.txt");
    std::fs::write(&file_path, "hello").expect("write temp file");
    let (status, _) = app
        .request(
            "POST",
            "/workstreams",
            Some(json!({
                "name": "File path",
                "repo_path": file_path.to_string_lossy()
            })),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn get_agent_thread_returns_persisted_history_after_restart() {
    let app = TestApp::new();

    let (status, ws_body) = app
        .request(
            "POST",
            "/workstreams",
            Some(json!({ "name": "Restart persistence", "repo_path": app.repo_path() })),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let created: Value = serde_json::from_str(&ws_body).unwrap();
    let orch_id = created["orchestrator"]["id"].as_str().unwrap();

    // Start a turn so the user message and turn row are persisted in SQLite
    let (status, turn_body) = app
        .request(
            "POST",
            &format!("/agents/{orch_id}/turns"),
            Some(json!({ "prompt": "Remember this across restart" })),
        )
        .await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let started: Value = serde_json::from_str(&turn_body).unwrap();
    let turn_id = started["turn_id"].as_str().unwrap();

    // Persist an assistant reply and mark the turn completed in SQLite (as ProcessCodexRuntime does)
    {
        let conn = app.state.db.lock().unwrap();
        let now = shared::now_utc();
        agents::repo::upsert_turn_item(
            &conn,
            turn_id,
            orch_id,
            &harness_api::runtime::ThreadItemView {
                id: "msg_persisted_1".to_string(),
                kind: "agent_message".to_string(),
                text: Some("Persisted assistant reply".to_string()),
                command: None,
                status: None,
                output: None,
            },
            &now,
        )
        .unwrap();
        agents::repo::update_turn_status(&conn, turn_id, "completed", &now).unwrap();
    }

    // Simulate a server restart: clear runtime threads and force ThreadNotLoaded on unloaded reads
    app.mock_runtime.reset_for_restart();
    app.mock_runtime.set_fail_read_when_unloaded(true);

    let (status, thread_body) = app
        .request("GET", &format!("/agents/{orch_id}/thread"), None)
        .await;
    assert_eq!(status, StatusCode::OK);

    let history: Value = serde_json::from_str(&thread_body).unwrap();
    let turns = history["turns"].as_array().unwrap();
    assert_eq!(turns.len(), 1);
    assert_eq!(turns[0]["id"], turn_id);
    assert_eq!(turns[0]["status"], "completed");
    let items = turns[0]["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0]["kind"], "user_message");
    assert_eq!(items[0]["text"], "Remember this across restart");
    assert_eq!(items[1]["kind"], "agent_message");
    assert_eq!(items[1]["text"], "Persisted assistant reply");
}

#[tokio::test]
async fn start_turn_falls_back_to_start_thread_when_resume_has_no_rollout() {
    let app = TestApp::new();

    let (status, ws_body) = app
        .request(
            "POST",
            "/workstreams",
            Some(json!({ "name": "Rollout fallback", "repo_path": app.repo_path() })),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let created: Value = serde_json::from_str(&ws_body).unwrap();
    let orch_id = created["orchestrator"]["id"].as_str().unwrap();
    let old_thread_id = created["orchestrator"]["thread_id"].as_str().unwrap();

    // First turn succeeds on the original thread
    let (status, first_body) = app
        .request(
            "POST",
            &format!("/agents/{orch_id}/turns"),
            Some(json!({ "prompt": "Turn before restart" })),
        )
        .await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let first_turn: Value = serde_json::from_str(&first_body).unwrap();
    let first_turn_id = first_turn["turn_id"].as_str().unwrap();

    // Mark agent idle/done so a second turn can start
    {
        let conn = app.state.db.lock().unwrap();
        let now = shared::now_utc();
        agents::repo::update_status(&conn, orch_id, agents::model::AgentStatus::Done, &now)
            .unwrap();
        agents::repo::update_turn_status(&conn, first_turn_id, "completed", &now).unwrap();
    }

    // Simulate server restart where Codex has no rollout for the old thread ID
    app.mock_runtime.reset_for_restart();
    app.mock_runtime.fail_resume_for(
        old_thread_id,
        harness_api::runtime::RuntimeError::ProtocolError(
            "-32000: no rollout found for thread".to_string(),
        ),
    );

    // Second turn should fall back to start_thread, persist the new thread_id, and run the turn
    let (status, second_body) = app
        .request(
            "POST",
            &format!("/agents/{orch_id}/turns"),
            Some(json!({ "prompt": "Turn after restart" })),
        )
        .await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let second_turn: Value = serde_json::from_str(&second_body).unwrap();
    let new_thread_id = second_turn["thread_id"].as_str().unwrap();
    assert_ne!(new_thread_id, old_thread_id);

    // Verify new thread_id was persisted in SQLite
    let (status, detail_body) = app
        .request("GET", &format!("/agents/{orch_id}"), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    let detail: Value = serde_json::from_str(&detail_body).unwrap();
    assert_eq!(detail["agent"]["thread_id"], new_thread_id);

    // Verify GET /agents/{id}/thread merges the historical turn from SQLite + the new live turn
    let (status, thread_body) = app
        .request("GET", &format!("/agents/{orch_id}/thread"), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    let history: Value = serde_json::from_str(&thread_body).unwrap();
    assert_eq!(history["thread_id"], new_thread_id);
    let turns = history["turns"].as_array().unwrap();
    assert_eq!(turns.len(), 2);
    assert_eq!(turns[0]["id"], first_turn_id);
    assert_eq!(turns[0]["items"][0]["text"], "Turn before restart");
    assert_eq!(turns[1]["id"], second_turn["turn_id"]);
    assert_eq!(turns[1]["items"][0]["text"], "Turn after restart");
}

#[tokio::test]
async fn workstream_files_list_sorts_filters_and_rejects_traversal() {
    let app = TestApp::new();

    let (status, body) = app
        .request(
            "POST",
            "/workstreams",
            Some(json!({ "name": "Files WS", "repo_path": app.repo_path() })),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let created: Value = serde_json::from_str(&body).unwrap();
    let ws_id = created["workstream"]["id"].as_str().unwrap();
    let ws_path = PathBuf::from(created["workstream"]["workspace_path"].as_str().unwrap());

    // Populate shared workspace with dirs, files, ignored dirs, and nested files
    std::fs::create_dir_all(ws_path.join("zeta-dir")).unwrap();
    std::fs::create_dir_all(ws_path.join("alpha-dir")).unwrap();
    std::fs::create_dir_all(ws_path.join(".git")).unwrap();
    std::fs::create_dir_all(ws_path.join("node_modules")).unwrap();
    std::fs::create_dir_all(ws_path.join("target")).unwrap();
    std::fs::create_dir_all(ws_path.join("dist")).unwrap();
    std::fs::create_dir_all(ws_path.join(".tanstack")).unwrap();
    std::fs::write(ws_path.join("notes.md"), "# Notes\n").unwrap();
    std::fs::write(ws_path.join("a-plan.md"), "plan").unwrap();
    std::fs::write(ws_path.join("alpha-dir/child.txt"), "inside").unwrap();

    // Symlink pointing outside workspace
    let outside_dir = app.temp_dir.join("outside-secret");
    std::fs::create_dir_all(&outside_dir).unwrap();
    std::fs::write(outside_dir.join("secret.txt"), "top secret").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&outside_dir, ws_path.join("escape-link")).unwrap();

    // Root listing: dirs first (sorted), then files (sorted), ignored dirs & escaping symlinks skipped
    let (status, list_body) = app
        .request("GET", &format!("/workstreams/{ws_id}/files"), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    let listed: Value = serde_json::from_str(&list_body).unwrap();
    assert_eq!(listed["root"], "shared");
    assert_eq!(listed["path"], "");
    let entries = listed["entries"].as_array().unwrap();
    let names: Vec<&str> = entries
        .iter()
        .map(|e| e["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        vec!["alpha-dir", "zeta-dir", "a-plan.md", "notes.md"]
    );
    assert_eq!(entries[0]["kind"], "dir");
    assert!(entries[0]["size"].is_null());
    assert_eq!(entries[2]["kind"], "file");
    assert_eq!(entries[2]["size"], 4);

    // Subdirectory listing
    let (status, sub_body) = app
        .request(
            "GET",
            &format!("/workstreams/{ws_id}/files?path=alpha-dir"),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let sub: Value = serde_json::from_str(&sub_body).unwrap();
    assert_eq!(sub["path"], "alpha-dir");
    assert_eq!(sub["entries"][0]["path"], "alpha-dir/child.txt");

    // Traversal with .. returns 400
    let (status, _) = app
        .request(
            "GET",
            &format!("/workstreams/{ws_id}/files?path=../repo"),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Symlink escape returns 400
    #[cfg(unix)]
    {
        let (status, _) = app
            .request(
                "GET",
                &format!("/workstreams/{ws_id}/files?path=escape-link"),
                None,
            )
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }

    // Missing directory returns 404
    let (status, _) = app
        .request(
            "GET",
            &format!("/workstreams/{ws_id}/files?path=does-not-exist"),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Missing workstream returns 404
    let (status, _) = app
        .request("GET", "/workstreams/nonexistent-ws/files", None)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn workstream_file_content_supports_shared_repo_binary_truncation_and_containment() {
    let app = TestApp::new();

    let (status, body) = app
        .request(
            "POST",
            "/workstreams",
            Some(json!({ "name": "Content WS", "repo_path": app.repo_path() })),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let created: Value = serde_json::from_str(&body).unwrap();
    let ws_id = created["workstream"]["id"].as_str().unwrap();
    let ws_path = PathBuf::from(created["workstream"]["workspace_path"].as_str().unwrap());

    // Shared text file, binary file, and oversized (>512 KiB) file
    std::fs::write(ws_path.join("spec.md"), "line 1\nline 2\n").unwrap();
    std::fs::write(
        ws_path.join("image.bin"),
        [0x89, 0x50, 0x4e, 0x47, 0x00, 0x01],
    )
    .unwrap();
    let big_bytes = vec![b'x'; 512 * 1024 + 64];
    std::fs::write(ws_path.join("large.log"), &big_bytes).unwrap();

    // Repo file
    let repo_file = app.repo_dir.join("src_main.rs");
    std::fs::write(&repo_file, "fn main() {}\n").unwrap();
    let repo_file_abs = std::fs::canonicalize(&repo_file)
        .unwrap()
        .to_string_lossy()
        .into_owned();

    // Outside file
    let outside_file = app.temp_dir.join("outside.txt");
    std::fs::write(&outside_file, "forbidden").unwrap();
    let outside_abs = std::fs::canonicalize(&outside_file)
        .unwrap()
        .to_string_lossy()
        .into_owned();

    // Read shared file by relative path
    let (status, resp_body) = app
        .request(
            "GET",
            &format!("/workstreams/{ws_id}/files/content?path=spec.md"),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let resp: Value = serde_json::from_str(&resp_body).unwrap();
    assert_eq!(resp["root"], "shared");
    assert_eq!(resp["path"], "spec.md");
    assert_eq!(resp["truncated"], false);
    assert_eq!(resp["is_binary"], false);
    assert_eq!(resp["content"], "line 1\nline 2\n");

    // Read repo file by abs_path
    let (status, resp_body) = app
        .request(
            "GET",
            &format!("/workstreams/{ws_id}/files/content?abs_path={repo_file_abs}"),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let resp: Value = serde_json::from_str(&resp_body).unwrap();
    assert_eq!(resp["root"], "repo");
    assert_eq!(resp["path"], "src_main.rs");
    assert_eq!(resp["abs_path"], repo_file_abs);
    assert_eq!(resp["content"], "fn main() {}\n");

    // Outside abs_path returns 400
    let (status, _) = app
        .request(
            "GET",
            &format!("/workstreams/{ws_id}/files/content?abs_path={outside_abs}"),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Binary file detection
    let (status, resp_body) = app
        .request(
            "GET",
            &format!("/workstreams/{ws_id}/files/content?path=image.bin"),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let resp: Value = serde_json::from_str(&resp_body).unwrap();
    assert_eq!(resp["is_binary"], true);
    assert!(resp["content"].is_null());

    // Truncation at 512 KiB
    let (status, resp_body) = app
        .request(
            "GET",
            &format!("/workstreams/{ws_id}/files/content?path=large.log"),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let resp: Value = serde_json::from_str(&resp_body).unwrap();
    assert_eq!(resp["truncated"], true);
    assert_eq!(resp["is_binary"], false);
    assert_eq!(resp["size"], 512 * 1024 + 64);
    assert_eq!(resp["content"].as_str().unwrap().len(), 512 * 1024);

    // Missing file returns 404
    let (status, _) = app
        .request(
            "GET",
            &format!("/workstreams/{ws_id}/files/content?path=missing.md"),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // open-in-ide rejects outside path with 400 and missing file with 404
    let (status, _) = app
        .request(
            "POST",
            &format!("/workstreams/{ws_id}/files/open-in-ide"),
            Some(json!({ "abs_path": outside_abs })),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let missing_abs = app.repo_dir.join("no_such_file.rs");
    let (status, _) = app
        .request(
            "POST",
            &format!("/workstreams/{ws_id}/files/open-in-ide"),
            Some(json!({ "abs_path": missing_abs.to_string_lossy() })),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
