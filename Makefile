.PHONY: db db-status db-reset run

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