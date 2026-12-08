# Feature invariants: `agents`

Domain path: `harness-api/src/agents/`

```text
harness-api/src/agents/
├── mod.rs                   # Module exports + router
├── model.rs                 # Domain entities, Value Objects, AgentError, model-routing policy
├── repo.rs                  # Persistence adapter (SQLite only)
├── routes.rs                # Inbound HTTP adapter (Axum)
├── tools.rs                 # Inbound Codex dynamic tool adapter (`SpawnWorkerToolHandler`, `spawn_worker_tool_spec`)
└── service/
    ├── mod.rs               # Agent lookups (`list_by_workstream`, `get_agent_detail`, `list_models`) + re-exports
    ├── conversation.rs      # `start_turn`, `get_agent_thread`
    └── workers.rs           # `spawn_worker`, `spawn_worker_with_runtime`
```

## Invariants

- **Validated inputs:** Every worker name must pass `AgentName::parse` and every prompt must pass `PromptText::parse` (trimmed, non-empty).
- **In-process worker spawning (`dynamicTools`):** Workers are spawned in-process when an orchestrator calls the `spawn_worker(name, prompt, model?, effort?)` dynamic tool (`item/tool/call` JSON-RPC server request). There is no public `POST /workstreams/{id}/workers` HTTP endpoint or separate `harness-mcp` binary.
- **DB RBAC check on spawn:** `spawn_worker` verifies the calling thread/orchestrator has `worker:spawn` in `role_permissions`, inserts a `worker` agent (`role_name = 'worker'`, `parent_agent_id = Some(orch_id)`), starts a read-only Codex thread with no `dynamicTools`, and starts the worker's turn.
- **Model & effort routing:** The `spawn_worker` dynamic tool spec (`spawn_worker_tool_spec(&models)`) carries the complexity-based routing rubric in its description and constrains `inputSchema.properties.model` with a live `enum` + per-model supported reasoning efforts from `runtime.list_models()`. Requested `model` and `effort` values are validated against `runtime.list_models()` via `resolve_worker_turn_options`; unknown or unsupported values fall back to `None` (Codex default).
- **Shared read-only workspace:** Spawning a worker never creates a new workspace directory; it shares the workstream's workspace read-only via RBAC (`workspace:read`).
- **Endpoints:**
  - `GET /workstreams/{workstream_id}/agents` → `200 OK` (orchestrator + workers ordered by `created_at ASC`)
  - `GET /agents/{id}` → `200 OK` (`{ agent, permissions }`) or `404 Not Found`
  - `GET /models` → `200 OK` (`ModelOption[]`)
  - `POST /agents/{id}/turns` → `202 Accepted` (`StartTurnResponse`)
  - `GET /agents/{id}/thread` → `200 OK` (`ThreadHistory`)
