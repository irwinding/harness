.PHONY: db db-status db-reset run lint test setup-hooks

db:
	cargo run --bin migrate

db-status:
	@sqlite3 harness.db "PRAGMA user_version;"
	@sqlite3 harness.db ".tables"

db-reset:
	rm -f harness.db
	cargo run --bin migrate

run:
	cargo run --bin harness-api

lint:
	cargo fmt --check
	cargo clippy --all-targets -- -D warnings
	./scripts/lint-arch.sh

test:
	cargo test

setup-hooks:
	git config core.hooksPath .githooks