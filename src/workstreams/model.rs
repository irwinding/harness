use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
pub struct CreateWorkstreamRequest {
    pub name: String,
}

#[derive(Serialize)]
pub struct Workstream {
    pub id: String,
    pub name: String,
    pub workspace_path: String,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Serialize)]
pub struct OrchestratorSummary {
    pub id: String,
    pub workstream_id: String,
    pub name: String,
    pub role_name: String,
    pub status: String,
}

#[derive(Serialize)]
pub struct CreateWorkstreamResponse {
    pub workstream: Workstream,
    pub orchestrator: OrchestratorSummary,
}