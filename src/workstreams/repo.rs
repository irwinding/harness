use super::model::{OrchestratorSummary, Workstream};
use rusqlite::{Connection, OptionalExtension, params};

pub fn insert_with_orchestrator(
    conn: &mut Connection,
    ws: &Workstream,
    orch: &OrchestratorSummary,
) -> rusqlite::Result<()> {
    let tx = conn.transaction()?;

    tx.execute(
        "
        INSERT INTO workstreams (id, name, workspace_path, status, created_at, updated_at)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6)
        ",
        params![
            ws.id,
            ws.name,
            ws.workspace_path,
            ws.status,
            ws.created_at,
            ws.updated_at,
        ],
    )?;

    tx.execute(
        "INSERT INTO agents (id, workstream_id, parent_agent_id, name, role_name, status, created_at, updated_at)
         VALUES (?1, ?2, NULL, ?3, ?4, ?5, ?6, ?7)",
        params![
            orch.id,
            orch.workstream_id,
            orch.name,
            orch.role_name,
            orch.status,
            ws.created_at,
            ws.updated_at,
        ],
    )?;

    tx.commit()
}

pub fn list_all(conn: &Connection) -> rusqlite::Result<Vec<Workstream>> {
    let mut stmt = conn.prepare(
        "
        SELECT id, name, workspace_path, status, created_at, updated_at
        FROM workstreams
        ORDER BY created_at DESC
        ",
    )?;

    let rows = stmt.query_map([], |row| {
        Ok(Workstream {
            id: row.get(0)?,
            name: row.get(1)?,
            workspace_path: row.get(2)?,
            status: row.get(3)?,
            created_at: row.get(4)?,
            updated_at: row.get(5)?,
        })
    })?;

    rows.collect()
}

pub fn find_by_id(conn: &Connection, id: &str) -> rusqlite::Result<Option<Workstream>> {
    conn.query_row(
        "
        SELECT id, name, workspace_path, status, created_at, updated_at
        FROM workstreams
        WHERE id = ?1
        ",
        params![id],
        |row| {
            Ok(Workstream {
                id: row.get(0)?,
                name: row.get(1)?,
                workspace_path: row.get(2)?,
                status: row.get(3)?,
                created_at: row.get(4)?,
                updated_at: row.get(5)?,
            })
        },
    )
    .optional()
}
