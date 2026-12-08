# Feature invariants: `workstreams`

Domain path: `harness-api/src/workstreams/`

## Invariants

- **Validated name:** Every workstream name must pass `WorkstreamName::parse` (trimmed, non-empty); empty/whitespace names return `400 Bad Request`.
- **Shared File Space & required anchored repo:** Every workstream generates a UUIDv7 `id`, creates `workspaces/<id>/` on disk, and stores unique `workspace_path = "workspaces/<id>"` as its Shared File Space. `POST /workstreams` requires `repo_path` validated via `RepoPath::parse` (missing, blank, non-existent, or non-directory paths return `400 Bad Request`; canonicalized; non-unique so multiple workstreams can anchor to the same repository/folder; the DB column stays nullable for backwards compatibility with older rows).
- **Atomic workstream + orchestrator creation:** `POST /workstreams` inserts both the `workstreams` row (`status = 'active'`) and its single default `orchestrator` row in `agents` (`role_name = 'orchestrator'`, `parent_agent_id = NULL`, `status = 'idle'`) inside one SQLite transaction. If the DB transaction fails, remove the newly created `workspaces/<id>/` directory.
- **Codex thread paths:** Threads start/resume with `cwd = repo_path ?? workspace_path`. When `repo_path` is set and the agent has `workspace:write`, `workspace_path` is passed via `config.sandbox_workspace_write.writable_roots` and mentioned in `developerInstructions` as the Shared File Space.
- **Endpoints:**
  - `POST /workstreams` → `201 Created` (`{ workstream, orchestrator }`)
  - `GET /workstreams` → `200 OK` (ordered newest-first)
  - `GET /workstreams/{id}` → `200 OK` or `404 Not Found`
  - `POST /fs/pick-directory` → `200 OK` (`{ path: string | null }`) on macOS (`501 Not Implemented` on non-macOS)
