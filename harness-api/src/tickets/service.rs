use super::model::{
    Ticket, TicketError, TicketFilter, TicketPriority, TicketStatus, TicketSummary, TicketTitle,
    TicketUpdate, format_ticket_filename, parse_markdown_body, render_ticket_markdown,
};
use super::repo::{self, NewTicketRow};
use crate::shared;
use crate::workstreams::repo as workstreams_repo;
use rusqlite::Connection;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

fn disk_path(tickets_dir: &Path, number: i64) -> PathBuf {
    tickets_dir.join(format_ticket_filename(number))
}

fn read_description_from_disk(tickets_dir: &Path, number: i64) -> Result<String, TicketError> {
    let path = disk_path(tickets_dir, number);
    match fs::read_to_string(&path) {
        Ok(raw) => Ok(parse_markdown_body(&raw)),
        Err(err) if err.kind() == ErrorKind::NotFound => Ok(String::new()),
        Err(err) => Err(TicketError::Internal(err.to_string())),
    }
}

fn write_ticket_to_disk(tickets_dir: &Path, ticket: &Ticket) -> Result<(), TicketError> {
    fs::create_dir_all(tickets_dir).map_err(|e| TicketError::Internal(e.to_string()))?;
    let path = disk_path(tickets_dir, ticket.number);
    let content = render_ticket_markdown(ticket);
    fs::write(&path, content).map_err(|e| TicketError::Internal(e.to_string()))
}

fn ensure_workstream_exists(conn: &Connection, workstream_id: &str) -> Result<(), TicketError> {
    let exists = workstreams_repo::find_by_id(conn, workstream_id)
        .map_err(|e| TicketError::Internal(e.to_string()))?
        .is_some();
    if !exists {
        return Err(TicketError::WorkstreamNotFound);
    }
    Ok(())
}

pub fn create_ticket(
    conn: &mut Connection,
    tickets_dir: &Path,
    title: TicketTitle,
    description_md: String,
    status: TicketStatus,
    priority: TicketPriority,
    workstream_id: Option<String>,
) -> Result<Ticket, TicketError> {
    if let Some(ref ws_id) = workstream_id {
        ensure_workstream_exists(conn, ws_id)?;
    }

    let id = shared::new_id();
    let now = shared::now_utc();
    let title_str = title.into_inner();

    let record = repo::insert_next(
        conn,
        &NewTicketRow {
            id: &id,
            title: &title_str,
            status,
            priority,
            workstream_id: workstream_id.as_deref(),
            created_at: &now,
            updated_at: &now,
        },
    )
    .map_err(|e| TicketError::Internal(e.to_string()))?;

    let ticket = Ticket::from_record(record, description_md);
    if let Err(err) = write_ticket_to_disk(tickets_dir, &ticket) {
        let _ = repo::delete(conn, &ticket.id);
        return Err(err);
    }

    Ok(ticket)
}

pub fn list_tickets(
    conn: &Connection,
    filter: TicketFilter,
) -> Result<Vec<TicketSummary>, TicketError> {
    let records = repo::list(conn, filter.status, filter.workstream_id.as_deref())
        .map_err(|e| TicketError::Internal(e.to_string()))?;
    Ok(records
        .into_iter()
        .map(TicketSummary::from_record)
        .collect())
}

pub fn get_ticket(conn: &Connection, tickets_dir: &Path, id: &str) -> Result<Ticket, TicketError> {
    let record = repo::find_by_id(conn, id)
        .map_err(|e| TicketError::Internal(e.to_string()))?
        .ok_or(TicketError::NotFound)?;

    let description_md = read_description_from_disk(tickets_dir, record.number)?;
    Ok(Ticket::from_record(record, description_md))
}

pub fn update_ticket(
    conn: &Connection,
    tickets_dir: &Path,
    id: &str,
    update: TicketUpdate,
) -> Result<Ticket, TicketError> {
    let mut record = repo::find_by_id(conn, id)
        .map_err(|e| TicketError::Internal(e.to_string()))?
        .ok_or(TicketError::NotFound)?;

    if let Some(Some(ref ws_id)) = update.workstream_id {
        ensure_workstream_exists(conn, ws_id)?;
    }

    if let Some(title) = update.title {
        record.title = title.into_inner();
    }
    if let Some(status) = update.status {
        record.status = status;
    }
    if let Some(priority) = update.priority {
        record.priority = priority;
    }
    if let Some(workstream_id) = update.workstream_id {
        record.workstream_id = workstream_id;
    }

    record.updated_at = shared::now_utc();

    let description_md = match update.description_md {
        Some(md) => md,
        None => read_description_from_disk(tickets_dir, record.number)?,
    };

    repo::update(conn, &record).map_err(|e| TicketError::Internal(e.to_string()))?;

    let ticket = Ticket::from_record(record, description_md);
    write_ticket_to_disk(tickets_dir, &ticket)?;

    Ok(ticket)
}

pub fn delete_ticket(conn: &Connection, tickets_dir: &Path, id: &str) -> Result<(), TicketError> {
    let record = repo::find_by_id(conn, id)
        .map_err(|e| TicketError::Internal(e.to_string()))?
        .ok_or(TicketError::NotFound)?;

    repo::delete(conn, id).map_err(|e| TicketError::Internal(e.to_string()))?;

    let path = disk_path(tickets_dir, record.number);
    match fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == ErrorKind::NotFound => Ok(()),
        Err(err) => Err(TicketError::Internal(err.to_string())),
    }
}
