use super::CodexRuntime;
use super::types::{
    ApprovalDecisionKind, ApprovalKind, ModelOption, RuntimeError, ThreadHistory, ThreadItemView,
    ThreadStartConfig, ThreadTurn, TurnOptions, WorkstreamEvent,
};
use async_trait::async_trait;
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::sync::broadcast;

const EVENT_CHANNEL_CAPACITY: usize = 256;

pub struct MockApprovalRequest<'a> {
    pub workstream_id: &'a str,
    pub agent_id: &'a str,
    pub thread_id: &'a str,
    pub request_id: &'a str,
    pub kind: ApprovalKind,
    pub title: &'a str,
    pub detail: &'a str,
}

#[derive(Debug, Clone)]
pub struct RecordedThreadStart {
    pub workstream_id: String,
    pub agent_id: String,
    pub thread_id: String,
    pub config: ThreadStartConfig,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedTurnStart {
    pub workstream_id: String,
    pub agent_id: String,
    pub thread_id: String,
    pub prompt: String,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub autonomy: Option<crate::agents::model::AutonomyLevel>,
    pub writable_roots: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedTurnSteer {
    pub workstream_id: String,
    pub agent_id: String,
    pub thread_id: String,
    pub turn_id: String,
    pub prompt: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedTurnInterrupt {
    pub workstream_id: String,
    pub thread_id: String,
    pub turn_id: String,
}

#[derive(Default)]
struct MockState {
    threads: HashMap<String, Vec<ThreadTurn>>,
    loaded_threads: HashSet<String>,
    active_turns: HashMap<String, String>,
    pending_approvals: HashMap<(String, String), ApprovalKind>,
    resolved_approvals: Vec<(String, String, ApprovalDecisionKind)>,
    started_threads: Vec<RecordedThreadStart>,
    started_turns: Vec<RecordedTurnStart>,
    steered_turns: Vec<RecordedTurnSteer>,
    interrupted_turns: Vec<RecordedTurnInterrupt>,
    resumed_threads: Vec<String>,
    resume_failures: HashMap<String, RuntimeError>,
    fail_read_when_unloaded: bool,
    shutdown_workstreams: Vec<String>,
    channels: HashMap<String, broadcast::Sender<WorkstreamEvent>>,
}

/// Deterministic offline CodexRuntime for fast unit and integration tests.
pub struct MockCodexRuntime {
    state: Mutex<MockState>,
    seq: AtomicU64,
}

impl MockCodexRuntime {
    pub fn shutdown_workstreams(&self) -> Vec<String> {
        self.state.lock().unwrap().shutdown_workstreams.clone()
    }

    pub fn new() -> Self {
        Self {
            state: Mutex::new(MockState::default()),
            seq: AtomicU64::new(1),
        }
    }

    fn next_seq(&self) -> u64 {
        self.seq.fetch_add(1, Ordering::SeqCst)
    }

    fn channel_for(
        state: &mut MockState,
        workstream_id: &str,
    ) -> broadcast::Sender<WorkstreamEvent> {
        state
            .channels
            .entry(workstream_id.to_string())
            .or_insert_with(|| broadcast::channel(EVENT_CHANNEL_CAPACITY).0)
            .clone()
    }

    /// Simulate unloading threads (e.g., server restart) to test lazy `thread/resume`.
    pub fn unload_all_threads(&self) {
        let mut state = self.state.lock().unwrap();
        state.loaded_threads.clear();
        state.active_turns.clear();
    }

    /// Simulate a full server restart: clear both loaded threads and in-memory turn history.
    pub fn reset_for_restart(&self) {
        let mut state = self.state.lock().unwrap();
        state.loaded_threads.clear();
        state.active_turns.clear();
        state.threads.clear();
    }

    /// Clear the active turn for a thread so `steer_turn` returns `NoActiveTurn`.
    pub fn clear_active_turn(&self, thread_id: &str) {
        self.state.lock().unwrap().active_turns.remove(thread_id);
    }

    /// Force `resume_thread` for a specific `thread_id` to fail with `err`.
    pub fn fail_resume_for(&self, thread_id: &str, err: RuntimeError) {
        self.state
            .lock()
            .unwrap()
            .resume_failures
            .insert(thread_id.to_string(), err);
    }

    /// Force `read_thread` to return `RuntimeError::ThreadNotLoaded` when a thread is not loaded.
    pub fn set_fail_read_when_unloaded(&self, enabled: bool) {
        self.state.lock().unwrap().fail_read_when_unloaded = enabled;
    }

    /// Register a pending approval and broadcast `approval.requested`.
    pub fn push_pending_approval(&self, req: MockApprovalRequest<'_>) {
        let tx = {
            let mut state = self.state.lock().unwrap();
            state.pending_approvals.insert(
                (req.workstream_id.to_string(), req.request_id.to_string()),
                req.kind,
            );
            Self::channel_for(&mut state, req.workstream_id)
        };

        let _ = tx.send(WorkstreamEvent::ApprovalRequested {
            workstream_id: req.workstream_id.to_string(),
            agent_id: req.agent_id.to_string(),
            thread_id: req.thread_id.to_string(),
            request_id: req.request_id.to_string(),
            kind: req.kind,
            title: req.title.to_string(),
            detail: req.detail.to_string(),
        });
    }

    pub fn recorded_thread_starts(&self) -> Vec<RecordedThreadStart> {
        self.state.lock().unwrap().started_threads.clone()
    }

    pub fn recorded_turn_starts(&self) -> Vec<RecordedTurnStart> {
        self.state.lock().unwrap().started_turns.clone()
    }

    pub fn recorded_turn_steers(&self) -> Vec<RecordedTurnSteer> {
        self.state.lock().unwrap().steered_turns.clone()
    }

    pub fn recorded_turn_interrupts(&self) -> Vec<RecordedTurnInterrupt> {
        self.state.lock().unwrap().interrupted_turns.clone()
    }

    pub fn resumed_threads(&self) -> Vec<String> {
        self.state.lock().unwrap().resumed_threads.clone()
    }

    pub fn resolved_approvals(&self) -> Vec<(String, String, ApprovalDecisionKind)> {
        self.state.lock().unwrap().resolved_approvals.clone()
    }
}

impl Default for MockCodexRuntime {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl CodexRuntime for MockCodexRuntime {
    async fn list_models(&self) -> Result<Vec<ModelOption>, RuntimeError> {
        Ok(vec![
            ModelOption {
                id: "gpt-6.2-sol".to_string(),
                display_name: "GPT-6.2-Sol".to_string(),
                is_default: true,
                supported_reasoning_efforts: vec![
                    "low".to_string(),
                    "medium".to_string(),
                    "high".to_string(),
                    "xhigh".to_string(),
                    "max".to_string(),
                ],
            },
            ModelOption {
                id: "gpt-6.2-astra".to_string(),
                display_name: "GPT-6.2-Astra".to_string(),
                is_default: false,
                supported_reasoning_efforts: vec![
                    "low".to_string(),
                    "medium".to_string(),
                    "high".to_string(),
                    "xhigh".to_string(),
                    "max".to_string(),
                ],
            },
            ModelOption {
                id: "gpt-5.3-codex".to_string(),
                display_name: "GPT-5.3-Codex".to_string(),
                is_default: false,
                supported_reasoning_efforts: vec![
                    "low".to_string(),
                    "medium".to_string(),
                    "high".to_string(),
                ],
            },
        ])
    }

    async fn start_thread(
        &self,
        workstream_id: &str,
        agent_id: &str,
        config: ThreadStartConfig,
    ) -> Result<String, RuntimeError> {
        let thread_id = format!("thr_mock_{}", self.next_seq());
        let mut state = self.state.lock().unwrap();
        state.threads.insert(thread_id.clone(), Vec::new());
        state.loaded_threads.insert(thread_id.clone());
        state.started_threads.push(RecordedThreadStart {
            workstream_id: workstream_id.to_string(),
            agent_id: agent_id.to_string(),
            thread_id: thread_id.clone(),
            config,
        });
        Ok(thread_id)
    }

    async fn resume_thread(
        &self,
        _workstream_id: &str,
        _agent_id: &str,
        thread_id: &str,
        _config: ThreadStartConfig,
    ) -> Result<String, RuntimeError> {
        let mut state = self.state.lock().unwrap();
        if let Some(err) = state.resume_failures.get(thread_id).cloned() {
            return Err(err);
        }
        state.loaded_threads.insert(thread_id.to_string());
        state.resumed_threads.push(thread_id.to_string());
        Ok(thread_id.to_string())
    }

    async fn read_thread(
        &self,
        _workstream_id: &str,
        agent_id: &str,
        thread_id: &str,
    ) -> Result<ThreadHistory, RuntimeError> {
        let state = self.state.lock().unwrap();
        if state.fail_read_when_unloaded && !state.loaded_threads.contains(thread_id) {
            return Err(RuntimeError::ThreadNotLoaded);
        }
        let turns = state.threads.get(thread_id).cloned().unwrap_or_default();
        Ok(ThreadHistory {
            agent_id: agent_id.to_string(),
            thread_id: Some(thread_id.to_string()),
            turns,
        })
    }

    async fn start_turn(
        &self,
        workstream_id: &str,
        agent_id: &str,
        thread_id: &str,
        prompt: &str,
        options: TurnOptions,
    ) -> Result<String, RuntimeError> {
        let turn_id = format!("turn_mock_{}", self.next_seq());
        let user_item_id = format!("item_user_{}", self.next_seq());
        let agent_item_id = format!("item_agent_{}", self.next_seq());

        let tx = {
            let mut state = self.state.lock().unwrap();
            if !state.loaded_threads.contains(thread_id) {
                return Err(RuntimeError::ThreadNotLoaded);
            }

            state.started_turns.push(RecordedTurnStart {
                workstream_id: workstream_id.to_string(),
                agent_id: agent_id.to_string(),
                thread_id: thread_id.to_string(),
                prompt: prompt.to_string(),
                model: options.model,
                effort: options.effort,
                autonomy: options.autonomy,
                writable_roots: options.writable_roots,
            });

            let reply = format!("Mock reply to: {prompt}");
            let turn = ThreadTurn {
                id: turn_id.clone(),
                status: "completed".to_string(),
                items: vec![
                    ThreadItemView {
                        id: user_item_id.clone(),
                        kind: "user_message".to_string(),
                        text: Some(prompt.to_string()),
                        command: None,
                        status: None,
                        output: None,
                    },
                    ThreadItemView {
                        id: agent_item_id.clone(),
                        kind: "agent_message".to_string(),
                        text: Some(reply.clone()),
                        command: None,
                        status: None,
                        output: None,
                    },
                ],
            };
            state
                .active_turns
                .insert(thread_id.to_string(), turn_id.clone());
            state
                .threads
                .entry(thread_id.to_string())
                .or_default()
                .push(turn);
            Self::channel_for(&mut state, workstream_id)
        };

        let _ = tx.send(WorkstreamEvent::TurnStarted {
            workstream_id: workstream_id.to_string(),
            agent_id: agent_id.to_string(),
            thread_id: thread_id.to_string(),
            turn_id: turn_id.clone(),
        });
        let _ = tx.send(WorkstreamEvent::MessageDelta {
            workstream_id: workstream_id.to_string(),
            agent_id: agent_id.to_string(),
            thread_id: thread_id.to_string(),
            item_id: agent_item_id,
            delta: format!("Mock reply to: {prompt}"),
        });

        Ok(turn_id)
    }

    async fn steer_turn(
        &self,
        workstream_id: &str,
        agent_id: &str,
        thread_id: &str,
        prompt: &str,
    ) -> Result<String, RuntimeError> {
        let steer_item_id = format!("steer-{}", self.next_seq());
        let (turn_id, steer_item, tx) = {
            let mut state = self.state.lock().unwrap();
            let Some(turn_id) = state.active_turns.get(thread_id).cloned() else {
                return Err(RuntimeError::NoActiveTurn);
            };
            state.steered_turns.push(RecordedTurnSteer {
                workstream_id: workstream_id.to_string(),
                agent_id: agent_id.to_string(),
                thread_id: thread_id.to_string(),
                turn_id: turn_id.clone(),
                prompt: prompt.to_string(),
            });
            let steer_item = ThreadItemView {
                id: steer_item_id,
                kind: "user_message".to_string(),
                text: Some(prompt.to_string()),
                command: None,
                status: Some("completed".to_string()),
                output: None,
            };
            if let Some(turns) = state.threads.get_mut(thread_id)
                && let Some(turn) = turns.iter_mut().find(|t| t.id == turn_id)
            {
                turn.items.push(steer_item.clone());
            }
            let tx = Self::channel_for(&mut state, workstream_id);
            (turn_id, steer_item, tx)
        };

        let _ = tx.send(WorkstreamEvent::ItemCompleted {
            workstream_id: workstream_id.to_string(),
            agent_id: agent_id.to_string(),
            thread_id: thread_id.to_string(),
            item: steer_item,
        });

        Ok(turn_id)
    }

    async fn interrupt_turn(
        &self,
        workstream_id: &str,
        thread_id: &str,
    ) -> Result<(), RuntimeError> {
        let mut state = self.state.lock().unwrap();
        let Some(turn_id) = state.active_turns.remove(thread_id) else {
            return Err(RuntimeError::NoActiveTurn);
        };
        state.interrupted_turns.push(RecordedTurnInterrupt {
            workstream_id: workstream_id.to_string(),
            thread_id: thread_id.to_string(),
            turn_id,
        });
        Ok(())
    }

    async fn resolve_approval(
        &self,
        workstream_id: &str,
        request_id: &str,
        decision: ApprovalDecisionKind,
    ) -> Result<(), RuntimeError> {
        let tx = {
            let mut state = self.state.lock().unwrap();
            let key = (workstream_id.to_string(), request_id.to_string());
            if state.pending_approvals.remove(&key).is_none() {
                return Err(RuntimeError::ApprovalNotFound);
            }
            state.resolved_approvals.push((
                workstream_id.to_string(),
                request_id.to_string(),
                decision,
            ));
            Self::channel_for(&mut state, workstream_id)
        };

        let _ = tx.send(WorkstreamEvent::ApprovalResolved {
            workstream_id: workstream_id.to_string(),
            request_id: request_id.to_string(),
            decision,
        });

        Ok(())
    }

    fn subscribe(&self, workstream_id: &str) -> broadcast::Receiver<WorkstreamEvent> {
        let mut state = self.state.lock().unwrap();
        Self::channel_for(&mut state, workstream_id).subscribe()
    }

    fn publish_event(&self, workstream_id: &str, event: WorkstreamEvent) {
        let mut state = self.state.lock().unwrap();
        let _ = Self::channel_for(&mut state, workstream_id).send(event);
    }

    async fn shutdown_workstream(&self, workstream_id: &str) {
        let mut state = self.state.lock().unwrap();
        state.shutdown_workstreams.push(workstream_id.to_string());
        let to_remove: Vec<String> = state
            .started_threads
            .iter()
            .filter(|t| t.workstream_id == workstream_id)
            .map(|t| t.thread_id.clone())
            .collect();
        for tid in to_remove {
            state.loaded_threads.remove(&tid);
            state.active_turns.remove(&tid);
        }
    }

    async fn shutdown_all(&self) {
        let mut state = self.state.lock().unwrap();
        state.loaded_threads.clear();
        state.active_turns.clear();
    }
}
