use super::model::{Agent, AgentStatus};
use rusqlite::{Connection, OptionalExtension, params, types::Type};

fn row_to_agent(row: &rusqlite::Row<'_>) -> rusqlite::Result<Agent> {
    let raw_status: String = row.get(6)?;
    let status = AgentStatus::parse_str(&raw_status).ok_or_else(|| {
        rusqlite::Error::FromSqlConversionFailure(
            6,
            Type::Text,
            format!("invalid agent status: {raw_status}").into(),
        )
    })?;

    Ok(Agent {
        id: row.get(0)?,
        workstream_id: row.get(1)?,
        parent_agent_id: row.get(2)?,
        name: row.get(3)?,
        role_name: row.get(4)?,
        thread_id: row.get(5)?,
        status,
        created_at: row.get(7)?,
        updated_at: row.get(8)?,
    })
}

pub fn find_orchestrator_id(
    conn: &Connection,
    workstream_id: &str,
) -> rusqlite::Result<Option<String>> {
    conn.query_row(
        "SELECT id
         FROM agents
         WHERE workstream_id = ?1 AND role_name = 'orchestrator'",
        params![workstream_id],
        |row| row.get(0),
    )
    .optional()
}

pub fn has_permission(
    conn: &Connection,
    agent_id: &str,
    permission: &str,
) -> rusqlite::Result<bool> {
    let exists: i64 = conn.query_row(
        "SELECT EXISTS(
            SELECT 1
            FROM agents a
            JOIN role_permissions rp ON rp.role_name = a.role_name
            WHERE a.id = ?1 AND rp.permission_name = ?2
        )",
        params![agent_id, permission],
        |row| row.get(0),
    )?;
    Ok(exists == 1)
}

pub fn insert(conn: &Connection, agent: &Agent) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO agents (
            id, workstream_id, parent_agent_id, name, role_name, thread_id, status, created_at, updated_at
         )
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            agent.id,
            agent.workstream_id,
            agent.parent_agent_id,
            agent.name,
            agent.role_name,
            agent.thread_id,
            agent.status.as_str(),
            agent.created_at,
            agent.updated_at,
        ],
    )?;
    Ok(())
}

pub fn list_by_workstream(conn: &Connection, workstream_id: &str) -> rusqlite::Result<Vec<Agent>> {
    let mut stmt = conn.prepare(
        "SELECT id, workstream_id, parent_agent_id, name, role_name, thread_id, status, created_at, updated_at
         FROM agents
         WHERE workstream_id = ?1
         ORDER BY created_at ASC",
    )?;

    let rows = stmt.query_map(params![workstream_id], row_to_agent)?;
    rows.collect()
}

pub fn find_by_id(conn: &Connection, agent_id: &str) -> rusqlite::Result<Option<Agent>> {
    conn.query_row(
        "SELECT id, workstream_id, parent_agent_id, name, role_name, thread_id, status, created_at, updated_at
         FROM agents
         WHERE id = ?1",
        params![agent_id],
        row_to_agent,
    )
    .optional()
}

pub fn find_by_thread_id(conn: &Connection, thread_id: &str) -> rusqlite::Result<Option<Agent>> {
    conn.query_row(
        "SELECT id, workstream_id, parent_agent_id, name, role_name, thread_id, status, created_at, updated_at
         FROM agents
         WHERE thread_id = ?1",
        params![thread_id],
        row_to_agent,
    )
    .optional()
}

pub fn list_permissions(conn: &Connection, agent_id: &str) -> rusqlite::Result<Vec<String>> {
    let mut stmt = conn.prepare(
        "SELECT rp.permission_name
         FROM agents a
         JOIN role_permissions rp ON rp.role_name = a.role_name
         WHERE a.id = ?1
         ORDER BY rp.permission_name ASC",
    )?;

    let rows = stmt.query_map(params![agent_id], |row| row.get(0))?;
    rows.collect()
}

pub fn update_thread_id(
    conn: &Connection,
    agent_id: &str,
    thread_id: &str,
    updated_at: &str,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE agents SET thread_id = ?1, updated_at = ?2 WHERE id = ?3",
        params![thread_id, updated_at, agent_id],
    )?;
    Ok(())
}

pub fn update_status(
    conn: &Connection,
    agent_id: &str,
    status: AgentStatus,
    updated_at: &str,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE agents SET status = ?1, updated_at = ?2 WHERE id = ?3",
        params![status.as_str(), updated_at, agent_id],
    )?;
    Ok(())
}

pub fn mark_running_as_error(
    conn: &Connection,
    workstream_id: &str,
    updated_at: &str,
) -> rusqlite::Result<Vec<String>> {
    let mut stmt =
        conn.prepare("SELECT id FROM agents WHERE workstream_id = ?1 AND status = 'running'")?;
    let rows = stmt.query_map(params![workstream_id], |row| row.get::<_, String>(0))?;
    let ids: Vec<String> = rows.collect::<rusqlite::Result<_>>()?;

    if !ids.is_empty() {
        conn.execute(
            "UPDATE agents SET status = 'error', updated_at = ?1
             WHERE workstream_id = ?2 AND status = 'running'",
            params![updated_at, workstream_id],
        )?;
    }

    Ok(ids)
}
