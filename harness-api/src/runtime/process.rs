use super::CodexRuntime;
use super::protocol;
use super::types::{
    ApprovalDecisionKind, ApprovalKind, RuntimeError, ThreadHistory, ThreadStartConfig,
    WorkstreamEvent,
};
use crate::agents::{model::AgentStatus, repo as agents_repo};
use crate::shared;
use async_trait::async_trait;
use rusqlite::Connection;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::{Mutex as AsyncMutex, broadcast, oneshot};
use tokio::task::JoinHandle;

const EVENT_CHANNEL_CAPACITY: usize = 256;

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
}

pub struct ProcessCodexRuntime {
    db: Arc<StdMutex<Connection>>,
    api_base_url: String,
    mcp_bin_path: Option<PathBuf>,
    sessions: Arc<AsyncMutex<HashMap<String, Arc<WorkstreamSession>>>>,
    channels: Arc<StdMutex<HashMap<String, broadcast::Sender<WorkstreamEvent>>>>,
}

impl ProcessCodexRuntime {
    pub fn new(db: Arc<StdMutex<Connection>>, api_base_url: String) -> Self {
        let mcp_bin_path = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|dir| dir.join("harness-mcp")))
            .filter(|p| p.is_file());

        Self {
            db,
            api_base_url,
            mcp_bin_path,
            sessions: Arc::new(AsyncMutex::new(HashMap::new())),
            channels: Arc::new(StdMutex::new(HashMap::new())),
        }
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
        cmd.arg("app-server").arg("--listen").arg("stdio://");

        if let Some(mcp_path) = &self.mcp_bin_path {
            let cmd_toml =
                serde_json::to_string(&mcp_path.to_string_lossy().to_string()).unwrap_or_default();
            let args_toml = serde_json::to_string(&[
                "--workstream-id",
                workstream_id,
                "--api-url",
                &self.api_base_url,
            ])
            .unwrap_or_default();
            cmd.arg("-c")
                .arg(format!("mcp_servers.harness.command={cmd_toml}"))
                .arg("-c")
                .arg(format!("mcp_servers.harness.args={args_toml}"));
        }

        cmd.stdin(Stdio::piped())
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
            reader_task: AsyncMutex::new(None),
        });

        let reader_handle = spawn_stdout_reader(
            workstream_id.to_string(),
            stdout,
            session.clone(),
            self.db.clone(),
            self.sessions.clone(),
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

fn spawn_stdout_reader(
    workstream_id: String,
    stdout: tokio::process::ChildStdout,
    session: Arc<WorkstreamSession>,
    db: Arc<StdMutex<Connection>>,
    sessions: Arc<AsyncMutex<HashMap<String, Arc<WorkstreamSession>>>>,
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
                                    .unwrap_or("json-rpc error")
                                    .to_string();
                                let _ = waiter.send(Err(err_msg));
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

#[async_trait]
impl CodexRuntime for ProcessCodexRuntime {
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
        let result = session
            .send_request(|id| protocol::build_thread_read_request(id, thread_id))
            .await?;
        Ok(protocol::parse_thread_read_response(agent_id, &result))
    }

    async fn start_turn(
        &self,
        workstream_id: &str,
        agent_id: &str,
        thread_id: &str,
        prompt: &str,
    ) -> Result<String, RuntimeError> {
        let session = self.get_or_spawn_session(workstream_id).await?;
        if !session.is_thread_loaded(thread_id) {
            return Err(RuntimeError::ThreadNotLoaded);
        }
        session.register_thread(thread_id, agent_id);

        let result = session
            .send_request(|id| protocol::build_turn_start_request(id, thread_id, prompt))
            .await?;

        let turn_id = result
            .get("turn")
            .and_then(|t| t.get("id"))
            .and_then(Value::as_str)
            .ok_or_else(|| {
                RuntimeError::ProtocolError("turn/start response missing turn.id".to_string())
            })?
            .to_string();

        Ok(turn_id)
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
