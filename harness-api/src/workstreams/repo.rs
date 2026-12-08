use super::model::{Workstream, WorkstreamStatus};
use crate::agents::{model::Agent, repo as agents_repo};
use rusqlite::{Connection, OptionalExtension, params, types::Type};

fn row_to_workstream(row: &rusqlite::Row<'_>) -> rusqlite::Result<Workstream> {
    let raw_status: String = row.get(4)?;
    let status = WorkstreamStatus::parse_str(&raw_status).ok_or_else(|| {
        rusqlite::Error::FromSqlConversionFailure(
            4,
            Type::Text,
            format!("invalid workstream status: {raw_status}").into(),
        )
    })?;

    Ok(Workstream {
        id: row.get(0)?,
        name: row.get(1)?,
        workspace_path: row.get(2)?,
        repo_path: row.get(3)?,
        status,
        created_at: row.get(5)?,
        updated_at: row.get(6)?,
    })
}

pub fn insert_with_orchestrator(
    conn: &mut Connection,
    ws: &Workstream,
    orch: &Agent,
) -> rusqlite::Result<()> {
    let tx = conn.transaction()?;

    tx.execute(
        "INSERT INTO workstreams (id, name, workspace_path, repo_path, status, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            ws.id,
            ws.name,
            ws.workspace_path,
            ws.repo_path,
            ws.status.as_str(),
            ws.created_at,
            ws.updated_at,
        ],
    )?;

    agents_repo::insert(&tx, orch)?;

    tx.commit()
}

pub fn list_all(conn: &Connection, include_archived: bool) -> rusqlite::Result<Vec<Workstream>> {
    let sql = if include_archived {
        "SELECT id, name, workspace_path, repo_path, status, created_at, updated_at
         FROM workstreams
         ORDER BY created_at DESC"
    } else {
        "SELECT id, name, workspace_path, repo_path, status, created_at, updated_at
         FROM workstreams
         WHERE status = 'active'
         ORDER BY created_at DESC"
    };

    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map([], row_to_workstream)?;
    rows.collect()
}

pub fn update(
    conn: &Connection,
    id: &str,
    name: Option<&str>,
    status: Option<WorkstreamStatus>,
    updated_at: &str,
) -> rusqlite::Result<Option<Workstream>> {
    let status_str = status.map(|s| s.as_str());
    let affected = conn.execute(
        "UPDATE workstreams
         SET name = COALESCE(?1, name),
             status = COALESCE(?2, status),
             updated_at = ?3
         WHERE id = ?4",
        params![name, status_str, updated_at, id],
    )?;

    if affected == 0 {
        return Ok(None);
    }

    find_by_id(conn, id)
}

pub fn find_by_id(conn: &Connection, id: &str) -> rusqlite::Result<Option<Workstream>> {
    conn.query_row(
        "SELECT id, name, workspace_path, repo_path, status, created_at, updated_at
         FROM workstreams
         WHERE id = ?1",
        params![id],
        row_to_workstream,
    )
    .optional()
}
