# Feature invariants: `workstreams`

Domain path: `harness-api/src/workstreams/`

## Invariants

- **Validated name:** Every workstream name must pass `WorkstreamName::parse` (trimmed, non-empty); empty/whitespace names return `400 Bad Request`.
- **Workspace path:** `POST /workstreams` accepts an optional `workspace_path` validated via `WorkspacePath::parse_optional`. When omitted or blank, creating a workstream generates a UUIDv7 `id`, creates `workspaces/<id>/` on disk, and stores `workspace_path = "workspaces/<id>"`. When provided, the path must exist on disk and be a directory (`400 Bad Request` otherwise), is canonicalized, and may be shared across multiple workstreams.
- **Atomic workstream + orchestrator creation:** `POST /workstreams` inserts both the `workstreams` row (`status = 'active'`) and its single default `orchestrator` row in `agents` (`role_name = 'orchestrator'`, `parent_agent_id = NULL`, `status = 'idle'`) inside one SQLite transaction. If the DB transaction fails, remove the newly created scratchpad directory only — never remove a user-supplied directory.
- **Endpoints:**
  - `POST /workstreams` → `201 Created` (`{ workstream, orchestrator }`)
  - `GET /workstreams` → `200 OK` (ordered newest-first)
  - `GET /workstreams/{id}` → `200 OK` or `404 Not Found`
  - `POST /fs/pick-directory` → `200 OK` (`{ path: string | null }`) on macOS (`501 Not Implemented` on non-macOS)
