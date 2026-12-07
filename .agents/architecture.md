# Architecture invariants

- **Workstreams and workspaces:** Each workstream owns one isolated workspace directory (`workspaces/<workstream_id>/`) and one `codex app-server` process.
- **Database RBAC:** Agent permissions live in SQLite (`roles`, `permissions`, `role_permissions`). Do not hardcode role checks or duplicate sandbox flags on `agents` when they can be derived from permissions.
  - Default `orchestrator`: `workspace:read`, `workspace:write`, `worker:spawn` (at most one orchestrator per workstream).
  - Default `worker`: `workspace:read` (read-only subagent sharing the workstream's workspace).
