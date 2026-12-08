# Architecture invariants

- **Workstreams and workspaces:** Each workstream runs one `codex app-server` process and either anchors directly to an existing local directory/repository (multiple workstreams may share the same directory) or defaults to an isolated scratchpad directory (`workspaces/<workstream_id>/`).
- **Database RBAC:** Agent permissions live in SQLite (`roles`, `permissions`, `role_permissions`). Do not hardcode role checks or duplicate sandbox flags on `agents` when they can be derived from permissions.
  - Default `orchestrator`: `workspace:read`, `workspace:write`, `worker:spawn` (at most one orchestrator per workstream).
  - Default `worker`: `workspace:read` (read-only subagent sharing the workstream's workspace).
