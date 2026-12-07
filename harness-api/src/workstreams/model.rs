use crate::agents::model::Agent;
use crate::runtime::ApprovalDecisionKind;
use serde::{Deserialize, Serialize};

#[derive(Debug)]
pub enum WorkstreamError {
    InvalidName,
    EmptyUpdate,
    InvalidApprovalDecision,
    NotFound,
    ApprovalNotFound,
    Internal(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WorkstreamStatus {
    Active,
    Archived,
}

impl WorkstreamStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Archived => "archived",
        }
    }

    pub fn parse_str(value: &str) -> Option<Self> {
        match value {
            "active" => Some(Self::Active),
            "archived" => Some(Self::Archived),
            _ => None,
        }
    }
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApprovalDecision(ApprovalDecisionKind);

impl ApprovalDecision {
    pub fn parse(raw: &str) -> Result<Self, WorkstreamError> {
        match raw.trim() {
            "accept" => Ok(Self(ApprovalDecisionKind::Accept)),
            "decline" => Ok(Self(ApprovalDecisionKind::Decline)),
            _ => Err(WorkstreamError::InvalidApprovalDecision),
        }
    }

    pub fn kind(self) -> ApprovalDecisionKind {
        self.0
    }

    pub fn as_str(self) -> &'static str {
        self.0.as_str()
    }
}

#[derive(Deserialize)]
pub struct CreateWorkstreamRequest {
    pub name: String,
}

#[derive(Deserialize)]
pub struct UpdateWorkstreamRequest {
    pub name: Option<String>,
    pub status: Option<WorkstreamStatus>,
}

#[derive(Deserialize)]
pub struct ListWorkstreamsQuery {
    #[serde(default)]
    pub include_archived: bool,
}

pub struct WorkstreamUpdate {
    pub name: Option<WorkstreamName>,
    pub status: Option<WorkstreamStatus>,
}

impl WorkstreamUpdate {
    pub fn parse(req: UpdateWorkstreamRequest) -> Result<Self, WorkstreamError> {
        if req.name.is_none() && req.status.is_none() {
            return Err(WorkstreamError::EmptyUpdate);
        }
        let name = req.name.map(WorkstreamName::parse).transpose()?;
        Ok(Self {
            name,
            status: req.status,
        })
    }
}

#[derive(Deserialize)]
pub struct ResolveApprovalRequest {
    pub decision: String,
}

#[derive(Serialize)]
pub struct ResolveApprovalResponse {
    pub request_id: String,
    pub decision: String,
}

#[derive(Serialize)]
pub struct Workstream {
    pub id: String,
    pub name: String,
    pub workspace_path: String,
    pub status: WorkstreamStatus,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Serialize)]
pub struct CreateWorkstreamResponse {
    pub workstream: Workstream,
    pub orchestrator: Agent,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workstream_name_trims_valid_input() {
        let name = WorkstreamName::parse("  Fix auth bug \n".to_string()).unwrap();
        assert_eq!(name.into_inner(), "Fix auth bug");
    }

    #[test]
    fn workstream_name_rejects_empty_and_whitespace() {
        assert!(matches!(
            WorkstreamName::parse("".to_string()),
            Err(WorkstreamError::InvalidName)
        ));
        assert!(matches!(
            WorkstreamName::parse("   \t\n ".to_string()),
            Err(WorkstreamError::InvalidName)
        ));
    }

    #[test]
    fn workstream_status_round_trips() {
        assert_eq!(
            WorkstreamStatus::parse_str(WorkstreamStatus::Active.as_str()),
            Some(WorkstreamStatus::Active)
        );
        assert_eq!(
            WorkstreamStatus::parse_str(WorkstreamStatus::Archived.as_str()),
            Some(WorkstreamStatus::Archived)
        );
        assert_eq!(WorkstreamStatus::parse_str("unknown"), None);
    }

    #[test]
    fn approval_decision_validates_allowed_values() {
        assert_eq!(
            ApprovalDecision::parse("accept").unwrap().kind(),
            ApprovalDecisionKind::Accept
        );
        assert_eq!(
            ApprovalDecision::parse(" decline ").unwrap().kind(),
            ApprovalDecisionKind::Decline
        );
        assert!(matches!(
            ApprovalDecision::parse("cancel"),
            Err(WorkstreamError::InvalidApprovalDecision)
        ));
        assert!(matches!(
            ApprovalDecision::parse(""),
            Err(WorkstreamError::InvalidApprovalDecision)
        ));
    }

    #[test]
    fn workstream_update_validates_fields() {
        assert!(matches!(
            WorkstreamUpdate::parse(UpdateWorkstreamRequest {
                name: None,
                status: None,
            }),
            Err(WorkstreamError::EmptyUpdate)
        ));
        assert!(matches!(
            WorkstreamUpdate::parse(UpdateWorkstreamRequest {
                name: Some("   ".to_string()),
                status: None,
            }),
            Err(WorkstreamError::InvalidName)
        ));

        let parsed = WorkstreamUpdate::parse(UpdateWorkstreamRequest {
            name: Some("  Updated Name ".to_string()),
            status: Some(WorkstreamStatus::Archived),
        })
        .unwrap();
        assert_eq!(parsed.name.unwrap().into_inner(), "Updated Name");
        assert_eq!(parsed.status, Some(WorkstreamStatus::Archived));
    }
}
