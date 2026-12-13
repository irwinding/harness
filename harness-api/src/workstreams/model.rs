use crate::agents::model::Agent;
use crate::runtime::ApprovalDecisionKind;
use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Component, Path, PathBuf};

pub const MAX_PREVIEW_BYTES: usize = 512 * 1024;
pub const IGNORED_DIR_NAMES: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    "dist",
    ".tanstack",
    ".pytest_cache",
    ".ruff_cache",
    ".mypy_cache",
    "__pycache__",
    ".venv",
];

#[derive(Debug)]
pub enum WorkstreamError {
    InvalidName,
    InvalidRepoPath(String),
    InvalidFilePath(String),
    EmptyUpdate,
    InvalidApprovalDecision,
    NotFound,
    FileNotFound(String),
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FileRoot {
    Shared,
    Repo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FileEntryKind {
    Dir,
    File,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileEntry {
    pub name: String,
    pub path: String,
    pub kind: FileEntryKind,
    pub size: Option<u64>,
}

#[derive(Deserialize)]
pub struct ListFilesQuery {
    pub path: Option<String>,
}

#[derive(Serialize)]
pub struct ListFilesResponse {
    pub root: FileRoot,
    pub base_path: String,
    pub path: String,
    pub entries: Vec<FileEntry>,
}

#[derive(Deserialize)]
pub struct FileContentQuery {
    pub path: Option<String>,
    pub abs_path: Option<String>,
}

#[derive(Serialize)]
pub struct FileContentResponse {
    pub root: FileRoot,
    pub path: String,
    pub abs_path: String,
    pub size: u64,
    pub truncated: bool,
    pub is_binary: bool,
    pub content: Option<String>,
}

#[derive(Deserialize)]
pub struct OpenInIdeRequest {
    pub abs_path: String,
    pub line: Option<u32>,
}

#[derive(Serialize)]
pub struct OpenInIdeResponse {
    pub opened: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelativeWorkspacePath(String);

impl RelativeWorkspacePath {
    pub fn parse_optional(raw: Option<String>) -> Result<Self, WorkstreamError> {
        let Some(raw) = raw else {
            return Ok(Self(String::new()));
        };
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Ok(Self(String::new()));
        }
        Self::parse_non_empty(trimmed)
    }

    pub fn parse_required(raw: String) -> Result<Self, WorkstreamError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(WorkstreamError::InvalidFilePath(
                "path cannot be empty".to_string(),
            ));
        }
        Self::parse_non_empty(trimmed)
    }

    fn parse_non_empty(trimmed: &str) -> Result<Self, WorkstreamError> {
        if trimmed.contains('\0') {
            return Err(WorkstreamError::InvalidFilePath(
                "path cannot contain NUL bytes".to_string(),
            ));
        }
        let path = Path::new(trimmed);
        if path.is_absolute() {
            return Err(WorkstreamError::InvalidFilePath(
                "path must be relative to workspace".to_string(),
            ));
        }

        let mut parts: Vec<String> = Vec::new();
        for component in path.components() {
            match component {
                Component::Normal(seg) => {
                    parts.push(seg.to_string_lossy().into_owned());
                }
                Component::CurDir => {}
                Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                    return Err(WorkstreamError::InvalidFilePath(
                        "path cannot escape workspace root".to_string(),
                    ));
                }
            }
        }

        Ok(Self(parts.join("/")))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn into_inner(self) -> String {
        self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AbsoluteFilePath(String);

impl AbsoluteFilePath {
    pub fn parse(raw: String) -> Result<Self, WorkstreamError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(WorkstreamError::InvalidFilePath(
                "abs_path cannot be empty".to_string(),
            ));
        }
        if trimmed.contains('\0') {
            return Err(WorkstreamError::InvalidFilePath(
                "abs_path cannot contain NUL bytes".to_string(),
            ));
        }
        if !Path::new(trimmed).is_absolute() {
            return Err(WorkstreamError::InvalidFilePath(
                "abs_path must be an absolute path".to_string(),
            ));
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileContentTarget {
    RelativeShared(RelativeWorkspacePath),
    Absolute(AbsoluteFilePath),
}

impl FileContentTarget {
    pub fn parse(query: FileContentQuery) -> Result<Self, WorkstreamError> {
        match (query.path, query.abs_path) {
            (Some(path), None) => Ok(Self::RelativeShared(RelativeWorkspacePath::parse_required(
                path,
            )?)),
            (None, Some(abs_path)) => Ok(Self::Absolute(AbsoluteFilePath::parse(abs_path)?)),
            (Some(_), Some(_)) => Err(WorkstreamError::InvalidFilePath(
                "provide only one of 'path' or 'abs_path'".to_string(),
            )),
            (None, None) => Err(WorkstreamError::InvalidFilePath(
                "either 'path' or 'abs_path' is required".to_string(),
            )),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenInIdeTarget {
    pub abs_path: AbsoluteFilePath,
    pub line: Option<u32>,
}

impl OpenInIdeTarget {
    pub fn parse(req: OpenInIdeRequest) -> Result<Self, WorkstreamError> {
        let abs_path = AbsoluteFilePath::parse(req.abs_path)?;
        let line = req.line.filter(|&l| l > 0);
        Ok(Self { abs_path, line })
    }
}

pub fn is_ignored_entry(name: &str) -> bool {
    IGNORED_DIR_NAMES.contains(&name) || name.ends_with(".pyc")
}

pub fn format_relative_path(base: &Path, target: &Path) -> String {
    match target.strip_prefix(base) {
        Ok(rel) => rel
            .components()
            .filter_map(|c| match c {
                Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("/"),
        Err(_) => String::new(),
    }
}

pub fn resolve_shared_path(
    workspace_path: &str,
    rel: &RelativeWorkspacePath,
) -> Result<(PathBuf, PathBuf), WorkstreamError> {
    let canonical_base = std::fs::canonicalize(workspace_path).map_err(|err| {
        if err.kind() == io::ErrorKind::NotFound {
            WorkstreamError::FileNotFound("workspace directory not found".to_string())
        } else {
            WorkstreamError::Internal(err.to_string())
        }
    })?;

    let candidate = if rel.as_str().is_empty() {
        canonical_base.clone()
    } else {
        canonical_base.join(rel.as_str())
    };

    let canonical_target = std::fs::canonicalize(&candidate).map_err(|err| {
        if err.kind() == io::ErrorKind::NotFound {
            WorkstreamError::FileNotFound(format!("path not found: {}", rel.as_str()))
        } else {
            WorkstreamError::InvalidFilePath(err.to_string())
        }
    })?;

    if !canonical_target.starts_with(&canonical_base) {
        return Err(WorkstreamError::InvalidFilePath(
            "path escapes workspace root".to_string(),
        ));
    }

    Ok((canonical_base, canonical_target))
}

pub fn resolve_contained_abs_path(
    workspace_path: &str,
    repo_path: Option<&str>,
    abs: &AbsoluteFilePath,
) -> Result<(FileRoot, PathBuf, PathBuf), WorkstreamError> {
    let canonical_target = std::fs::canonicalize(abs.as_str()).map_err(|err| {
        if err.kind() == io::ErrorKind::NotFound {
            WorkstreamError::FileNotFound(format!("file not found: {}", abs.as_str()))
        } else {
            WorkstreamError::InvalidFilePath(err.to_string())
        }
    })?;

    if let Ok(canonical_ws) = std::fs::canonicalize(workspace_path)
        && canonical_target.starts_with(&canonical_ws)
    {
        return Ok((FileRoot::Shared, canonical_ws, canonical_target));
    }

    if let Some(rp) = repo_path
        && let Ok(canonical_repo) = std::fs::canonicalize(rp)
        && canonical_target.starts_with(&canonical_repo)
    {
        return Ok((FileRoot::Repo, canonical_repo, canonical_target));
    }

    Err(WorkstreamError::InvalidFilePath(
        "path is outside workstream shared space and repository".to_string(),
    ))
}

pub fn decode_file_preview(bytes: &[u8], total_size: u64) -> (bool, bool, Option<String>) {
    let truncated = total_size > MAX_PREVIEW_BYTES as u64 || bytes.len() > MAX_PREVIEW_BYTES;
    let slice = &bytes[..bytes.len().min(MAX_PREVIEW_BYTES)];

    if slice.contains(&0) {
        return (truncated, true, None);
    }

    match std::str::from_utf8(slice) {
        Ok(text) => (truncated, false, Some(text.to_string())),
        Err(err) => {
            if truncated && err.error_len().is_none() {
                let valid = &slice[..err.valid_up_to()];
                let text = std::str::from_utf8(valid).unwrap_or_default().to_string();
                (truncated, false, Some(text))
            } else {
                (truncated, true, None)
            }
        }
    }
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

    #[test]
    fn relative_workspace_path_normalizes_and_rejects_traversal() {
        assert_eq!(
            RelativeWorkspacePath::parse_optional(None)
                .unwrap()
                .as_str(),
            ""
        );
        assert_eq!(
            RelativeWorkspacePath::parse_optional(Some("  ".to_string()))
                .unwrap()
                .as_str(),
            ""
        );
        assert_eq!(
            RelativeWorkspacePath::parse_optional(Some(" ./plans/./spec.md ".to_string()))
                .unwrap()
                .as_str(),
            "plans/spec.md"
        );
        assert!(matches!(
            RelativeWorkspacePath::parse_optional(Some("../secret.txt".to_string())),
            Err(WorkstreamError::InvalidFilePath(_))
        ));
        assert!(matches!(
            RelativeWorkspacePath::parse_optional(Some("plans/../../etc/passwd".to_string())),
            Err(WorkstreamError::InvalidFilePath(_))
        ));
        assert!(matches!(
            RelativeWorkspacePath::parse_optional(Some("/etc/passwd".to_string())),
            Err(WorkstreamError::InvalidFilePath(_))
        ));
        assert!(matches!(
            RelativeWorkspacePath::parse_required("   ".to_string()),
            Err(WorkstreamError::InvalidFilePath(_))
        ));
    }

    #[test]
    fn decode_file_preview_handles_text_binary_and_truncation() {
        let (truncated, is_binary, content) = decode_file_preview(b"hello world", 11);
        assert!(!truncated);
        assert!(!is_binary);
        assert_eq!(content.as_deref(), Some("hello world"));

        let (truncated, is_binary, content) = decode_file_preview(b"abc\0def", 7);
        assert!(!truncated);
        assert!(is_binary);
        assert!(content.is_none());

        let (truncated, is_binary, content) = decode_file_preview(&[0xff, 0xfe, 0xfd], 3);
        assert!(!truncated);
        assert!(is_binary);
        assert!(content.is_none());

        let oversized = vec![b'a'; MAX_PREVIEW_BYTES + 10];
        let (truncated, is_binary, content) =
            decode_file_preview(&oversized, oversized.len() as u64);
        assert!(truncated);
        assert!(!is_binary);
        assert_eq!(content.unwrap().len(), MAX_PREVIEW_BYTES);
    }

    #[test]
    fn is_ignored_entry_filters_cache_dirs_and_pyc_files() {
        for ignored in [
            ".git",
            "node_modules",
            "target",
            "dist",
            ".tanstack",
            ".pytest_cache",
            ".ruff_cache",
            ".mypy_cache",
            "__pycache__",
            ".venv",
            "module.pyc",
            "helpers.cpython-312.pyc",
        ] {
            assert!(
                is_ignored_entry(ignored),
                "expected {ignored} to be ignored"
            );
        }

        for allowed in [
            "plan.md",
            "architecture-notes.md",
            "handoff.md",
            "notes",
            "pyc-summary.md",
            "report.txt",
        ] {
            assert!(
                !is_ignored_entry(allowed),
                "expected {allowed} not to be ignored"
            );
        }
    }
}
