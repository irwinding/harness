use crate::runtime::CodexRuntime;
use rusqlite::Connection;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Mutex<Connection>>,
    pub workspaces_dir: PathBuf,
    pub tickets_dir: PathBuf,
    pub runtime: Arc<dyn CodexRuntime>,
}
