use super::protocol;
use super::types::{
    ApprovalDecisionKind, ApprovalKind, DynamicToolCallResponse, ModelOption, RuntimeError,
    ThreadHistory, ThreadItemView, ThreadStartConfig, ThreadTurn, TurnOptions, WorkstreamEvent,
};
use super::{CodexRuntime, DynamicToolHandler};
use crate::agents::{model::AgentStatus, repo as agents_repo};
use crate::shared;
use async_trait::async_trait;
use rusqlite::Connection;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex, Weak};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::{Mutex as AsyncMutex, OnceCell, broadcast, oneshot};
use tokio::task::JoinHandle;

const EVENT_CHANNEL_CAPACITY: usize = 256;

#[derive(Default)]
struct ThreadHistoryBuffer {
    turns_by_thread: HashMap<String, Vec<ThreadTurn>>,
}

impl ThreadHistoryBuffer {
    fn turns_for(&self, thread_id: &str) -> Vec<ThreadTurn> {
        self.turns_by_thread
            .get(thread_id)
            .cloned()
            .unwrap_or_default()
    }

    fn find_or_create_turn_mut<'a>(
        turns: &'a mut Vec<ThreadTurn>,
        turn_id: Option<&str>,
    ) -> &'a mut ThreadTurn {
        if let Some(tid) = turn_id.filter(|s| !s.is_empty()) {
            if let Some(idx) = turns.iter().position(|t| t.id == tid) {
                return &mut turns[idx];
            }
            turns.push(ThreadTurn {
                id: tid.to_string(),
                status: "inProgress".to_string(),
                items: Vec::new(),
            });
            return turns.last_mut().expect("just pushed turn");
        }

        if turns.is_empty() {
            turns.push(ThreadTurn {
                id: "turn-0".to_string(),
                status: "inProgress".to_string(),
                items: Vec::new(),
            });
        }
        turns.last_mut().expect("non-empty turns")
    }

    fn record_user_prompt(&mut self, thread_id: &str, turn_id: &str, prompt: &str) {
        if thread_id.is_empty() {
            return;
        }
        let turns = self
            .turns_by_thread
            .entry(thread_id.to_string())
            .or_default();
        let turn = Self::find_or_create_turn_mut(turns, Some(turn_id));

        if turn.items.iter().any(|item| item.kind == "user_message") {
            return;
        }

        turn.items.insert(
            0,
            ThreadItemView {
                id: format!("user-{turn_id}"),
                kind: "user_message".to_string(),
                text: Some(prompt.to_string()),
                command: None,
                status: None,
                output: None,
            },
        );
    }

    fn record_steered_user_message(
        &mut self,
        thread_id: &str,
        turn_id: &str,
        item: &ThreadItemView,
    ) {
        if thread_id.is_empty() {
            return;
        }
        let turns = self
            .turns_by_thread
            .entry(thread_id.to_string())
            .or_default();
        let turn = Self::find_or_create_turn_mut(turns, Some(turn_id));
        turn.items.push(item.clone());
    }

    fn upsert_item(turn: &mut ThreadTurn, item: &ThreadItemView) -> ThreadItemView {
        if item.kind == "user_message" {
            let synthetic_id = format!("user-{}", turn.id);
            if let Some(existing) = turn.items.iter_mut().find(|i| {
                i.id == item.id
                    || (i.id == synthetic_id && (i.text.is_none() || i.text == item.text))
                    || (i.id.starts_with("steer-") && i.text == item.text)
            }) {
                if !item.id.is_empty() {
                    existing.id = item.id.clone();
                }
                if item.text.as_deref().is_some_and(|t| !t.is_empty()) {
                    existing.text = item.text.clone();
                }
                if item.status.is_some() {
                    existing.status = item.status.clone();
                }
                return existing.clone();
            }
        }

        if let Some(existing) = turn.items.iter_mut().find(|i| i.id == item.id) {
            if !item.kind.is_empty() {
                existing.kind = item.kind.clone();
            }
            if item.text.as_deref().is_some_and(|t| !t.is_empty()) {
                existing.text = item.text.clone();
            }
            if item.command.is_some() {
                existing.command = item.command.clone();
            }
            if item.status.is_some() {
                existing.status = item.status.clone();
            }
            if item.output.is_some() {
                existing.output = item.output.clone();
            }
            existing.clone()
        } else {
            turn.items.push(item.clone());
            item.clone()
        }
    }

    fn record_notification(
        &mut self,
        turn_id: Option<&str>,
        parsed: &protocol::ParsedNotification,
    ) -> Option<PersistAction> {
        let thread_id = &parsed.thread_id;
        if thread_id.is_empty() {
            return None;
        }
        let turns = self.turns_by_thread.entry(thread_id.clone()).or_default();

        match &parsed.event {
            WorkstreamEvent::TurnStarted { turn_id, .. } => {
                let turn = Self::find_or_create_turn_mut(turns, Some(turn_id.as_str()));
                Some(PersistAction::TurnStarted {
                    turn_id: turn.id.clone(),
                    status: "running".to_string(),
                })
            }
            WorkstreamEvent::ItemStarted { item, .. }
            | WorkstreamEvent::ItemCompleted { item, .. } => {
                let turn = Self::find_or_create_turn_mut(turns, turn_id);
                let merged = Self::upsert_item(turn, item);
                Some(PersistAction::UpsertItem {
                    turn_id: turn.id.clone(),
                    turn_status: turn.status.clone(),
                    item: merged,
                })
            }
            WorkstreamEvent::MessageDelta { item_id, delta, .. } => {
                let turn = Self::find_or_create_turn_mut(turns, turn_id);
                if let Some(existing) = turn.items.iter_mut().find(|i| i.id == *item_id) {
                    existing
                        .text
                        .get_or_insert_with(String::new)
                        .push_str(delta);
                } else {
                    turn.items.push(ThreadItemView {
                        id: item_id.clone(),
                        kind: "agent_message".to_string(),
                        text: Some(delta.clone()),
                        command: None,
                        status: None,
                        output: None,
                    });
                }
                None
            }
            WorkstreamEvent::TurnCompleted { turn_id, .. } => {
                let turn = Self::find_or_create_turn_mut(turns, Some(turn_id.as_str()));
                turn.status = if parsed.turn_failed {
                    "failed".to_string()
                } else {
                    "completed".to_string()
                };
                Some(PersistAction::FlushTurn(turn.clone()))
            }
            WorkstreamEvent::TurnError { .. } if parsed.is_terminal_error => {
                let turn = Self::find_or_create_turn_mut(turns, turn_id);
                turn.status = "failed".to_string();
                Some(PersistAction::FlushTurn(turn.clone()))
            }
            _ => None,
        }
    }
}

enum PersistAction {
    TurnStarted {
        turn_id: String,
        status: String,
    },
    UpsertItem {
        turn_id: String,
        turn_status: String,
        item: ThreadItemView,
    },
    FlushTurn(ThreadTurn),
}

fn is_unsupported_protocol_error(msg: &str) -> bool {
    let lower = msg.to_ascii_lowercase();
    lower.contains("-32601")
        || lower.contains("not supported")
        || lower.contains("method not found")
}

fn is_thread_not_loaded_error(msg: &str) -> bool {
    let lower = msg.to_ascii_lowercase();
    lower.contains("thread not loaded")
        || lower.contains("thread is not loaded")
        || lower.contains("no rollout found")
}

fn is_no_active_turn_error(msg: &str) -> bool {
    let lower = msg.to_ascii_lowercase();
    lower.contains("no active turn")
        || lower.contains("turn not found")
        || lower.contains("turn is not active")
        || lower.contains("expected turn")
        || lower.contains("expectedturnid")
        || lower.contains("turn id mismatch")
        || lower.contains("mismatched turn")
        || lower.contains("different turn")
        || lower.contains("not in progress")
        || lower.contains("already completed")
        || is_thread_not_loaded_error(&lower)
}

struct PendingApproval {
    rpc_id: Value,
    kind: ApprovalKind,
    requested_permissions: Option<Value>,
}

struct WorkstreamSession {
    child: AsyncMutex<Child>,
    stdin: AsyncMutex<ChildStdin>,
    next_id: AtomicU64,
    pending_rpc: AsyncMutex<HashMap<u64, oneshot::Sender<Result<Value, String>>>>,
    pending_approvals: AsyncMutex<HashMap<String, PendingApproval>>,
    thread_agents: StdMutex<HashMap<String, String>>,
    loaded_threads: StdMutex<HashSet<String>>,
    active_turns: StdMutex<HashMap<String, String>>,
    reader_task: AsyncMutex<Option<JoinHandle<()>>>,
}

impl WorkstreamSession {
    async fn write_line(&self, payload: &Value) -> Result<(), RuntimeError> {
        let mut line = serde_json::to_string(payload)
            .map_err(|e| RuntimeError::ProtocolError(e.to_string()))?;
        line.push('\n');

        let mut stdin = self.stdin.lock().await;
        stdin
            .write_all(line.as_bytes())
            .await
            .map_err(|e| RuntimeError::ProcessFailed(format!("stdin write failed: {e}")))?;
        stdin
            .flush()
            .await
            .map_err(|e| RuntimeError::ProcessFailed(format!("stdin flush failed: {e}")))?;
        Ok(())
    }

    async fn send_request(&self, build: impl FnOnce(u64) -> Value) -> Result<Value, RuntimeError> {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let payload = build(id);

        let (tx, rx) = oneshot::channel();
        {
            let mut pending = self.pending_rpc.lock().await;
            pending.insert(id, tx);
        }

        if let Err(err) = self.write_line(&payload).await {
            let mut pending = self.pending_rpc.lock().await;
            pending.remove(&id);
            return Err(err);
        }

        match rx.await {
            Ok(Ok(val)) => Ok(val),
            Ok(Err(msg)) => Err(RuntimeError::ProtocolError(msg)),
            Err(_) => Err(RuntimeError::ProcessFailed(
                "codex app-server closed before responding".to_string(),
            )),
        }
    }

    async fn send_notification(&self, payload: &Value) -> Result<(), RuntimeError> {
        self.write_line(payload).await
    }

    fn register_thread(&self, thread_id: &str, agent_id: &str) {
        self.thread_agents
            .lock()
            .unwrap()
            .insert(thread_id.to_string(), agent_id.to_string());
        self.loaded_threads
            .lock()
            .unwrap()
            .insert(thread_id.to_string());
    }

    fn is_thread_loaded(&self, thread_id: &str) -> bool {
        self.loaded_threads.lock().unwrap().contains(thread_id)
    }

    fn set_active_turn(&self, thread_id: &str, turn_id: &str) {
        if thread_id.is_empty() || turn_id.is_empty() {
            return;
        }
        self.active_turns
            .lock()
            .unwrap()
            .insert(thread_id.to_string(), turn_id.to_string());
    }

    fn get_active_turn(&self, thread_id: &str) -> Option<String> {
        self.active_turns.lock().unwrap().get(thread_id).cloned()
    }

    fn clear_active_turn(&self, thread_id: &str) {
        self.active_turns.lock().unwrap().remove(thread_id);
    }
}

pub struct ProcessCodexRuntime {
    self_weak: Weak<Self>,
    db: Arc<StdMutex<Connection>>,
    tool_handler: Arc<dyn DynamicToolHandler>,
    sessions: Arc<AsyncMutex<HashMap<String, Arc<WorkstreamSession>>>>,
    channels: Arc<StdMutex<HashMap<String, broadcast::Sender<WorkstreamEvent>>>>,
    thread_histories: Arc<StdMutex<ThreadHistoryBuffer>>,
    models_cache: OnceCell<Vec<ModelOption>>,
}

impl ProcessCodexRuntime {
    pub fn new(
        db: Arc<StdMutex<Connection>>,
        tool_handler: Arc<dyn DynamicToolHandler>,
    ) -> Arc<Self> {
        Arc::new_cyclic(|self_weak| Self {
            self_weak: self_weak.clone(),
            db,
            tool_handler,
            sessions: Arc::new(AsyncMutex::new(HashMap::new())),
            channels: Arc::new(StdMutex::new(HashMap::new())),
            thread_histories: Arc::new(StdMutex::new(ThreadHistoryBuffer::default())),
            models_cache: OnceCell::new(),
        })
    }

    async fn fetch_models(&self) -> Result<Vec<ModelOption>, RuntimeError> {
        let existing_session = {
            let sessions = self.sessions.lock().await;
            sessions.values().next().cloned()
        };

        if let Some(session) = existing_session {
            let result = session
                .send_request(protocol::build_model_list_request)
                .await?;
            return Ok(protocol::parse_model_list_response(&result));
        }

        let mut cmd = Command::new("codex");
        cmd.arg("app-server")
            .arg("--listen")
            .arg("stdio://")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .kill_on_drop(true);

        let mut child = cmd
            .spawn()
            .map_err(|e| RuntimeError::ProcessFailed(format!("failed to spawn codex: {e}")))?;

        let mut stdin = child
            .stdin
            .take()
            .ok_or_else(|| RuntimeError::ProcessFailed("missing child stdin".to_string()))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| RuntimeError::ProcessFailed("missing child stdout".to_string()))?;
        let mut lines = BufReader::new(stdout).lines();

        let query_result: Result<Vec<ModelOption>, RuntimeError> = async {
            write_json_line(&mut stdin, &protocol::build_initialize_request(1)).await?;
            read_rpc_response(&mut lines, 1).await?;

            write_json_line(&mut stdin, &protocol::build_initialized_notification()).await?;
            write_json_line(&mut stdin, &protocol::build_model_list_request(2)).await?;
            let result = read_rpc_response(&mut lines, 2).await?;
            Ok(protocol::parse_model_list_response(&result))
        }
        .await;

        let _ = child.kill().await;
        let _ = child.wait().await;
        query_result
    }

    fn channel_for(&self, workstream_id: &str) -> broadcast::Sender<WorkstreamEvent> {
        let mut guard = self.channels.lock().unwrap();
        guard
            .entry(workstream_id.to_string())
            .or_insert_with(|| broadcast::channel(EVENT_CHANNEL_CAPACITY).0)
            .clone()
    }

    async fn get_or_spawn_session(
        &self,
        workstream_id: &str,
    ) -> Result<Arc<WorkstreamSession>, RuntimeError> {
        {
            let sessions = self.sessions.lock().await;
            if let Some(existing) = sessions.get(workstream_id) {
                return Ok(existing.clone());
            }
        }

        let mut cmd = Command::new("codex");
        cmd.arg("app-server")
            .arg("--listen")
            .arg("stdio://")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .kill_on_drop(true);

        let mut child = cmd
            .spawn()
            .map_err(|e| RuntimeError::ProcessFailed(format!("failed to spawn codex: {e}")))?;

        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| RuntimeError::ProcessFailed("missing child stdin".to_string()))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| RuntimeError::ProcessFailed("missing child stdout".to_string()))?;

        let session = Arc::new(WorkstreamSession {
            child: AsyncMutex::new(child),
            stdin: AsyncMutex::new(stdin),
            next_id: AtomicU64::new(1),
            pending_rpc: AsyncMutex::new(HashMap::new()),
            pending_approvals: AsyncMutex::new(HashMap::new()),
            thread_agents: StdMutex::new(HashMap::new()),
            loaded_threads: StdMutex::new(HashSet::new()),
            active_turns: StdMutex::new(HashMap::new()),
            reader_task: AsyncMutex::new(None),
        });

        let reader_handle = spawn_stdout_reader(
            workstream_id.to_string(),
            stdout,
            session.clone(),
            self.self_weak.clone(),
            self.tool_handler.clone(),
            self.db.clone(),
            self.sessions.clone(),
            self.thread_histories.clone(),
            self.channel_for(workstream_id),
        );
        *session.reader_task.lock().await = Some(reader_handle);

        // Perform JSON-RPC initialize / initialized handshake
        session
            .send_request(protocol::build_initialize_request)
            .await?;
        session
            .send_notification(&protocol::build_initialized_notification())
            .await?;

        let mut sessions = self.sessions.lock().await;
        sessions.insert(workstream_id.to_string(), session.clone());
        Ok(session)
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_stdout_reader(
    workstream_id: String,
    stdout: tokio::process::ChildStdout,
    session: Arc<WorkstreamSession>,
    runtime_weak: Weak<ProcessCodexRuntime>,
    tool_handler: Arc<dyn DynamicToolHandler>,
    db: Arc<StdMutex<Connection>>,
    sessions: Arc<AsyncMutex<HashMap<String, Arc<WorkstreamSession>>>>,
    thread_histories: Arc<StdMutex<ThreadHistoryBuffer>>,
    tx: broadcast::Sender<WorkstreamEvent>,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut lines = BufReader::new(stdout).lines();

        while let Ok(Some(line)) = lines.next_line().await {
            if line.trim().is_empty() {
                continue;
            }
            let Ok(msg) = serde_json::from_str::<Value>(&line) else {
                continue;
            };

            let has_id = msg.get("id").is_some();
            let method = msg.get("method").and_then(Value::as_str);

            match (has_id, method) {
                // JSON-RPC response to one of our requests
                (true, None) => {
                    if let Some(id_num) = msg.get("id").and_then(Value::as_u64) {
                        let waiter = {
                            let mut pending = session.pending_rpc.lock().await;
                            pending.remove(&id_num)
                        };
                        if let Some(waiter) = waiter {
                            if let Some(err) = msg.get("error") {
                                let err_msg = err
                                    .get("message")
                                    .and_then(Value::as_str)
                                    .unwrap_or("json-rpc error");
                                let formatted = match err.get("code").and_then(Value::as_i64) {
                                    Some(code) => format!("{code}: {err_msg}"),
                                    None => err_msg.to_string(),
                                };
                                let _ = waiter.send(Err(formatted));
                            } else {
                                let result = msg.get("result").cloned().unwrap_or(Value::Null);
                                let _ = waiter.send(Ok(result));
                            }
                        }
                    }
                }
                // JSON-RPC server request (e.g. approval request)
                (true, Some(method_name)) => {
                    let rpc_id = msg.get("id").cloned().unwrap_or(Value::Null);
                    let params = msg.get("params").cloned().unwrap_or(Value::Null);
                    if let Some(parsed) = protocol::parse_approval_request(method_name, &params) {
                        let request_id = protocol::request_id_to_string(&rpc_id);
                        let agent_id = resolve_agent_id(&session, &db, &parsed.thread_id);
                        {
                            let mut approvals = session.pending_approvals.lock().await;
                            approvals.insert(
                                request_id.clone(),
                                PendingApproval {
                                    rpc_id,
                                    kind: parsed.kind,
                                    requested_permissions: parsed.requested_permissions,
                                },
                            );
                        }
                        let _ = tx.send(WorkstreamEvent::ApprovalRequested {
                            workstream_id: workstream_id.clone(),
                            agent_id,
                            thread_id: parsed.thread_id,
                            request_id,
                            kind: parsed.kind,
                            title: parsed.title,
                            detail: parsed.detail,
                        });
                    } else if let Some(tool_call) =
                        protocol::parse_dynamic_tool_call(&workstream_id, method_name, &params)
                    {
                        // Handle item/tool/call in a separate task so we never deadlock the stdout reader
                        // while the tool handler issues thread/start or turn/start RPCs on this same session.
                        let session_clone = session.clone();
                        let runtime_weak = runtime_weak.clone();
                        let tool_handler = tool_handler.clone();
                        tokio::spawn(async move {
                            let response = match runtime_weak.upgrade() {
                                Some(runtime) => {
                                    tool_handler.handle(runtime.as_ref(), tool_call).await
                                }
                                None => DynamicToolCallResponse::err("codex runtime shutting down"),
                            };
                            let reply =
                                protocol::build_dynamic_tool_call_response(rpc_id, &response);
                            let _ = session_clone.write_line(&reply).await;
                        });
                    } else {
                        // Reply with method not found so codex does not hang on unsupported server requests
                        let err_reply = json!({
                            "jsonrpc": "2.0",
                            "id": rpc_id,
                            "error": {
                                "code": -32601,
                                "message": format!("unsupported server request: {method_name}")
                            }
                        });
                        let _ = session.write_line(&err_reply).await;
                    }
                }
                // JSON-RPC server notification
                (false, Some(method_name)) => {
                    let params = msg.get("params").cloned().unwrap_or(Value::Null);
                    let thread_id = params
                        .get("threadId")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    let agent_id = resolve_agent_id(&session, &db, thread_id);

                    if let Some(parsed) = protocol::parse_server_notification(
                        &workstream_id,
                        &agent_id,
                        method_name,
                        &params,
                    ) {
                        if let WorkstreamEvent::TurnStarted {
                            thread_id: ref ev_tid,
                            turn_id: ref ev_turn_id,
                            ..
                        } = parsed.event
                        {
                            session.set_active_turn(ev_tid, ev_turn_id);
                        }
                        if parsed.turn_completed || parsed.is_terminal_error {
                            session.clear_active_turn(&parsed.thread_id);
                        }

                        let turn_id = params.get("turnId").and_then(Value::as_str);
                        let persist_action = {
                            let mut histories = thread_histories.lock().unwrap();
                            histories.record_notification(turn_id, &parsed)
                        };
                        if !agent_id.is_empty()
                            && let Some(action) = persist_action
                        {
                            let now = shared::now_utc();
                            let conn = db.lock().unwrap();
                            match action {
                                PersistAction::TurnStarted { turn_id, status } => {
                                    let _ = agents_repo::upsert_turn(
                                        &conn,
                                        &turn_id,
                                        &agent_id,
                                        &parsed.thread_id,
                                        &status,
                                        &now,
                                    );
                                }
                                PersistAction::UpsertItem {
                                    turn_id,
                                    turn_status,
                                    item,
                                } => {
                                    let _ = agents_repo::upsert_turn(
                                        &conn,
                                        &turn_id,
                                        &agent_id,
                                        &parsed.thread_id,
                                        &turn_status,
                                        &now,
                                    );
                                    let _ = agents_repo::upsert_turn_item(
                                        &conn, &turn_id, &agent_id, &item, &now,
                                    );
                                }
                                PersistAction::FlushTurn(turn) => {
                                    let _ = agents_repo::upsert_turn(
                                        &conn,
                                        &turn.id,
                                        &agent_id,
                                        &parsed.thread_id,
                                        &turn.status,
                                        &now,
                                    );
                                    for item in &turn.items {
                                        let _ = agents_repo::upsert_turn_item(
                                            &conn, &turn.id, &agent_id, item, &now,
                                        );
                                    }
                                    let _ = agents_repo::update_turn_status(
                                        &conn,
                                        &turn.id,
                                        &turn.status,
                                        &now,
                                    );
                                }
                            }
                        }
                        if parsed.turn_completed || parsed.is_terminal_error {
                            let next_status = if parsed.turn_failed || parsed.is_terminal_error {
                                AgentStatus::Error
                            } else {
                                AgentStatus::Done
                            };
                            if !agent_id.is_empty() {
                                let now = shared::now_utc();
                                {
                                    let conn = db.lock().unwrap();
                                    let _ = agents_repo::update_status(
                                        &conn,
                                        &agent_id,
                                        next_status,
                                        &now,
                                    );
                                }
                                let _ = tx.send(WorkstreamEvent::AgentStatus {
                                    workstream_id: workstream_id.clone(),
                                    agent_id: agent_id.clone(),
                                    status: next_status,
                                });
                            }
                        }
                        let _ = tx.send(parsed.event);
                    }
                }
                (false, None) => {}
            }
        }

        // EOF: codex app-server exited. Fail pending RPCs and mark running agents as error.
        {
            let mut pending = session.pending_rpc.lock().await;
            for (_, waiter) in pending.drain() {
                let _ = waiter.send(Err("codex app-server exited".to_string()));
            }
        }
        {
            let mut guard = sessions.lock().await;
            guard.remove(&workstream_id);
        }

        let affected_agents = {
            let now = shared::now_utc();
            let conn = db.lock().unwrap();
            agents_repo::mark_running_as_error(&conn, &workstream_id, &now).unwrap_or_default()
        };
        for agent_id in affected_agents {
            let _ = tx.send(WorkstreamEvent::AgentStatus {
                workstream_id: workstream_id.clone(),
                agent_id,
                status: AgentStatus::Error,
            });
        }
    })
}

fn resolve_agent_id(
    session: &WorkstreamSession,
    db: &Arc<StdMutex<Connection>>,
    thread_id: &str,
) -> String {
    if thread_id.is_empty() {
        return String::new();
    }
    if let Some(cached) = session.thread_agents.lock().unwrap().get(thread_id) {
        return cached.clone();
    }
    let from_db = {
        let conn = db.lock().unwrap();
        agents_repo::find_by_thread_id(&conn, thread_id)
            .ok()
            .flatten()
            .map(|a| a.id)
    };
    if let Some(agent_id) = from_db {
        session
            .thread_agents
            .lock()
            .unwrap()
            .insert(thread_id.to_string(), agent_id.clone());
        return agent_id;
    }
    String::new()
}

async fn write_json_line(stdin: &mut ChildStdin, payload: &Value) -> Result<(), RuntimeError> {
    let mut line =
        serde_json::to_string(payload).map_err(|e| RuntimeError::ProtocolError(e.to_string()))?;
    line.push('\n');
    stdin
        .write_all(line.as_bytes())
        .await
        .map_err(|e| RuntimeError::ProcessFailed(format!("stdin write failed: {e}")))?;
    stdin
        .flush()
        .await
        .map_err(|e| RuntimeError::ProcessFailed(format!("stdin flush failed: {e}")))?;
    Ok(())
}

async fn read_rpc_response(
    lines: &mut tokio::io::Lines<BufReader<tokio::process::ChildStdout>>,
    expected_id: u64,
) -> Result<Value, RuntimeError> {
    while let Some(line) = lines
        .next_line()
        .await
        .map_err(|e| RuntimeError::ProcessFailed(format!("stdout read failed: {e}")))?
    {
        if line.trim().is_empty() {
            continue;
        }
        let Ok(msg) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if msg.get("id").and_then(Value::as_u64) != Some(expected_id) {
            continue;
        }
        if let Some(err) = msg.get("error") {
            let err_msg = err
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("json-rpc error");
            let formatted = match err.get("code").and_then(Value::as_i64) {
                Some(code) => format!("{code}: {err_msg}"),
                None => err_msg.to_string(),
            };
            return Err(RuntimeError::ProtocolError(formatted));
        }
        return Ok(msg.get("result").cloned().unwrap_or(Value::Null));
    }

    Err(RuntimeError::ProcessFailed(
        "codex app-server closed before responding".to_string(),
    ))
}

#[async_trait]
impl CodexRuntime for ProcessCodexRuntime {
    async fn list_models(&self) -> Result<Vec<ModelOption>, RuntimeError> {
        let models = self
            .models_cache
            .get_or_try_init(|| self.fetch_models())
            .await?;
        Ok(models.clone())
    }

    async fn start_thread(
        &self,
        workstream_id: &str,
        agent_id: &str,
        config: ThreadStartConfig,
    ) -> Result<String, RuntimeError> {
        let session = self.get_or_spawn_session(workstream_id).await?;
        let result = session
            .send_request(|id| protocol::build_thread_start_request(id, &config))
            .await?;

        let thread_id = result
            .get("thread")
            .and_then(|t| t.get("id"))
            .and_then(Value::as_str)
            .ok_or_else(|| {
                RuntimeError::ProtocolError("thread/start response missing thread.id".to_string())
            })?
            .to_string();

        session.register_thread(&thread_id, agent_id);
        Ok(thread_id)
    }

    async fn resume_thread(
        &self,
        workstream_id: &str,
        agent_id: &str,
        thread_id: &str,
        config: ThreadStartConfig,
    ) -> Result<String, RuntimeError> {
        let session = self.get_or_spawn_session(workstream_id).await?;
        let result = session
            .send_request(|id| protocol::build_thread_resume_request(id, thread_id, &config))
            .await?;

        let resolved_id = result
            .get("thread")
            .and_then(|t| t.get("id"))
            .and_then(Value::as_str)
            .unwrap_or(thread_id)
            .to_string();

        session.register_thread(&resolved_id, agent_id);
        Ok(resolved_id)
    }

    async fn read_thread(
        &self,
        workstream_id: &str,
        agent_id: &str,
        thread_id: &str,
    ) -> Result<ThreadHistory, RuntimeError> {
        let session = self.get_or_spawn_session(workstream_id).await?;
        match session
            .send_request(|id| protocol::build_thread_read_request(id, thread_id))
            .await
        {
            Ok(result) => {
                let mut history = protocol::parse_thread_read_response(agent_id, &result);
                if history.thread_id.is_none() {
                    history.thread_id = Some(thread_id.to_string());
                }
                if history.turns.is_empty() {
                    history.turns = self.thread_histories.lock().unwrap().turns_for(thread_id);
                }
                Ok(history)
            }
            Err(RuntimeError::ThreadNotLoaded) => {
                let turns = self.thread_histories.lock().unwrap().turns_for(thread_id);
                Ok(ThreadHistory {
                    agent_id: agent_id.to_string(),
                    thread_id: Some(thread_id.to_string()),
                    turns,
                })
            }
            Err(RuntimeError::ProtocolError(msg))
                if is_unsupported_protocol_error(&msg) || is_thread_not_loaded_error(&msg) =>
            {
                let turns = self.thread_histories.lock().unwrap().turns_for(thread_id);
                Ok(ThreadHistory {
                    agent_id: agent_id.to_string(),
                    thread_id: Some(thread_id.to_string()),
                    turns,
                })
            }
            Err(err) => Err(err),
        }
    }

    async fn start_turn(
        &self,
        workstream_id: &str,
        agent_id: &str,
        thread_id: &str,
        prompt: &str,
        options: TurnOptions,
    ) -> Result<String, RuntimeError> {
        let session = self.get_or_spawn_session(workstream_id).await?;
        if !session.is_thread_loaded(thread_id) {
            return Err(RuntimeError::ThreadNotLoaded);
        }
        session.register_thread(thread_id, agent_id);

        let result = session
            .send_request(|id| protocol::build_turn_start_request(id, thread_id, prompt, &options))
            .await?;

        let turn_id = result
            .get("turn")
            .and_then(|t| t.get("id"))
            .and_then(Value::as_str)
            .ok_or_else(|| {
                RuntimeError::ProtocolError("turn/start response missing turn.id".to_string())
            })?
            .to_string();

        session.set_active_turn(thread_id, &turn_id);

        self.thread_histories
            .lock()
            .unwrap()
            .record_user_prompt(thread_id, &turn_id, prompt);

        Ok(turn_id)
    }

    async fn steer_turn(
        &self,
        workstream_id: &str,
        agent_id: &str,
        thread_id: &str,
        prompt: &str,
    ) -> Result<String, RuntimeError> {
        let session = {
            let sessions = self.sessions.lock().await;
            sessions.get(workstream_id).cloned()
        }
        .ok_or(RuntimeError::NoActiveTurn)?;

        let expected_turn_id = session
            .get_active_turn(thread_id)
            .ok_or(RuntimeError::NoActiveTurn)?;

        let result = session
            .send_request(|id| {
                protocol::build_turn_steer_request(id, thread_id, &expected_turn_id, prompt)
            })
            .await
            .map_err(|err| match err {
                RuntimeError::ProtocolError(msg) if is_no_active_turn_error(&msg) => {
                    session.clear_active_turn(thread_id);
                    RuntimeError::NoActiveTurn
                }
                other => other,
            })?;

        let turn_id = result
            .get("turnId")
            .or_else(|| result.get("turn").and_then(|t| t.get("id")))
            .and_then(Value::as_str)
            .unwrap_or(&expected_turn_id)
            .to_string();

        let steer_item = ThreadItemView {
            id: format!("steer-{}", shared::new_id()),
            kind: "user_message".to_string(),
            text: Some(prompt.to_string()),
            command: None,
            status: Some("completed".to_string()),
            output: None,
        };

        self.thread_histories
            .lock()
            .unwrap()
            .record_steered_user_message(thread_id, &turn_id, &steer_item);

        {
            let now = shared::now_utc();
            let conn = self.db.lock().unwrap();
            let _ = agents_repo::upsert_turn_item(&conn, &turn_id, agent_id, &steer_item, &now);
        }

        self.publish_event(
            workstream_id,
            WorkstreamEvent::ItemCompleted {
                workstream_id: workstream_id.to_string(),
                agent_id: agent_id.to_string(),
                thread_id: thread_id.to_string(),
                item: steer_item,
            },
        );

        Ok(turn_id)
    }

    async fn interrupt_turn(
        &self,
        workstream_id: &str,
        thread_id: &str,
    ) -> Result<(), RuntimeError> {
        let session = {
            let sessions = self.sessions.lock().await;
            sessions.get(workstream_id).cloned()
        }
        .ok_or(RuntimeError::NoActiveTurn)?;

        let turn_id = session
            .get_active_turn(thread_id)
            .ok_or(RuntimeError::NoActiveTurn)?;

        session
            .send_request(|id| protocol::build_turn_interrupt_request(id, thread_id, &turn_id))
            .await
            .map_err(|err| match err {
                RuntimeError::ProtocolError(msg) if is_no_active_turn_error(&msg) => {
                    session.clear_active_turn(thread_id);
                    RuntimeError::NoActiveTurn
                }
                other => other,
            })?;

        Ok(())
    }

    async fn resolve_approval(
        &self,
        workstream_id: &str,
        request_id: &str,
        decision: ApprovalDecisionKind,
    ) -> Result<(), RuntimeError> {
        let session = {
            let sessions = self.sessions.lock().await;
            sessions.get(workstream_id).cloned()
        }
        .ok_or(RuntimeError::ApprovalNotFound)?;

        let pending = {
            let mut approvals = session.pending_approvals.lock().await;
            approvals.remove(request_id)
        }
        .ok_or(RuntimeError::ApprovalNotFound)?;

        let reply = protocol::build_approval_response(
            pending.rpc_id,
            pending.kind,
            decision,
            pending.requested_permissions,
        );
        session.write_line(&reply).await?;

        self.publish_event(
            workstream_id,
            WorkstreamEvent::ApprovalResolved {
                workstream_id: workstream_id.to_string(),
                request_id: request_id.to_string(),
                decision,
            },
        );

        Ok(())
    }

    fn subscribe(&self, workstream_id: &str) -> broadcast::Receiver<WorkstreamEvent> {
        self.channel_for(workstream_id).subscribe()
    }

    fn publish_event(&self, workstream_id: &str, event: WorkstreamEvent) {
        let _ = self.channel_for(workstream_id).send(event);
    }

    async fn shutdown_workstream(&self, workstream_id: &str) {
        let session = {
            let mut sessions = self.sessions.lock().await;
            sessions.remove(workstream_id)
        };

        if let Some(session) = session {
            if let Some(handle) = session.reader_task.lock().await.take() {
                handle.abort();
            }
            let mut child = session.child.lock().await;
            let _ = child.kill().await;
            let _ = child.wait().await;
        }
    }

    async fn shutdown_all(&self) {
        let drained: Vec<Arc<WorkstreamSession>> = {
            let mut sessions = self.sessions.lock().await;
            sessions.drain().map(|(_, s)| s).collect()
        };

        for session in drained {
            if let Some(handle) = session.reader_task.lock().await.take() {
                handle.abort();
            }
            let mut child = session.child.lock().await;
            let _ = child.kill().await;
            let _ = child.wait().await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_full_turn_lifecycle_in_memory() {
        let mut buffer = ThreadHistoryBuffer::default();
        buffer.record_user_prompt("thr_1", "turn_1", "List files");

        let started = protocol::parse_server_notification(
            "ws_1",
            "ag_1",
            "item/started",
            &json!({
                "threadId": "thr_1",
                "turnId": "turn_1",
                "item": {
                    "id": "cmd_1",
                    "type": "commandExecution",
                    "command": "ls",
                    "status": "inProgress"
                }
            }),
        )
        .unwrap();
        buffer.record_notification(Some("turn_1"), &started);

        let cmd_done = protocol::parse_server_notification(
            "ws_1",
            "ag_1",
            "item/completed",
            &json!({
                "threadId": "thr_1",
                "turnId": "turn_1",
                "item": {
                    "id": "cmd_1",
                    "type": "commandExecution",
                    "command": "ls",
                    "status": "completed",
                    "aggregatedOutput": "Cargo.toml\nsrc"
                }
            }),
        )
        .unwrap();
        buffer.record_notification(Some("turn_1"), &cmd_done);

        for chunk in ["Here are ", "the files."] {
            let delta = protocol::parse_server_notification(
                "ws_1",
                "ag_1",
                "item/agentMessage/delta",
                &json!({
                    "threadId": "thr_1",
                    "turnId": "turn_1",
                    "itemId": "msg_1",
                    "delta": chunk
                }),
            )
            .unwrap();
            buffer.record_notification(Some("turn_1"), &delta);
        }

        let msg_done = protocol::parse_server_notification(
            "ws_1",
            "ag_1",
            "item/completed",
            &json!({
                "threadId": "thr_1",
                "turnId": "turn_1",
                "item": {
                    "id": "msg_1",
                    "type": "agentMessage",
                    "text": "Here are the files."
                }
            }),
        )
        .unwrap();
        buffer.record_notification(Some("turn_1"), &msg_done);

        let turn_done = protocol::parse_server_notification(
            "ws_1",
            "ag_1",
            "turn/completed",
            &json!({
                "threadId": "thr_1",
                "turn": { "id": "turn_1", "status": "completed", "items": [] }
            }),
        )
        .unwrap();
        buffer.record_notification(Some("turn_1"), &turn_done);

        let turns = buffer.turns_for("thr_1");
        assert_eq!(turns.len(), 1);
        assert_eq!(turns[0].id, "turn_1");
        assert_eq!(turns[0].status, "completed");
        assert_eq!(turns[0].items.len(), 3);
        assert_eq!(turns[0].items[0].kind, "user_message");
        assert_eq!(turns[0].items[0].text.as_deref(), Some("List files"));
        assert_eq!(turns[0].items[1].kind, "command_execution");
        assert_eq!(turns[0].items[1].status.as_deref(), Some("completed"));
        assert_eq!(turns[0].items[1].output.as_deref(), Some("Cargo.toml\nsrc"));
        assert_eq!(turns[0].items[2].kind, "agent_message");
        assert_eq!(
            turns[0].items[2].text.as_deref(),
            Some("Here are the files.")
        );
    }

    #[test]
    fn deduplicates_user_message_when_codex_also_emits_item() {
        let mut buffer = ThreadHistoryBuffer::default();
        buffer.record_user_prompt("thr_1", "turn_1", "Hello");

        let user_item = protocol::parse_server_notification(
            "ws_1",
            "ag_1",
            "item/completed",
            &json!({
                "threadId": "thr_1",
                "turnId": "turn_1",
                "item": {
                    "id": "item_real_user",
                    "type": "userMessage",
                    "content": [{ "type": "text", "text": "Hello" }]
                }
            }),
        )
        .unwrap();
        buffer.record_notification(Some("turn_1"), &user_item);

        let turns = buffer.turns_for("thr_1");
        assert_eq!(turns[0].items.len(), 1);
        assert_eq!(turns[0].items[0].id, "item_real_user");
        assert_eq!(turns[0].items[0].text.as_deref(), Some("Hello"));
    }

    #[test]
    fn marks_turn_failed_only_on_terminal_error() {
        let mut buffer = ThreadHistoryBuffer::default();
        buffer.record_user_prompt("thr_1", "turn_1", "Do work");

        let retryable = protocol::parse_server_notification(
            "ws_1",
            "ag_1",
            "error",
            &json!({
                "threadId": "thr_1",
                "turnId": "turn_1",
                "willRetry": true,
                "error": { "message": "transient rate limit" }
            }),
        )
        .unwrap();
        buffer.record_notification(Some("turn_1"), &retryable);
        assert_eq!(buffer.turns_for("thr_1")[0].status, "inProgress");

        let terminal = protocol::parse_server_notification(
            "ws_1",
            "ag_1",
            "error",
            &json!({
                "threadId": "thr_1",
                "turnId": "turn_1",
                "willRetry": false,
                "error": { "message": "fatal failure" }
            }),
        )
        .unwrap();
        buffer.record_notification(Some("turn_1"), &terminal);
        assert_eq!(buffer.turns_for("thr_1")[0].status, "failed");
    }

    #[test]
    fn detects_unsupported_protocol_errors() {
        assert!(is_unsupported_protocol_error(
            "-32601: list_turns is not supported yet"
        ));
        assert!(is_unsupported_protocol_error(
            "list_turns is not supported yet"
        ));
        assert!(is_unsupported_protocol_error("Method not found"));
        assert!(!is_unsupported_protocol_error("thread not found"));
    }

    #[test]
    fn detects_thread_not_loaded_errors() {
        assert!(is_thread_not_loaded_error("thread not loaded"));
        assert!(is_thread_not_loaded_error(
            "-32000: Thread Not Loaded: thr_1"
        ));
        assert!(is_thread_not_loaded_error(
            "thread is not loaded in active runtime"
        ));
        assert!(is_thread_not_loaded_error(
            "no rollout found for thread thr_1"
        ));
        assert!(!is_thread_not_loaded_error("permission denied"));
    }

    #[test]
    fn detects_no_active_turn_errors() {
        assert!(is_no_active_turn_error("no active turn for thread"));
        assert!(is_no_active_turn_error("expectedTurnId mismatch"));
        assert!(is_no_active_turn_error("turn is not active"));
        assert!(is_no_active_turn_error("turn already completed"));
        assert!(is_no_active_turn_error("thread not loaded"));
        assert!(!is_no_active_turn_error("internal database error"));
    }
}
