use super::model::{Workstream, WorkstreamStatus};
use crate::agents::{model::Agent, repo as agents_repo};
use rusqlite::{Connection, OptionalExtension, params, types::Type};

fn row_to_workstream(row: &rusqlite::Row<'_>) -> rusqlite::Result<Workstream> {
    let raw_status: String = row.get(3)?;
    let status = WorkstreamStatus::parse_str(&raw_status).ok_or_else(|| {
        rusqlite::Error::FromSqlConversionFailure(
            3,
            Type::Text,
            format!("invalid workstream status: {raw_status}").into(),
        )
    })?;

    Ok(Workstream {
        id: row.get(0)?,
        name: row.get(1)?,
        workspace_path: row.get(2)?,
        status,
        created_at: row.get(4)?,
        updated_at: row.get(5)?,
    })
}

pub fn insert_with_orchestrator(
    conn: &mut Connection,
    ws: &Workstream,
    orch: &Agent,
) -> rusqlite::Result<()> {
    let tx = conn.transaction()?;

    tx.execute(
        "INSERT INTO workstreams (id, name, workspace_path, status, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            ws.id,
            ws.name,
            ws.workspace_path,
            ws.status.as_str(),
            ws.created_at,
            ws.updated_at,
        ],
    )?;

    agents_repo::insert(&tx, orch)?;

    tx.commit()
}

pub fn list_all(conn: &Connection) -> rusqlite::Result<Vec<Workstream>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, workspace_path, status, created_at, updated_at
         FROM workstreams
         ORDER BY created_at DESC",
    )?;

    let rows = stmt.query_map([], row_to_workstream)?;
    rows.collect()
}

pub fn find_by_id(conn: &Connection, id: &str) -> rusqlite::Result<Option<Workstream>> {
    conn.query_row(
        "SELECT id, name, workspace_path, status, created_at, updated_at
         FROM workstreams
         WHERE id = ?1",
        params![id],
        row_to_workstream,
    )
    .optional()
}
