# Feature invariants: `agents`

Domain path: `harness-api/src/agents/`

## Invariants

- **Validated name:** Every worker name must pass `AgentName::parse` (trimmed, non-empty); empty/whitespace names return `400 Bad Request`.
- **DB RBAC check on spawn:** `POST /workstreams/{workstream_id}/workers` looks up the workstream's `orchestrator` (`404` if missing), verifies `worker:spawn` in `role_permissions` (`403` if missing), and inserts a `worker` agent (`role_name = 'worker'`, `parent_agent_id = Some(orch_id)`, `status = 'idle'`).
- **Shared read-only workspace:** Spawning a worker never creates a new workspace directory; it shares the workstream's workspace read-only via RBAC (`workspace:read`).
- **Endpoints:**
  - `POST /workstreams/{workstream_id}/workers` → `201 Created` (`Agent`)
  - `GET /workstreams/{workstream_id}/agents` → `200 OK` (orchestrator + workers ordered by `created_at ASC`)
  - `GET /agents/{id}` → `200 OK` (`{ agent, permissions }`) or `404 Not Found`
