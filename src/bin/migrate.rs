use harness_api::db;
use rusqlite_migration::{Migrations, M};
use std::fs;

fn main() {
    let mut paths: Vec<_> = fs::read_dir("migrations")
        .expect("Could not read migrations/ directory")
        .map(|entry| entry.expect("Invalid directory entry").path())
        .filter(|path| path.extensions().and_then(|s| s.to_str()) == Some("sql")) 
        .collect();
    paths.sort();

    let sql_files: Vec<String> = paths
        .iter()
        .map(|path| fs::read_to_string(path).expect("Could not read migration file"))
        .collect();
    
    let steps: Vec<M<'_>> = sql_files.iter().map(|sql| M::up(sql)).collect();

    let mut conn = db::open_db();
    Migrations::new(steps)
        .to_latest(&mut conn)
        .expect("Migration failed");

    println!("Applied {} migrations(s) (up to date).", paths.len());
}