use crate::agents::model::{Agent, AgentStatus, AutonomyLevel};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuntimeError {
    ApprovalNotFound,
    ThreadNotLoaded,
    NoActiveTurn,
    ProcessFailed(String),
    ProtocolError(String),
}

impl std::fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ApprovalNotFound => write!(f, "pending approval not found"),
            Self::ThreadNotLoaded => write!(f, "thread is not loaded in active runtime"),
            Self::NoActiveTurn => write!(f, "no active turn to steer"),
            Self::ProcessFailed(msg) => write!(f, "codex runtime process error: {msg}"),
            Self::ProtocolError(msg) => write!(f, "codex protocol error: {msg}"),
        }
    }
}

impl std::error::Error for RuntimeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum SandboxMode {
    ReadOnly,
    WorkspaceWrite,
}

impl SandboxMode {
    pub fn as_codex_str(&self) -> &'static str {
        match self {
            Self::ReadOnly => "read-only",
            Self::WorkspaceWrite => "workspace-write",
        }
    }
}

/// Derive the Codex sandbox mode strictly from SQLite RBAC permissions.
pub fn sandbox_from_permissions(permissions: &[String]) -> SandboxMode {
    if permissions.iter().any(|p| p == "workspace:write") {
        SandboxMode::WorkspaceWrite
    } else {
        SandboxMode::ReadOnly
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DynamicToolSpec {
    #[serde(rename = "type")]
    pub tool_type: String,
    pub name: String,
    pub description: String,
    pub input_schema: serde_json::Value,
}

impl DynamicToolSpec {
    pub fn function(
        name: impl Into<String>,
        description: impl Into<String>,
        input_schema: serde_json::Value,
    ) -> Self {
        Self {
            tool_type: "function".to_string(),
            name: name.into(),
            description: description.into(),
            input_schema,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DynamicToolCallRequest {
    pub workstream_id: String,
    pub call_id: String,
    pub thread_id: String,
    pub turn_id: String,
    pub tool: String,
    pub arguments: serde_json::Value,
    pub namespace: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DynamicToolCallResponse {
    pub success: bool,
    pub text: String,
}

impl DynamicToolCallResponse {
    pub fn ok(text: impl Into<String>) -> Self {
        Self {
            success: true,
            text: text.into(),
        }
    }

    pub fn err(text: impl Into<String>) -> Self {
        Self {
            success: false,
            text: text.into(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ThreadStartConfig {
    pub cwd: String,
    pub writable_roots: Vec<String>,
    pub sandbox: SandboxMode,
    pub approval_policy: String,
    pub developer_instructions: Option<String>,
    pub dynamic_tools: Vec<DynamicToolSpec>,
}

impl ThreadStartConfig {
    pub fn for_agent(
        cwd: String,
        writable_roots: Vec<String>,
        permissions: &[String],
        developer_instructions: Option<String>,
    ) -> Self {
        let sandbox = sandbox_from_permissions(permissions);
        let writable_roots = if sandbox == SandboxMode::WorkspaceWrite {
            writable_roots
        } else {
            Vec::new()
        };
        Self {
            cwd,
            writable_roots,
            sandbox,
            approval_policy: "on-request".to_string(),
            developer_instructions,
            dynamic_tools: Vec::new(),
        }
    }

    pub fn with_dynamic_tools(mut self, dynamic_tools: Vec<DynamicToolSpec>) -> Self {
        self.dynamic_tools = dynamic_tools;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalKind {
    Command,
    FileChange,
    Permissions,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ApprovalDecisionKind {
    Accept,
    Decline,
}

impl ApprovalDecisionKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Accept => "accept",
            Self::Decline => "decline",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThreadItemView {
    pub id: String,
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ThreadTurn {
    pub id: String,
    pub status: String,
    pub items: Vec<ThreadItemView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ThreadHistory {
    pub agent_id: String,
    pub thread_id: Option<String>,
    pub turns: Vec<ThreadTurn>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ModelOption {
    pub id: String,
    pub display_name: String,
    pub is_default: bool,
    pub supported_reasoning_efforts: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TurnOptions {
    pub model: Option<String>,
    pub effort: Option<String>,
    pub autonomy: Option<AutonomyLevel>,
    pub writable_roots: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub enum WorkstreamEvent {
    AgentStatus {
        workstream_id: String,
        agent_id: String,
        status: AgentStatus,
    },
    AgentSpawned {
        workstream_id: String,
        agent: Agent,
    },
    TurnStarted {
        workstream_id: String,
        agent_id: String,
        thread_id: String,
        turn_id: String,
    },
    MessageDelta {
        workstream_id: String,
        agent_id: String,
        thread_id: String,
        item_id: String,
        delta: String,
    },
    ItemStarted {
        workstream_id: String,
        agent_id: String,
        thread_id: String,
        item: ThreadItemView,
    },
    ItemCompleted {
        workstream_id: String,
        agent_id: String,
        thread_id: String,
        item: ThreadItemView,
    },
    TurnCompleted {
        workstream_id: String,
        agent_id: String,
        thread_id: String,
        turn_id: String,
    },
    TurnError {
        workstream_id: String,
        agent_id: String,
        thread_id: String,
        message: String,
    },
    ApprovalRequested {
        workstream_id: String,
        agent_id: String,
        thread_id: String,
        request_id: String,
        kind: ApprovalKind,
        title: String,
        detail: String,
    },
    ApprovalResolved {
        workstream_id: String,
        request_id: String,
        decision: ApprovalDecisionKind,
    },
}

impl WorkstreamEvent {
    pub fn event_name(&self) -> &'static str {
        match self {
            Self::AgentStatus { .. } => "agent.status",
            Self::AgentSpawned { .. } => "agent.spawned",
            Self::TurnStarted { .. } => "turn.started",
            Self::MessageDelta { .. } => "message.delta",
            Self::ItemStarted { .. } => "item.started",
            Self::ItemCompleted { .. } => "item.completed",
            Self::TurnCompleted { .. } => "turn.completed",
            Self::TurnError { .. } => "turn.error",
            Self::ApprovalRequested { .. } => "approval.requested",
            Self::ApprovalResolved { .. } => "approval.resolved",
        }
    }

    pub fn to_json_data(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| "{}".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derives_sandbox_mode_from_rbac_permissions() {
        let orch = vec![
            "worker:spawn".to_string(),
            "workspace:read".to_string(),
            "workspace:write".to_string(),
        ];
        assert_eq!(sandbox_from_permissions(&orch), SandboxMode::WorkspaceWrite);
        assert_eq!(
            sandbox_from_permissions(&orch).as_codex_str(),
            "workspace-write"
        );

        let worker = vec!["workspace:read".to_string()];
        assert_eq!(sandbox_from_permissions(&worker), SandboxMode::ReadOnly);
        assert_eq!(
            sandbox_from_permissions(&worker).as_codex_str(),
            "read-only"
        );

        assert_eq!(sandbox_from_permissions(&[]), SandboxMode::ReadOnly);
    }

    #[test]
    fn event_names_and_json_match_contract() {
        let ev = WorkstreamEvent::ApprovalRequested {
            workstream_id: "ws_1".to_string(),
            agent_id: "ag_1".to_string(),
            thread_id: "thr_1".to_string(),
            request_id: "42".to_string(),
            kind: ApprovalKind::FileChange,
            title: "Apply file changes".to_string(),
            detail: "Write src/main.rs".to_string(),
        };
        assert_eq!(ev.event_name(), "approval.requested");
        let parsed: serde_json::Value = serde_json::from_str(&ev.to_json_data()).unwrap();
        assert_eq!(parsed["kind"], "file_change");
        assert_eq!(parsed["request_id"], "42");
    }
}
