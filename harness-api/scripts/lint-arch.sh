#!/bin/sh
set -eu

failed=0

fail() {
  echo "lint-arch: $1" >&2
  failed=1
}

# 1. Domain errors must live in model.rs, not service, routes, or tools adapters
for f in src/*/service.rs src/*/service/*.rs src/*/routes.rs src/*/tools.rs; do
  [ -f "$f" ] || continue
  if grep -En 'enum[[:space:]]+[A-Za-z0-9_]*Error' "$f" >/dev/null 2>&1; then
    fail "$f defines an Error enum (move domain errors to model.rs):"
    grep -En 'enum[[:space:]]+[A-Za-z0-9_]*Error' "$f" >&2
  fi
done

# 2. Input trimming/emptiness validation belongs in model.rs Value Objects, not service
for f in src/*/service.rs src/*/service/*.rs; do
  [ -f "$f" ] || continue
  if grep -En '\.(trim|is_empty)\(\)' "$f" >/dev/null 2>&1; then
    fail "$f contains .trim()/.is_empty() validation (use a Value Object in model.rs):"
    grep -En '\.(trim|is_empty)\(\)' "$f" >&2
  fi
done

# 3. Use crate::shared::{new_id, now_utc} instead of calling Uuid::now_v7 or Utc::now directly
for f in src/*.rs src/*/*.rs src/*/*/*.rs; do
  [ -f "$f" ] || continue
  [ "$f" = "src/shared.rs" ] && continue
  if grep -En 'Uuid::now_v7|Utc::now' "$f" >/dev/null 2>&1; then
    fail "$f calls Uuid::now_v7 or Utc::now directly (use crate::shared helpers):"
    grep -En 'Uuid::now_v7|Utc::now' "$f" >&2
  fi
done

# 4. Keep HTTP (axum) out of model.rs, repo.rs, service, and tools adapters
for f in src/*/model.rs src/*/repo.rs src/*/service.rs src/*/service/*.rs src/*/tools.rs; do
  [ -f "$f" ] || continue
  if grep -En '(^|[^A-Za-z0-9_])axum::' "$f" >/dev/null 2>&1; then
    fail "$f imports axum (keep HTTP types in routes.rs or mod.rs):"
    grep -En '(^|[^A-Za-z0-9_])axum::' "$f" >&2
  fi
done

# 5. Keep SQL calls inside repo.rs only
for f in src/*/model.rs src/*/service.rs src/*/service/*.rs src/*/routes.rs src/*/tools.rs; do
  [ -f "$f" ] || continue
  if grep -En '\.(prepare|execute|query_row|query_map|transaction)\(' "$f" >/dev/null 2>&1; then
    fail "$f contains SQLite queries (move SQL into repo.rs):"
    grep -En '\.(prepare|execute|query_row|query_map|transaction)\(' "$f" >&2
  fi
done

if [ "$failed" -ne 0 ]; then
  exit 1
fi

echo "lint-arch: OK"
