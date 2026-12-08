use super::model::{Agent, AgentStatus};
use crate::runtime::{ThreadItemView, ThreadTurn};
use rusqlite::{Connection, OptionalExtension, params, types::Type};
use std::collections::HashMap;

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

pub fn upsert_turn(
    conn: &Connection,
    turn_id: &str,
    agent_id: &str,
    thread_id: &str,
    status: &str,
    now: &str,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO thread_turns (id, agent_id, thread_id, seq, status, created_at, updated_at)
         VALUES (
             ?1,
             ?2,
             ?3,
             COALESCE((SELECT MAX(seq) + 1 FROM thread_turns WHERE agent_id = ?2), 0),
             ?4,
             ?5,
             ?5
         )
         ON CONFLICT(id) DO UPDATE SET
             thread_id = excluded.thread_id,
             status = excluded.status,
             updated_at = excluded.updated_at",
        params![turn_id, agent_id, thread_id, status, now],
    )?;
    Ok(())
}

pub fn update_turn_status(
    conn: &Connection,
    turn_id: &str,
    status: &str,
    updated_at: &str,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE thread_turns SET status = ?1, updated_at = ?2 WHERE id = ?3",
        params![status, updated_at, turn_id],
    )?;
    Ok(())
}

pub fn upsert_turn_item(
    conn: &Connection,
    turn_id: &str,
    agent_id: &str,
    item: &ThreadItemView,
    now: &str,
) -> rusqlite::Result<()> {
    let payload_json = serde_json::to_string(item)
        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;

    if item.kind == "user_message" {
        let synthetic_id = format!("user-{turn_id}");
        if item.id != synthetic_id {
            let replaced = conn.execute(
                "UPDATE thread_items
                 SET id = ?1, status = ?2, payload_json = ?3, updated_at = ?4
                 WHERE turn_id = ?5 AND id = ?6",
                params![
                    item.id,
                    item.status,
                    payload_json,
                    now,
                    turn_id,
                    synthetic_id
                ],
            )?;
            if replaced > 0 {
                return Ok(());
            }
        }
    }

    conn.execute(
        "INSERT INTO thread_items (
            id, turn_id, agent_id, seq, kind, status, payload_json, created_at, updated_at
         )
         VALUES (
             ?1,
             ?2,
             ?3,
             COALESCE((SELECT MAX(seq) + 1 FROM thread_items WHERE turn_id = ?2), 0),
             ?4,
             ?5,
             ?6,
             ?7,
             ?7
         )
         ON CONFLICT(id) DO UPDATE SET
             kind = excluded.kind,
             status = excluded.status,
             payload_json = excluded.payload_json,
             updated_at = excluded.updated_at",
        params![
            item.id,
            turn_id,
            agent_id,
            item.kind,
            item.status,
            payload_json,
            now,
        ],
    )?;
    Ok(())
}

pub fn list_turns_for_agent(
    conn: &Connection,
    agent_id: &str,
) -> rusqlite::Result<Vec<ThreadTurn>> {
    let mut turn_stmt = conn.prepare(
        "SELECT id, status
         FROM thread_turns
         WHERE agent_id = ?1
         ORDER BY seq ASC, created_at ASC",
    )?;
    let turn_rows = turn_stmt.query_map(params![agent_id], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    let raw_turns: Vec<(String, String)> = turn_rows.collect::<rusqlite::Result<_>>()?;

    let mut item_stmt = conn.prepare(
        "SELECT turn_id, payload_json
         FROM thread_items
         WHERE agent_id = ?1
         ORDER BY seq ASC, created_at ASC",
    )?;
    let item_rows = item_stmt.query_map(params![agent_id], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;

    let mut items_by_turn: HashMap<String, Vec<ThreadItemView>> = HashMap::new();
    for row in item_rows {
        let (turn_id, payload_json) = row?;
        let item: ThreadItemView = serde_json::from_str(&payload_json)
            .map_err(|e| rusqlite::Error::FromSqlConversionFailure(1, Type::Text, Box::new(e)))?;
        items_by_turn.entry(turn_id).or_default().push(item);
    }

    Ok(raw_turns
        .into_iter()
        .map(|(id, status)| {
            let items = items_by_turn.remove(&id).unwrap_or_default();
            ThreadTurn { id, status, items }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::workstreams::{
        model::{Workstream, WorkstreamStatus},
        repo as workstreams_repo,
    };

    fn seed_agent(conn: &mut Connection) -> Agent {
        let now = "2026-01-01T00:00:00.000Z".to_string();
        let ws = Workstream {
            id: "ws_1".to_string(),
            name: "Persist test".to_string(),
            status: WorkstreamStatus::Active,
            workspace_path: "/tmp/ws_1".to_string(),
            repo_path: Some("/tmp/repo".to_string()),
            created_at: now.clone(),
            updated_at: now.clone(),
        };
        let agent = Agent {
            id: "ag_1".to_string(),
            workstream_id: ws.id.clone(),
            parent_agent_id: None,
            name: "Orchestrator".to_string(),
            role_name: "orchestrator".to_string(),
            thread_id: Some("thr_1".to_string()),
            status: AgentStatus::Idle,
            created_at: now.clone(),
            updated_at: now,
        };
        workstreams_repo::insert_with_orchestrator(conn, &ws, &agent).unwrap();
        agent
    }

    #[test]
    fn thread_turns_and_items_round_trip_in_sqlite() {
        let mut conn = db::open_in_memory();
        db::run_migrations(&mut conn);
        let agent = seed_agent(&mut conn);

        upsert_turn(
            &conn,
            "turn_1",
            &agent.id,
            "thr_1",
            "running",
            "2026-01-01T00:00:01.000Z",
        )
        .unwrap();

        let synthetic_user = ThreadItemView {
            id: "user-turn_1".to_string(),
            kind: "user_message".to_string(),
            text: Some("Inspect Cargo.toml".to_string()),
            command: None,
            status: None,
            output: None,
        };
        upsert_turn_item(
            &conn,
            "turn_1",
            &agent.id,
            &synthetic_user,
            "2026-01-01T00:00:01.000Z",
        )
        .unwrap();

        // Real Codex user_message replaces the synthetic placeholder in-place
        let real_user = ThreadItemView {
            id: "item_user_real".to_string(),
            kind: "user_message".to_string(),
            text: Some("Inspect Cargo.toml".to_string()),
            command: None,
            status: None,
            output: None,
        };
        upsert_turn_item(
            &conn,
            "turn_1",
            &agent.id,
            &real_user,
            "2026-01-01T00:00:01.500Z",
        )
        .unwrap();

        let cmd_item = ThreadItemView {
            id: "cmd_1".to_string(),
            kind: "command_execution".to_string(),
            text: None,
            command: Some("cat Cargo.toml".to_string()),
            status: Some("completed".to_string()),
            output: Some("[package]\nname = \"harness-api\"".to_string()),
        };
        upsert_turn_item(
            &conn,
            "turn_1",
            &agent.id,
            &cmd_item,
            "2026-01-01T00:00:02.000Z",
        )
        .unwrap();

        let agent_msg = ThreadItemView {
            id: "msg_1".to_string(),
            kind: "agent_message".to_string(),
            text: Some("It defines the harness-api crate.".to_string()),
            command: None,
            status: None,
            output: None,
        };
        upsert_turn_item(
            &conn,
            "turn_1",
            &agent.id,
            &agent_msg,
            "2026-01-01T00:00:03.000Z",
        )
        .unwrap();

        update_turn_status(&conn, "turn_1", "completed", "2026-01-01T00:00:03.500Z").unwrap();

        // Second turn on a newer thread_id after fallback
        upsert_turn(
            &conn,
            "turn_2",
            &agent.id,
            "thr_2",
            "completed",
            "2026-01-01T00:01:00.000Z",
        )
        .unwrap();
        let turn2_user = ThreadItemView {
            id: "user-turn_2".to_string(),
            kind: "user_message".to_string(),
            text: Some("Follow up".to_string()),
            command: None,
            status: None,
            output: None,
        };
        upsert_turn_item(
            &conn,
            "turn_2",
            &agent.id,
            &turn2_user,
            "2026-01-01T00:01:00.000Z",
        )
        .unwrap();

        let turns = list_turns_for_agent(&conn, &agent.id).unwrap();
        assert_eq!(turns.len(), 2);
        assert_eq!(turns[0].id, "turn_1");
        assert_eq!(turns[0].status, "completed");
        assert_eq!(turns[0].items, vec![real_user, cmd_item, agent_msg]);
        assert_eq!(turns[1].id, "turn_2");
        assert_eq!(turns[1].items, vec![turn2_user]);
    }
}
