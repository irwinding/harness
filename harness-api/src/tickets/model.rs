use serde::{Deserialize, Deserializer, Serialize};

#[derive(Debug)]
pub enum TicketError {
    InvalidTitle,
    InvalidStatus,
    InvalidPriority,
    WorkstreamNotFound,
    NotFound,
    Internal(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TicketStatus {
    Todo,
    InProgress,
    InReview,
    Done,
    Canceled,
}

impl TicketStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Todo => "todo",
            Self::InProgress => "in_progress",
            Self::InReview => "in_review",
            Self::Done => "done",
            Self::Canceled => "canceled",
        }
    }

    pub fn parse_str(value: &str) -> Option<Self> {
        match value {
            "todo" => Some(Self::Todo),
            "in_progress" => Some(Self::InProgress),
            "in_review" => Some(Self::InReview),
            "done" => Some(Self::Done),
            "canceled" => Some(Self::Canceled),
            _ => None,
        }
    }

    pub fn parse(raw: &str) -> Result<Self, TicketError> {
        Self::parse_str(raw.trim()).ok_or(TicketError::InvalidStatus)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TicketPriority {
    Low,
    Medium,
    High,
    Urgent,
}

impl TicketPriority {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Urgent => "urgent",
        }
    }

    pub fn parse_str(value: &str) -> Option<Self> {
        match value {
            "low" => Some(Self::Low),
            "medium" => Some(Self::Medium),
            "high" => Some(Self::High),
            "urgent" => Some(Self::Urgent),
            _ => None,
        }
    }

    pub fn parse(raw: &str) -> Result<Self, TicketError> {
        Self::parse_str(raw.trim()).ok_or(TicketError::InvalidPriority)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TicketTitle(String);

impl TicketTitle {
    pub fn parse(raw: String) -> Result<Self, TicketError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(TicketError::InvalidTitle);
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn into_inner(self) -> String {
        self.0
    }
}

pub fn format_ticket_key(number: i64) -> String {
    format!("HAR-{number}")
}

pub fn format_ticket_filename(number: i64) -> String {
    format!("HAR-{number}.md")
}

pub fn format_ticket_file_path(number: i64) -> String {
    format!("tickets/HAR-{number}.md")
}

#[derive(Debug, Clone)]
pub struct TicketRecord {
    pub id: String,
    pub number: i64,
    pub title: String,
    pub status: TicketStatus,
    pub priority: TicketPriority,
    pub workstream_id: Option<String>,
    pub file_path: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Ticket {
    pub id: String,
    pub number: i64,
    pub key: String,
    pub title: String,
    pub description_md: String,
    pub status: TicketStatus,
    pub priority: TicketPriority,
    pub workstream_id: Option<String>,
    pub file_path: String,
    pub created_at: String,
    pub updated_at: String,
}

impl Ticket {
    pub fn from_record(record: TicketRecord, description_md: String) -> Self {
        Self {
            key: format_ticket_key(record.number),
            id: record.id,
            number: record.number,
            title: record.title,
            description_md,
            status: record.status,
            priority: record.priority,
            workstream_id: record.workstream_id,
            file_path: record.file_path,
            created_at: record.created_at,
            updated_at: record.updated_at,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct TicketSummary {
    pub id: String,
    pub number: i64,
    pub key: String,
    pub title: String,
    pub status: TicketStatus,
    pub priority: TicketPriority,
    pub workstream_id: Option<String>,
    pub file_path: String,
    pub created_at: String,
    pub updated_at: String,
}

impl TicketSummary {
    pub fn from_record(record: TicketRecord) -> Self {
        Self {
            key: format_ticket_key(record.number),
            id: record.id,
            number: record.number,
            title: record.title,
            status: record.status,
            priority: record.priority,
            workstream_id: record.workstream_id,
            file_path: record.file_path,
            created_at: record.created_at,
            updated_at: record.updated_at,
        }
    }
}

#[derive(Deserialize)]
pub struct CreateTicketRequest {
    pub title: String,
    pub description_md: Option<String>,
    pub status: Option<String>,
    pub priority: Option<String>,
    pub workstream_id: Option<String>,
}

fn deserialize_double_option<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Deserialize::deserialize(deserializer).map(Some)
}

#[derive(Deserialize)]
pub struct UpdateTicketRequest {
    pub title: Option<String>,
    pub description_md: Option<String>,
    pub status: Option<String>,
    pub priority: Option<String>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub workstream_id: Option<Option<String>>,
}

#[derive(Deserialize)]
pub struct ListTicketsQuery {
    pub status: Option<String>,
    pub workstream_id: Option<String>,
}

pub struct TicketFilter {
    pub status: Option<TicketStatus>,
    pub workstream_id: Option<String>,
}

pub struct TicketUpdate {
    pub title: Option<TicketTitle>,
    pub description_md: Option<String>,
    pub status: Option<TicketStatus>,
    pub priority: Option<TicketPriority>,
    pub workstream_id: Option<Option<String>>,
}

pub fn normalize_optional_id(raw: Option<String>) -> Option<String> {
    raw.and_then(|value| {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    })
}

fn yaml_quote(value: &str) -> String {
    let escaped = value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\r', "\\r")
        .replace('\n', "\\n");
    format!("\"{escaped}\"")
}

pub fn render_ticket_markdown(ticket: &Ticket) -> String {
    let workstream_line = match &ticket.workstream_id {
        Some(ws_id) => format!("workstream_id: {ws_id}"),
        None => "workstream_id: null".to_string(),
    };

    format!(
        "---\nid: {}\nkey: {}\ntitle: {}\nstatus: {}\npriority: {}\n{}\ncreated_at: {}\nupdated_at: {}\n---\n\n{}",
        ticket.id,
        ticket.key,
        yaml_quote(&ticket.title),
        ticket.status.as_str(),
        ticket.priority.as_str(),
        workstream_line,
        ticket.created_at,
        ticket.updated_at,
        ticket.description_md,
    )
}

pub fn parse_markdown_body(raw: &str) -> String {
    let after_open = if let Some(rest) = raw.strip_prefix("---\r\n") {
        rest
    } else if let Some(rest) = raw.strip_prefix("---\n") {
        rest
    } else {
        return raw.to_string();
    };

    let mut offset = 0;
    for line in after_open.split_inclusive('\n') {
        let trimmed_line = line.trim_end_matches(['\r', '\n']);
        offset += line.len();
        if trimmed_line == "---" {
            let body = &after_open[offset..];
            let body = body
                .strip_prefix("\r\n")
                .or_else(|| body.strip_prefix('\n'))
                .unwrap_or(body);
            return body.to_string();
        }
    }

    raw.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticket_title_trims_valid_input() {
        let title = TicketTitle::parse("  Implement TipTap editor \n".to_string()).unwrap();
        assert_eq!(title.into_inner(), "Implement TipTap editor");
    }

    #[test]
    fn ticket_title_rejects_empty_and_whitespace() {
        assert!(matches!(
            TicketTitle::parse("".to_string()),
            Err(TicketError::InvalidTitle)
        ));
        assert!(matches!(
            TicketTitle::parse("   \t\n ".to_string()),
            Err(TicketError::InvalidTitle)
        ));
    }

    #[test]
    fn ticket_status_round_trips_all_variants() {
        let variants = [
            TicketStatus::Todo,
            TicketStatus::InProgress,
            TicketStatus::InReview,
            TicketStatus::Done,
            TicketStatus::Canceled,
        ];
        for variant in variants {
            assert_eq!(TicketStatus::parse_str(variant.as_str()), Some(variant));
            assert_eq!(
                TicketStatus::parse(&format!(" {} ", variant.as_str())).unwrap(),
                variant
            );
        }
        assert!(matches!(
            TicketStatus::parse("backlog"),
            Err(TicketError::InvalidStatus)
        ));
    }

    #[test]
    fn ticket_priority_round_trips_all_variants() {
        let variants = [
            TicketPriority::Low,
            TicketPriority::Medium,
            TicketPriority::High,
            TicketPriority::Urgent,
        ];
        for variant in variants {
            assert_eq!(TicketPriority::parse_str(variant.as_str()), Some(variant));
            assert_eq!(
                TicketPriority::parse(&format!(" {} ", variant.as_str())).unwrap(),
                variant
            );
        }
        assert!(matches!(
            TicketPriority::parse("critical"),
            Err(TicketError::InvalidPriority)
        ));
    }

    #[test]
    fn frontmatter_serialize_and_parse_round_trips() {
        let ticket = Ticket {
            id: "01950000-0000-7000-8000-000000000001".to_string(),
            number: 1,
            key: "HAR-1".to_string(),
            title: "Add \"Markdown\": local-first specs".to_string(),
            description_md: "# Overview\n\n- [x] Storage\n---\nHorizontal rule kept".to_string(),
            status: TicketStatus::InProgress,
            priority: TicketPriority::High,
            workstream_id: Some("ws-123".to_string()),
            file_path: "tickets/HAR-1.md".to_string(),
            created_at: "2026-01-01T00:00:00.000Z".to_string(),
            updated_at: "2026-01-01T00:00:00.000Z".to_string(),
        };

        let rendered = render_ticket_markdown(&ticket);
        assert!(
            rendered.starts_with("---\nid: 01950000-0000-7000-8000-000000000001\nkey: HAR-1\n")
        );
        assert!(rendered.contains("title: \"Add \\\"Markdown\\\": local-first specs\""));
        assert!(rendered.contains("workstream_id: ws-123"));

        let parsed = parse_markdown_body(&rendered);
        assert_eq!(parsed, ticket.description_md);
    }

    #[test]
    fn frontmatter_handles_empty_body_and_plain_markdown() {
        let ticket = Ticket {
            id: "01950000-0000-7000-8000-000000000002".to_string(),
            number: 2,
            key: "HAR-2".to_string(),
            title: "Empty body".to_string(),
            description_md: String::new(),
            status: TicketStatus::Todo,
            priority: TicketPriority::Medium,
            workstream_id: None,
            file_path: "tickets/HAR-2.md".to_string(),
            created_at: "2026-01-01T00:00:00.000Z".to_string(),
            updated_at: "2026-01-01T00:00:00.000Z".to_string(),
        };

        let rendered = render_ticket_markdown(&ticket);
        assert!(rendered.contains("workstream_id: null"));
        assert_eq!(parse_markdown_body(&rendered), "");
        assert_eq!(parse_markdown_body("# No frontmatter"), "# No frontmatter");
    }
}
