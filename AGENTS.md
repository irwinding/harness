# AGENTS.md

Guidelines for coding agents working in `harness-api`.

## Collaboration style

- This is a Rust learning project. Explain new Rust concepts, ownership/borrowing decisions, and crate choices clearly when introducing them.
- Agree on the design and file changes before implementing. Avoid unrequested refactors or large rewrites.

## Validation

Before committing:
- Run `cargo check` (and `cargo test` once tests exist).
- Verify migrations cleanly with `make db-reset` and `make db-status`.
- Ensure local artifacts (`harness.db`, `workspaces/`, `/target`) remain untracked.

## Read the matching guide

Read only the `.agents/` guide(s) that match the current task.

| Task | Read |
|---|---|
| Workstreams, workspaces, RBAC, or Codex process lifecycle | `.agents/architecture.md` |
| SQLite schema, migrations, IDs, or timestamps | `.agents/database.md` |
| Commit messages or git hooks | `.agents/git.md` |
