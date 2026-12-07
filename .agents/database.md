# Database & migration invariants

- **Migrations:**
  - Store ordered plain SQL migrations in `harness-api/migrations/NNN_<name>.sql`.
  - Run migrations only via `make db` (`cargo run --bin migrate`), never automatically during API server startup.
  - Never edit a migration that has already been applied; add a new numbered file instead.
- **Data conventions:**
  - IDs are UUIDv7 stored as `TEXT`.
  - Timestamps (`created_at`, `updated_at`) are ISO-8601 UTC strings stored as `TEXT`.
  - Always enable `PRAGMA foreign_keys = ON` when opening a SQLite connection.
