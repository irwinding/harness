use serde::{Deserialize, Serialize};

#[derive(Debug)]
pub enum AgentError {
    InvalidName,
    InvalidPrompt,
    InvalidModel,
    InvalidEffort,
    WorkstreamNotFound,
    AgentNotFound,
    Forbidden,
    Conflict,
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

pub struct PromptText(String);

impl PromptText {
    pub fn parse(raw: String) -> Result<Self, AgentError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(AgentError::InvalidPrompt);
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Deserialize)]
pub struct CreateWorkerRequest {
    pub name: String,
    pub prompt: Option<String>,
}

pub struct ModelId(String);

impl ModelId {
    pub fn parse(raw: String) -> Result<Self, AgentError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(AgentError::InvalidModel);
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn into_inner(self) -> String {
        self.0
    }
}

pub struct ReasoningEffort(String);

impl ReasoningEffort {
    pub fn parse(raw: String) -> Result<Self, AgentError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(AgentError::InvalidEffort);
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn into_inner(self) -> String {
        self.0
    }
}

#[derive(Deserialize)]
pub struct StartTurnRequest {
    pub prompt: String,
    pub model: Option<String>,
    pub effort: Option<String>,
}

#[derive(Serialize)]
pub struct StartTurnResponse {
    pub agent_id: String,
    pub thread_id: String,
    pub turn_id: String,
    pub status: AgentStatus,
}

#[derive(Debug, Clone, Serialize)]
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agent_name_trims_valid_input() {
        let name = AgentName::parse("  Inspect logs  ".to_string()).unwrap();
        assert_eq!(name.into_inner(), "Inspect logs");
    }

    #[test]
    fn agent_name_rejects_empty_and_whitespace() {
        assert!(matches!(
            AgentName::parse("".to_string()),
            Err(AgentError::InvalidName)
        ));
        assert!(matches!(
            AgentName::parse("   ".to_string()),
            Err(AgentError::InvalidName)
        ));
    }

    #[test]
    fn prompt_text_trims_valid_and_rejects_blank() {
        let prompt = PromptText::parse("  Summarize Cargo.toml \n".to_string()).unwrap();
        assert_eq!(prompt.as_str(), "Summarize Cargo.toml");

        assert!(matches!(
            PromptText::parse("".to_string()),
            Err(AgentError::InvalidPrompt)
        ));
        assert!(matches!(
            PromptText::parse("  \t\n ".to_string()),
            Err(AgentError::InvalidPrompt)
        ));
    }

    #[test]
    fn model_id_and_effort_trim_valid_and_reject_blank() {
        let model = ModelId::parse("  gpt-6.2-sol ".to_string()).unwrap();
        assert_eq!(model.into_inner(), "gpt-6.2-sol");
        assert!(matches!(
            ModelId::parse("   ".to_string()),
            Err(AgentError::InvalidModel)
        ));

        let effort = ReasoningEffort::parse(" high ".to_string()).unwrap();
        assert_eq!(effort.into_inner(), "high");
        assert!(matches!(
            ReasoningEffort::parse("".to_string()),
            Err(AgentError::InvalidEffort)
        ));
    }

    #[test]
    fn agent_status_round_trips() {
        for status in [
            AgentStatus::Idle,
            AgentStatus::Running,
            AgentStatus::Done,
            AgentStatus::Error,
        ] {
            assert_eq!(AgentStatus::parse_str(status.as_str()), Some(status));
        }
        assert_eq!(AgentStatus::parse_str("bogus"), None);
    }
}
