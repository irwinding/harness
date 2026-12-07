use serde::{Deserialize, Serialize};

pub enum WorkstreamError {
    InvalidName,
    NotFound,
    Internal(String),
}

pub struct WorkstreamName(String);

impl WorkstreamName {
    pub fn parse(raw: String) -> Result<Self, WorkstreamError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(WorkstreamError::InvalidName);
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn into_inner(self) -> String {
        self.0
    }
}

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
