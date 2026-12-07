# Git & commit rules

## Commit messages

Use Conventional Commits: `<type>(<scope>): <imperative summary>`

- **Types:** `feat`, `fix`, `refactor`, `docs`, `test`, `chore`
- **Format:** lowercase description, max 72 characters, no trailing period.
- **Examples:**
  - `feat(db): add rbac, workstreams, and agents migrations`
  - `feat(api): add axum server lifecycle and /health route`
  - `docs: add readme and agents guide`

## Local git hooks

Hooks live in `.githooks/` and are enabled with:

```bash
make setup-hooks
```

- **`.githooks/commit-msg`:** enforces the Conventional Commit format above.
- **`.githooks/pre-commit`:** blocks `harness.db` / `workspaces/` from being committed and runs `cargo fmt --check` + `cargo check` when Rust files or `Cargo.toml` are staged.

Do not bypass hooks with `--no-verify`.
