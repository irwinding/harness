# Domain-Driven Design & model rules

Every backend feature domain lives under `harness-api/src/<domain>/` with strict layer boundaries:

```text
src/<domain>/
├── mod.rs      # declares submodules + exports `pub fn router() -> Router<AppState>`
├── model.rs    # domain structs, DTOs, domain Error enum, validated Value Objects
├── repo.rs     # SQLite queries only
├── service.rs  # domain orchestration (IDs, filesystem, calling repo)
└── routes.rs   # axum HTTP handlers (parse Value Objects, lock DB, map errors to StatusCode)
```

## Rules (enforced by `scripts/lint-arch.sh` and `make lint`)

1. **Models own errors and validation (`model.rs`):**
   - Domain error enums (`*Error`) live in `model.rs`, not `service.rs` or `routes.rs`.
   - Validate untrusted input with Rust newtype Value Objects in `model.rs` (e.g. `WorkstreamName::parse(raw)`) so `service.rs` only accepts already-valid types.
   - Parse Value Objects in `routes.rs` *before* locking `state.db`.
2. **Reuse `crate::shared` helpers:**
   - Generate IDs with `crate::shared::new_id()` (UUIDv7) and timestamps with `crate::shared::now_utc()` (ISO-8601 UTC ms). Do not call `Uuid::now_v7()` or `Utc::now()` directly outside `src/shared.rs`.
3. **Layer boundaries:**
   - No `axum::` imports in `model.rs`, `repo.rs`, or `service.rs`.
   - No SQLite queries (`prepare`, `execute`, `query_row`, `query_map`, `transaction`) outside `repo.rs`.
   - Shared `AppState` lives in `src/state.rs`, never inside `src/main.rs`.
