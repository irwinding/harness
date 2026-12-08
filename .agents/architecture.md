# Architecture invariants

- **Workstreams and workspaces:** Each workstream owns one unique Shared File Space directory (`workspaces/<workstream_id>/`, stored in `workspace_path`), one `codex app-server` process, and an optional anchored local repository/folder (`repo_path`, non-unique so multiple workstreams can share the same repo). When `repo_path` is set, Codex threads start with `cwd = repo_path` and expose `workspace_path` as an additional writable root (for `workspace-write` agents) so plans and shared artifacts stay in the workstream's Shared File Space.
- **Database RBAC:** Agent permissions live in SQLite (`roles`, `permissions`, `role_permissions`). Do not hardcode role checks or duplicate sandbox flags on `agents` when they can be derived from permissions.
  - Default `orchestrator`: `workspace:read`, `workspace:write`, `worker:spawn` (at most one orchestrator per workstream).
  - Default `worker`: `workspace:read` (read-only subagent sharing the workstream's workspace).
