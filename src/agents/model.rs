use serde::{Deserialize, Serialize};

pub enum AgentError {
    InvalidName,
    WorkstreamNotFound,
    AgentNotFound,
    Forbidden,
    Internal(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AgentStatus {
    Idle,
    Running,
    Done,
    Error,
}

impl AgentStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Running => "running",
            Self::Done => "done",
            Self::Error => "error",
        }
    }

    pub fn parse_str(value: &str) -> Option<Self> {
        match value {
            "idle" => Some(Self::Idle),
            "running" => Some(Self::Running),
            "done" => Some(Self::Done),
            "error" => Some(Self::Error),
            _ => None,
        }
    }
}

pub struct AgentName(String);

impl AgentName {
    pub fn parse(raw: String) -> Result<Self, AgentError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(AgentError::InvalidName);
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn into_inner(self) -> String {
        self.0
    }
}

#[derive(Deserialize)]
pub struct CreateWorkerRequest {
    pub name: String,
}

#[derive(Serialize)]
pub struct Agent {
    pub id: String,
    pub workstream_id: String,
    pub parent_agent_id: Option<String>,
    pub name: String,
    pub role_name: String,
    pub thread_id: Option<String>,
    pub status: AgentStatus,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Serialize)]
pub struct AgentDetail {
    pub agent: Agent,
    pub permissions: Vec<String>,
}
