# AGENTS.md

Guidelines for coding agents working in this monorepo (`harness-api/` + `harness-ui/`).

## Collaboration style

- This is a Rust learning project. Explain new Rust concepts, ownership/borrowing decisions, and crate choices clearly when introducing them.
- Agree on the design and file changes before implementing. Avoid unrequested refactors or large rewrites.

## Validation

Before committing:
- Run `make lint` (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `harness-api/scripts/lint-arch.sh`, and `harness-ui` TypeScript typecheck).
- Run `make test` (`cargo test`).
- Verify migrations cleanly with `make db-reset` and `make db-status`.
- Ensure local artifacts (`harness-api/harness.db`, `harness-api/workspaces/`, `harness-api/target/`, `harness-ui/node_modules/`, `harness-ui/dist/`) remain untracked.

## Read the matching guide

Read only the `.agents/` guide(s) that match the current task.

| Task | Read |
|---|---|
| High-level architecture, workspaces, RBAC, or Codex process lifecycle | `.agents/architecture.md` |
| DDD folder structure, Value Objects, model validation, or lint rules | `.agents/domain-rules.md` |
| SQLite schema, migrations, IDs, or timestamps | `.agents/database.md` |
| Commit messages or git hooks | `.agents/git.md` |
| Working on the `workstreams` feature | `.agents/features/workstreams.md` |
| Working on the `agents` feature | `.agents/features/agents.md` |
