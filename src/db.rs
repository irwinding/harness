use rusqlite::Connection;

pub fn open_db() -> Connection {
    let conn = Connection::open("harness.db").expect("Could not open SQLite DB");

    conn.pragma_update(None, "foreign_keys", "ON")
        .expect("Could not enable foreign keys");

    conn
}
