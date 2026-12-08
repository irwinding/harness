use crate::agents::model::Agent;
use crate::runtime::ApprovalDecisionKind;
use serde::{Deserialize, Serialize};

#[derive(Debug)]
pub enum WorkstreamError {
    InvalidName,
    InvalidRepoPath(String),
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoPath(String);

impl RepoPath {
    pub fn parse(raw: Option<String>) -> Result<Self, WorkstreamError> {
        let raw = raw
            .ok_or_else(|| WorkstreamError::InvalidRepoPath("repo_path is required".to_string()))?;
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(WorkstreamError::InvalidRepoPath(
                "repo_path cannot be empty".to_string(),
            ));
        }

        let canonical = std::fs::canonicalize(trimmed).map_err(|_| {
            WorkstreamError::InvalidRepoPath(format!("repo_path does not exist: {trimmed}"))
        })?;

        if !canonical.is_dir() {
            return Err(WorkstreamError::InvalidRepoPath(format!(
                "repo_path must be a directory: {trimmed}"
            )));
        }

        Ok(Self(canonical.to_string_lossy().into_owned()))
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
    pub repo_path: Option<String>,
}

#[derive(Serialize)]
pub struct PickDirectoryResponse {
    pub path: Option<String>,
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
    pub repo_path: Option<String>,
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

    #[test]
    fn repo_path_rejects_none_and_blank() {
        assert!(matches!(
            RepoPath::parse(None),
            Err(WorkstreamError::InvalidRepoPath(_))
        ));
        assert!(matches!(
            RepoPath::parse(Some("".to_string())),
            Err(WorkstreamError::InvalidRepoPath(_))
        ));
        assert!(matches!(
            RepoPath::parse(Some("   \t\n ".to_string())),
            Err(WorkstreamError::InvalidRepoPath(_))
        ));
    }

    #[test]
    fn repo_path_canonicalizes_existing_directory() {
        let temp_dir = std::env::temp_dir().join(format!(
            "harness-repo-path-test-{}",
            crate::shared::new_id()
        ));
        std::fs::create_dir_all(&temp_dir).unwrap();

        let raw = format!("  {}  ", temp_dir.display());
        let parsed = RepoPath::parse(Some(raw)).unwrap();
        let expected = std::fs::canonicalize(&temp_dir)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        assert_eq!(parsed.into_inner(), expected);

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn repo_path_rejects_missing_or_file_paths() {
        let temp_dir =
            std::env::temp_dir().join(format!("harness-repo-path-err-{}", crate::shared::new_id()));
        std::fs::create_dir_all(&temp_dir).unwrap();
        let file_path = temp_dir.join("notes.txt");
        std::fs::write(&file_path, "hello").unwrap();
        let missing_path = temp_dir.join("does-not-exist");

        assert!(matches!(
            RepoPath::parse(Some(missing_path.to_string_lossy().into_owned())),
            Err(WorkstreamError::InvalidRepoPath(_))
        ));
        assert!(matches!(
            RepoPath::parse(Some(file_path.to_string_lossy().into_owned())),
            Err(WorkstreamError::InvalidRepoPath(_))
        ));

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
