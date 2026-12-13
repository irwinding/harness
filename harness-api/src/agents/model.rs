use crate::runtime::{ModelOption, ThreadTurn, TurnOptions};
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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutonomyLevel {
    ReadOnly,
    #[default]
    Default,
    WorkspaceAuto,
    FullAuto,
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

#[derive(Debug, Clone, Serialize)]
pub struct SpawnWorkerResult {
    pub id: String,
    pub name: String,
    pub role_name: String,
    pub status: AgentStatus,
    pub thread_id: Option<String>,
    pub turn_id: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SpawnedWorker {
    pub agent: Agent,
    pub turn_id: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
}

impl SpawnedWorker {
    pub fn into_tool_result(self) -> SpawnWorkerResult {
        SpawnWorkerResult {
            id: self.agent.id,
            name: self.agent.name,
            role_name: self.agent.role_name,
            status: self.agent.status,
            thread_id: self.agent.thread_id,
            turn_id: self.turn_id,
            model: self.model,
            effort: self.effort,
        }
    }
}

/// Validate and resolve a requested worker `model` and reasoning `effort` against the live
/// models returned by `runtime.list_models()`. Unknown or unsupported values safely fall back
/// to `None` (Codex default).
pub fn resolve_worker_turn_options(
    requested_model: Option<&str>,
    requested_effort: Option<&str>,
    available_models: &[ModelOption],
) -> TurnOptions {
    let normalized_model = requested_model.map(str::trim).filter(|s| !s.is_empty());
    let normalized_effort = requested_effort.map(str::trim).filter(|s| !s.is_empty());

    let chosen_model =
        normalized_model.and_then(|req| available_models.iter().find(|m| m.id == req));
    let resolved_model = chosen_model.map(|m| m.id.clone());

    let target_model = chosen_model
        .or_else(|| available_models.iter().find(|m| m.is_default))
        .or_else(|| available_models.first());

    let resolved_effort = normalized_effort.and_then(|req| {
        target_model.and_then(|m| {
            m.supported_reasoning_efforts
                .iter()
                .find(|e| e.eq_ignore_ascii_case(req))
                .cloned()
        })
    });

    TurnOptions {
        model: resolved_model,
        effort: resolved_effort,
        ..Default::default()
    }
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
    pub autonomy: Option<AutonomyLevel>,
}

#[derive(Serialize)]
pub struct StartTurnResponse {
    pub agent_id: String,
    pub thread_id: String,
    pub turn_id: String,
    pub status: AgentStatus,
}

#[derive(Serialize)]
pub struct InterruptTurnResponse {
    pub agent_id: String,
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

/// Merge persisted SQLite turns with live runtime turns.
///
/// Persisted turns establish the historical timeline across server restarts, while
/// live turns overlay matching turn IDs (preserving in-flight streaming updates)
/// and append any newer turns not yet written to SQLite.
pub fn merge_thread_turns(
    mut persisted: Vec<ThreadTurn>,
    live: Vec<ThreadTurn>,
) -> Vec<ThreadTurn> {
    for live_turn in live {
        if let Some(existing) = persisted.iter_mut().find(|t| t.id == live_turn.id) {
            existing.status = live_turn.status;
            if !live_turn.items.is_empty() {
                existing.items = live_turn.items;
            }
        } else {
            persisted.push(live_turn);
        }
    }
    persisted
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
    fn autonomy_level_serde_round_trips_and_rejects_unknown() {
        let cases = [
            (AutonomyLevel::ReadOnly, r#""read_only""#),
            (AutonomyLevel::Default, r#""default""#),
            (AutonomyLevel::WorkspaceAuto, r#""workspace_auto""#),
            (AutonomyLevel::FullAuto, r#""full_auto""#),
        ];

        for (level, expected_json) in cases {
            assert_eq!(serde_json::to_string(&level).unwrap(), expected_json);
            let parsed: AutonomyLevel = serde_json::from_str(expected_json).unwrap();
            assert_eq!(parsed, level);
        }

        assert_eq!(AutonomyLevel::default(), AutonomyLevel::Default);
        assert!(serde_json::from_str::<AutonomyLevel>(r#""invalid""#).is_err());

        let req_default: StartTurnRequest = serde_json::from_str(r#"{"prompt":"hi"}"#).unwrap();
        assert_eq!(req_default.autonomy, None);

        let req_full: StartTurnRequest =
            serde_json::from_str(r#"{"prompt":"hi","autonomy":"full_auto"}"#).unwrap();
        assert_eq!(req_full.autonomy, Some(AutonomyLevel::FullAuto));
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

    fn sample_models() -> Vec<ModelOption> {
        vec![
            ModelOption {
                id: "gpt-6.2-sol".to_string(),
                display_name: "GPT-6.2-Sol".to_string(),
                is_default: true,
                supported_reasoning_efforts: vec![
                    "low".to_string(),
                    "medium".to_string(),
                    "high".to_string(),
                    "xhigh".to_string(),
                ],
            },
            ModelOption {
                id: "gpt-5.3-codex".to_string(),
                display_name: "GPT-5.3-Codex".to_string(),
                is_default: false,
                supported_reasoning_efforts: vec![
                    "low".to_string(),
                    "medium".to_string(),
                    "high".to_string(),
                ],
            },
        ]
    }

    #[test]
    fn resolves_valid_model_and_effort_and_falls_back_on_unknown() {
        let models = sample_models();

        // Exact match on non-default model + case-insensitive effort
        let exact = resolve_worker_turn_options(Some(" gpt-5.3-codex "), Some(" HIGH "), &models);
        assert_eq!(exact.model.as_deref(), Some("gpt-5.3-codex"));
        assert_eq!(exact.effort.as_deref(), Some("high"));

        // Unsupported effort for chosen model falls back to None while keeping valid model
        let bad_effort = resolve_worker_turn_options(Some("gpt-5.3-codex"), Some("xhigh"), &models);
        assert_eq!(bad_effort.model.as_deref(), Some("gpt-5.3-codex"));
        assert_eq!(bad_effort.effort, None);

        // Unknown model falls back to None, effort validated against default model
        let bad_model = resolve_worker_turn_options(Some("unknown-model"), Some("xhigh"), &models);
        assert_eq!(bad_model.model, None);
        assert_eq!(bad_model.effort.as_deref(), Some("xhigh"));

        // Blank inputs resolve to None
        let blank = resolve_worker_turn_options(Some("  "), Some(""), &models);
        assert_eq!(blank, TurnOptions::default());

        // Empty model list safely resolves everything to None
        let empty = resolve_worker_turn_options(Some("gpt-6.2-sol"), Some("high"), &[]);
        assert_eq!(empty, TurnOptions::default());
    }

    #[test]
    fn merges_persisted_and_live_thread_turns() {
        use crate::runtime::ThreadItemView;

        let persisted = vec![
            ThreadTurn {
                id: "turn_1".to_string(),
                status: "completed".to_string(),
                items: vec![ThreadItemView {
                    id: "user-turn_1".to_string(),
                    kind: "user_message".to_string(),
                    text: Some("First question".to_string()),
                    command: None,
                    status: None,
                    output: None,
                }],
            },
            ThreadTurn {
                id: "turn_2".to_string(),
                status: "running".to_string(),
                items: vec![ThreadItemView {
                    id: "user-turn_2".to_string(),
                    kind: "user_message".to_string(),
                    text: Some("Second question".to_string()),
                    command: None,
                    status: None,
                    output: None,
                }],
            },
        ];

        // Live runtime has an updated in-flight turn_2 and a brand-new turn_3
        let live = vec![
            ThreadTurn {
                id: "turn_2".to_string(),
                status: "inProgress".to_string(),
                items: vec![
                    ThreadItemView {
                        id: "user-turn_2".to_string(),
                        kind: "user_message".to_string(),
                        text: Some("Second question".to_string()),
                        command: None,
                        status: None,
                        output: None,
                    },
                    ThreadItemView {
                        id: "msg_2".to_string(),
                        kind: "agent_message".to_string(),
                        text: Some("Streaming reply...".to_string()),
                        command: None,
                        status: None,
                        output: None,
                    },
                ],
            },
            ThreadTurn {
                id: "turn_3".to_string(),
                status: "completed".to_string(),
                items: vec![ThreadItemView {
                    id: "user-turn_3".to_string(),
                    kind: "user_message".to_string(),
                    text: Some("Third question".to_string()),
                    command: None,
                    status: None,
                    output: None,
                }],
            },
        ];

        let merged = merge_thread_turns(persisted, live);
        assert_eq!(merged.len(), 3);
        assert_eq!(merged[0].id, "turn_1");
        assert_eq!(merged[0].status, "completed");
        assert_eq!(merged[1].id, "turn_2");
        assert_eq!(merged[1].status, "inProgress");
        assert_eq!(merged[1].items.len(), 2);
        assert_eq!(
            merged[1].items[1].text.as_deref(),
            Some("Streaming reply...")
        );
        assert_eq!(merged[2].id, "turn_3");
    }
}
