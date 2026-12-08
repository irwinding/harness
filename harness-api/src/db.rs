use rusqlite::Connection;
use rusqlite_migration::{M, Migrations};
use std::fs;
use std::path::Path;

pub fn open_db() -> Connection {
    let conn = Connection::open("harness.db").expect("Could not open SQLite DB");
    conn.pragma_update(None, "foreign_keys", "ON")
        .expect("Could not enable foreign keys");
    conn
}

pub fn open_in_memory() -> Connection {
    let conn = Connection::open_in_memory().expect("Could not open in-memory SQLite DB");
    conn.pragma_update(None, "foreign_keys", "ON")
        .expect("Could not enable foreign keys");
    conn
}

pub fn run_migrations(conn: &mut Connection) -> usize {
    run_migrations_from(conn, Path::new("migrations"))
}

pub fn run_migrations_from(conn: &mut Connection, dir: &Path) -> usize {
    let mut paths: Vec<_> = fs::read_dir(dir)
        .expect("Could not read migrations directory")
        .map(|entry| entry.expect("Invalid directory entry").path())
        .filter(|path| path.extension().and_then(|s| s.to_str()) == Some("sql"))
        .collect();
    paths.sort();

    let sql_files: Vec<String> = paths
        .iter()
        .map(|path| fs::read_to_string(path).expect("Could not read migration file"))
        .collect();

    let steps: Vec<M<'_>> = sql_files
        .iter()
        .map(|sql| M::up(sql).foreign_key_check())
        .collect();

    Migrations::new(steps)
        .to_latest(conn)
        .expect("Migration failed");

    paths.len()
}
