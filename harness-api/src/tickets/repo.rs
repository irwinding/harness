use super::model::{TicketPriority, TicketRecord, TicketStatus, format_ticket_file_path};
use rusqlite::{Connection, OptionalExtension, params, types::Type};

fn row_to_ticket(row: &rusqlite::Row<'_>) -> rusqlite::Result<TicketRecord> {
    let raw_status: String = row.get(3)?;
    let status = TicketStatus::parse_str(&raw_status).ok_or_else(|| {
        rusqlite::Error::FromSqlConversionFailure(
            3,
            Type::Text,
            format!("invalid ticket status: {raw_status}").into(),
        )
    })?;

    let raw_priority: String = row.get(4)?;
    let priority = TicketPriority::parse_str(&raw_priority).ok_or_else(|| {
        rusqlite::Error::FromSqlConversionFailure(
            4,
            Type::Text,
            format!("invalid ticket priority: {raw_priority}").into(),
        )
    })?;

    Ok(TicketRecord {
        id: row.get(0)?,
        number: row.get(1)?,
        title: row.get(2)?,
        status,
        priority,
        workstream_id: row.get(5)?,
        file_path: row.get(6)?,
        created_at: row.get(7)?,
        updated_at: row.get(8)?,
    })
}

pub struct NewTicketRow<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub status: TicketStatus,
    pub priority: TicketPriority,
    pub workstream_id: Option<&'a str>,
    pub created_at: &'a str,
    pub updated_at: &'a str,
}

pub fn insert_next(
    conn: &mut Connection,
    new_ticket: &NewTicketRow<'_>,
) -> rusqlite::Result<TicketRecord> {
    let tx = conn.transaction()?;

    let number: i64 = tx.query_row(
        "SELECT COALESCE(MAX(number), 0) + 1 FROM tickets",
        [],
        |row| row.get(0),
    )?;
    let file_path = format_ticket_file_path(number);

    tx.execute(
        "INSERT INTO tickets (id, number, title, status, priority, workstream_id, file_path, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            new_ticket.id,
            number,
            new_ticket.title,
            new_ticket.status.as_str(),
            new_ticket.priority.as_str(),
            new_ticket.workstream_id,
            file_path,
            new_ticket.created_at,
            new_ticket.updated_at,
        ],
    )?;

    tx.commit()?;

    Ok(TicketRecord {
        id: new_ticket.id.to_string(),
        number,
        title: new_ticket.title.to_string(),
        status: new_ticket.status,
        priority: new_ticket.priority,
        workstream_id: new_ticket.workstream_id.map(str::to_string),
        file_path,
        created_at: new_ticket.created_at.to_string(),
        updated_at: new_ticket.updated_at.to_string(),
    })
}

pub fn list(
    conn: &Connection,
    status: Option<TicketStatus>,
    workstream_id: Option<&str>,
) -> rusqlite::Result<Vec<TicketRecord>> {
    let mut stmt = conn.prepare(
        "SELECT id, number, title, status, priority, workstream_id, file_path, created_at, updated_at
         FROM tickets
         WHERE (?1 IS NULL OR status = ?1)
           AND (?2 IS NULL OR workstream_id = ?2)
         ORDER BY created_at DESC, number DESC",
    )?;

    let status_param = status.map(|s| s.as_str());
    let rows = stmt.query_map(params![status_param, workstream_id], row_to_ticket)?;
    rows.collect()
}

pub fn find_by_id(conn: &Connection, id: &str) -> rusqlite::Result<Option<TicketRecord>> {
    conn.query_row(
        "SELECT id, number, title, status, priority, workstream_id, file_path, created_at, updated_at
         FROM tickets
         WHERE id = ?1",
        params![id],
        row_to_ticket,
    )
    .optional()
}

pub fn update(conn: &Connection, record: &TicketRecord) -> rusqlite::Result<usize> {
    conn.execute(
        "UPDATE tickets
         SET title = ?1,
             status = ?2,
             priority = ?3,
             workstream_id = ?4,
             updated_at = ?5
         WHERE id = ?6",
        params![
            record.title,
            record.status.as_str(),
            record.priority.as_str(),
            record.workstream_id,
            record.updated_at,
            record.id,
        ],
    )
}

pub fn delete(conn: &Connection, id: &str) -> rusqlite::Result<usize> {
    conn.execute("DELETE FROM tickets WHERE id = ?1", params![id])
}
