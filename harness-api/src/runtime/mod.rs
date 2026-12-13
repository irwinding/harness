pub mod mock;
pub mod process;
pub mod protocol;
pub mod types;

use async_trait::async_trait;
use tokio::sync::broadcast;

pub use mock::{MockApprovalRequest, MockCodexRuntime};
pub use process::ProcessCodexRuntime;
pub use types::{
    ApprovalDecisionKind, ApprovalKind, DynamicToolCallRequest, DynamicToolCallResponse,
    DynamicToolSpec, ModelOption, RuntimeError, SandboxMode, ThreadHistory, ThreadItemView,
    ThreadStartConfig, ThreadTurn, TurnOptions, WorkstreamEvent, sandbox_from_permissions,
};

#[async_trait]
pub trait DynamicToolHandler: Send + Sync {
    async fn handle(
        &self,
        runtime: &dyn CodexRuntime,
        request: DynamicToolCallRequest,
    ) -> DynamicToolCallResponse;
}

#[async_trait]
pub trait CodexRuntime: Send + Sync {
    async fn list_models(&self) -> Result<Vec<ModelOption>, RuntimeError>;

    async fn start_thread(
        &self,
        workstream_id: &str,
        agent_id: &str,
        config: ThreadStartConfig,
    ) -> Result<String, RuntimeError>;

    async fn resume_thread(
        &self,
        workstream_id: &str,
        agent_id: &str,
        thread_id: &str,
        config: ThreadStartConfig,
    ) -> Result<String, RuntimeError>;

    async fn read_thread(
        &self,
        workstream_id: &str,
        agent_id: &str,
        thread_id: &str,
    ) -> Result<ThreadHistory, RuntimeError>;

    async fn start_turn(
        &self,
        workstream_id: &str,
        agent_id: &str,
        thread_id: &str,
        prompt: &str,
        options: TurnOptions,
    ) -> Result<String, RuntimeError>;

    async fn steer_turn(
        &self,
        workstream_id: &str,
        agent_id: &str,
        thread_id: &str,
        prompt: &str,
    ) -> Result<String, RuntimeError>;

    async fn interrupt_turn(
        &self,
        workstream_id: &str,
        thread_id: &str,
    ) -> Result<(), RuntimeError>;

    async fn resolve_approval(
        &self,
        workstream_id: &str,
        request_id: &str,
        decision: ApprovalDecisionKind,
    ) -> Result<(), RuntimeError>;

    fn subscribe(&self, workstream_id: &str) -> broadcast::Receiver<WorkstreamEvent>;

    fn publish_event(&self, workstream_id: &str, event: WorkstreamEvent);

    async fn shutdown_workstream(&self, workstream_id: &str);

    async fn shutdown_all(&self);
}
