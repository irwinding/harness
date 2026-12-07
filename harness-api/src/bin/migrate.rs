use harness_api::db;

fn main() {
    let mut conn = db::open_db();
    let count = db::run_migrations(&mut conn);
    println!("Applied {count} migration(s) (up to date).");
}
