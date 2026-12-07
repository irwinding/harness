# Feature invariants: `workstreams`

Domain path: `harness-api/src/workstreams/`

## Invariants

- **Validated name:** Every workstream name must pass `WorkstreamName::parse` (trimmed, non-empty); empty/whitespace names return `400 Bad Request`.
- **Workspace ownership:** Creating a workstream generates a UUIDv7 `id`, creates `workspaces/<id>/` on disk, and stores `workspace_path = "workspaces/<id>"`.
- **Atomic workstream + orchestrator creation:** `POST /workstreams` inserts both the `workstreams` row (`status = 'active'`) and its single default `orchestrator` row in `agents` (`role_name = 'orchestrator'`, `parent_agent_id = NULL`, `status = 'idle'`) inside one SQLite transaction. If the DB transaction fails, remove the newly created empty workspace directory.
- **Endpoints:**
  - `POST /workstreams` → `201 Created` (`{ workstream, orchestrator }`)
  - `GET /workstreams` → `200 OK` (ordered newest-first)
  - `GET /workstreams/{id}` → `200 OK` or `404 Not Found`
