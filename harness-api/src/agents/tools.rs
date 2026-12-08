use super::model::{AgentError, AgentName, PromptText};
use super::repo;
use super::service;
use crate::runtime::{
    CodexRuntime, DynamicToolCallRequest, DynamicToolCallResponse, DynamicToolHandler,
    DynamicToolSpec, ModelOption,
};
use async_trait::async_trait;
use rusqlite::Connection;
use serde::Deserialize;
use std::sync::{Arc, Mutex};

#[derive(Debug, Deserialize)]
pub struct SpawnWorkerToolArgs {
    pub name: String,
    pub prompt: String,
    pub model: Option<String>,
    pub effort: Option<String>,
}

pub fn spawn_worker_tool_spec(models: &[ModelOption]) -> DynamicToolSpec {
    let model_property = if models.is_empty() {
        serde_json::json!({
            "type": "string",
            "description": "Optional model ID to use based on task complexity."
        })
    } else {
        let model_ids: Vec<&str> = models.iter().map(|m| m.id.as_str()).collect();
        let summaries: Vec<String> = models
            .iter()
            .map(|m| {
                let default_prefix = if m.is_default { "default; " } else { "" };
                let efforts = if m.supported_reasoning_efforts.is_empty() {
                    "default".to_string()
                } else {
                    m.supported_reasoning_efforts.join(", ")
                };
                format!("{} ({}efforts: {})", m.id, default_prefix, efforts)
            })
            .collect();
        serde_json::json!({
            "type": "string",
            "enum": model_ids,
            "description": format!(
                "Optional model ID based on task complexity. Available models: {}.",
                summaries.join("; ")
            )
        })
    };

    DynamicToolSpec::function(
        "spawn_worker",
        "Spawn a read-only worker agent in the current workstream to run a focused sub-task in parallel. \
         Route model and reasoning effort by complexity: \
         quick lookups/searches/simple checks -> faster/lighter model + low or medium effort; \
         standard scoped implementation or analysis -> default/mid model + medium or high effort; \
         complex debugging/multi-file reasoning/architecture -> strongest model + high or xhigh effort.",
        serde_json::json!({
            "type": "object",
            "properties": {
                "name": {
                    "type": "string",
                    "description": "Short descriptive name for the worker"
                },
                "prompt": {
                    "type": "string",
                    "description": "Focused task prompt for the worker to execute"
                },
                "model": model_property,
                "effort": {
                    "type": "string",
                    "description": "Optional reasoning effort level supported by the chosen model (e.g. low, medium, high, xhigh)"
                }
            },
            "required": ["name", "prompt"]
        }),
    )
}

pub struct SpawnWorkerToolHandler {
    db: Arc<Mutex<Connection>>,
}

impl SpawnWorkerToolHandler {
    pub fn new(db: Arc<Mutex<Connection>>) -> Self {
        Self { db }
    }
}

#[async_trait]
impl DynamicToolHandler for SpawnWorkerToolHandler {
    async fn handle(
        &self,
        runtime: &dyn CodexRuntime,
        request: DynamicToolCallRequest,
    ) -> DynamicToolCallResponse {
        handle_dynamic_tool_call(&self.db, runtime, request).await
    }
}

pub async fn handle_dynamic_tool_call(
    db: &Arc<Mutex<Connection>>,
    runtime: &dyn CodexRuntime,
    request: DynamicToolCallRequest,
) -> DynamicToolCallResponse {
    if request.tool != "spawn_worker" {
        return DynamicToolCallResponse::err(format!("unknown tool: {}", request.tool));
    }

    // Defense-in-depth: if the calling thread resolves to an agent in DB, verify worker:spawn RBAC.
    let caller_denied = {
        let conn = db.lock().unwrap();
        match repo::find_by_thread_id(&conn, &request.thread_id) {
            Ok(Some(caller)) => {
                !repo::has_permission(&conn, &caller.id, "worker:spawn").unwrap_or(false)
            }
            _ => false,
        }
    };
    if caller_denied {
        return DynamicToolCallResponse::err("caller lacks worker:spawn permission");
    }

    let args: SpawnWorkerToolArgs = match serde_json::from_value(request.arguments) {
        Ok(parsed) => parsed,
        Err(err) => {
            return DynamicToolCallResponse::err(format!("invalid spawn_worker arguments: {err}"));
        }
    };

    let name = match AgentName::parse(args.name) {
        Ok(valid) => valid,
        Err(_) => return DynamicToolCallResponse::err("worker name cannot be empty"),
    };
    let prompt = match PromptText::parse(args.prompt) {
        Ok(valid) => valid,
        Err(_) => return DynamicToolCallResponse::err("worker prompt cannot be empty"),
    };

    match service::spawn_worker_with_runtime(
        db,
        runtime,
        &request.workstream_id,
        name,
        Some(prompt),
        args.model,
        args.effort,
    )
    .await
    {
        Ok(spawned) => {
            let result = spawned.into_tool_result();
            match serde_json::to_string(&result) {
                Ok(text) => DynamicToolCallResponse::ok(text),
                Err(err) => DynamicToolCallResponse::err(format!(
                    "failed to serialize spawn_worker result: {err}"
                )),
            }
        }
        Err(AgentError::WorkstreamNotFound) => DynamicToolCallResponse::err("workstream not found"),
        Err(AgentError::Forbidden) => {
            DynamicToolCallResponse::err("orchestrator lacks worker:spawn permission")
        }
        Err(AgentError::Internal(msg)) => DynamicToolCallResponse::err(msg),
        Err(other) => DynamicToolCallResponse::err(format!("spawn_worker failed: {other:?}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_spawn_worker_tool_spec_without_models() {
        let spec = spawn_worker_tool_spec(&[]);
        assert_eq!(spec.tool_type, "function");
        assert_eq!(spec.name, "spawn_worker");
        assert!(spec.description.contains("quick lookups"));
        assert_eq!(
            spec.input_schema["required"],
            serde_json::json!(["name", "prompt"])
        );
        assert!(
            spec.input_schema["properties"]["model"]
                .get("enum")
                .is_none()
        );
        assert!(spec.input_schema["properties"].get("effort").is_some());
    }

    #[test]
    fn builds_spawn_worker_tool_spec_with_live_model_enum_and_efforts() {
        let models = vec![
            ModelOption {
                id: "gpt-6.2-sol".to_string(),
                display_name: "GPT-6.2-Sol".to_string(),
                is_default: true,
                supported_reasoning_efforts: vec![
                    "low".to_string(),
                    "medium".to_string(),
                    "high".to_string(),
                    "xhigh".to_string(),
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
        ];

        let spec = spawn_worker_tool_spec(&models);
        let model_prop = &spec.input_schema["properties"]["model"];
        assert_eq!(
            model_prop["enum"],
            serde_json::json!(["gpt-6.2-sol", "gpt-5.3-codex"])
        );
        let desc = model_prop["description"].as_str().unwrap();
        assert!(desc.contains("gpt-6.2-sol (default; efforts: low, medium, high, xhigh)"));
        assert!(desc.contains("gpt-5.3-codex (efforts: low, medium, high)"));
    }
}
