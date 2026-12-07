.PHONY: db db-status db-reset api ui lint test setup-hooks

db:
	cd harness-api && cargo run --bin migrate

db-status:
	@sqlite3 harness-api/harness.db "PRAGMA user_version;"
	@sqlite3 harness-api/harness.db ".tables"

db-reset:
	rm -f harness-api/harness.db
	cd harness-api && cargo run --bin migrate

api:
	cd harness-api && cargo run --bin harness-api

ui:
	cd harness-ui && npm run dev

lint:
	cd harness-api && cargo fmt --check
	cd harness-api && cargo clippy --all-targets -- -D warnings
	cd harness-api && ./scripts/lint-arch.sh
	cd harness-ui && npm run typecheck

test:
	cd harness-api && cargo test

setup-hooks:
	git config core.hooksPath .githooks
