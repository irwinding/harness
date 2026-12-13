use super::types::{
    ApprovalDecisionKind, ApprovalKind, DynamicToolCallRequest, DynamicToolCallResponse,
    ModelOption, ThreadHistory, ThreadItemView, ThreadStartConfig, ThreadTurn, TurnOptions,
    WorkstreamEvent,
};
use crate::agents::model::AutonomyLevel;
use serde_json::{Value, json};

pub fn build_initialize_request(id: u64) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "initialize",
        "params": {
            "clientInfo": {
                "name": "harness-api",
                "version": env!("CARGO_PKG_VERSION"),
            },
            "capabilities": {
                "experimentalApi": true,
            }
        }
    })
}

pub fn build_initialized_notification() -> Value {
    json!({
        "jsonrpc": "2.0",
        "method": "initialized"
    })
}

pub fn build_thread_start_request(id: u64, config: &ThreadStartConfig) -> Value {
    let mut params = json!({
        "cwd": config.cwd,
        "sandbox": config.sandbox.as_codex_str(),
        "approvalPolicy": config.approval_policy,
    });
    if !config.writable_roots.is_empty() {
        params["config"] = json!({
            "sandbox_workspace_write": {
                "writable_roots": config.writable_roots,
            }
        });
    }
    if let Some(instructions) = &config.developer_instructions {
        params["developerInstructions"] = Value::String(instructions.clone());
    }
    if !config.dynamic_tools.is_empty() {
        params["dynamicTools"] = json!(config.dynamic_tools);
    }
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "thread/start",
        "params": params,
    })
}

pub fn build_thread_resume_request(id: u64, thread_id: &str, config: &ThreadStartConfig) -> Value {
    let mut params = json!({
        "threadId": thread_id,
        "cwd": config.cwd,
        "sandbox": config.sandbox.as_codex_str(),
        "approvalPolicy": config.approval_policy,
    });
    if !config.writable_roots.is_empty() {
        params["config"] = json!({
            "sandbox_workspace_write": {
                "writable_roots": config.writable_roots,
            }
        });
    }
    if let Some(instructions) = &config.developer_instructions {
        params["developerInstructions"] = Value::String(instructions.clone());
    }
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "thread/resume",
        "params": params,
    })
}

pub fn build_thread_read_request(id: u64, thread_id: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "thread/read",
        "params": {
            "threadId": thread_id,
            "includeTurns": false,
        }
    })
}

pub fn build_model_list_request(id: u64) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "model/list",
        "params": {}
    })
}

pub fn parse_model_list_response(result: &Value) -> Vec<ModelOption> {
    let entries = result
        .get("data")
        .and_then(Value::as_array)
        .or_else(|| result.get("models").and_then(Value::as_array))
        .or_else(|| result.as_array());

    let Some(entries) = entries else {
        return Vec::new();
    };

    entries
        .iter()
        .filter(|entry| {
            !entry
                .get("hidden")
                .and_then(Value::as_bool)
                .unwrap_or(false)
        })
        .filter_map(|entry| {
            let id = entry
                .get("id")
                .and_then(Value::as_str)
                .or_else(|| entry.get("model").and_then(Value::as_str))
                .map(str::trim)
                .filter(|s| !s.is_empty())?
                .to_string();

            let display_name = entry
                .get("displayName")
                .or_else(|| entry.get("display_name"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(&id)
                .to_string();

            let is_default = entry
                .get("isDefault")
                .or_else(|| entry.get("is_default"))
                .and_then(Value::as_bool)
                .unwrap_or(false);

            let supported_reasoning_efforts = entry
                .get("supportedReasoningEfforts")
                .or_else(|| entry.get("supported_reasoning_efforts"))
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|item| {
                            item.as_str()
                                .or_else(|| item.get("reasoningEffort").and_then(Value::as_str))
                                .or_else(|| item.get("effort").and_then(Value::as_str))
                                .map(str::trim)
                                .filter(|s| !s.is_empty())
                                .map(String::from)
                        })
                        .collect()
                })
                .unwrap_or_default();

            Some(ModelOption {
                id,
                display_name,
                is_default,
                supported_reasoning_efforts,
            })
        })
        .collect()
}

pub fn build_turn_start_request(
    id: u64,
    thread_id: &str,
    prompt: &str,
    options: &TurnOptions,
) -> Value {
    let mut params = json!({
        "threadId": thread_id,
        "input": [
            {
                "type": "text",
                "text": prompt,
            }
        ]
    });
    if let Some(model) = &options.model {
        params["model"] = Value::String(model.clone());
    }
    if let Some(effort) = &options.effort {
        params["effort"] = Value::String(effort.clone());
    }
    if let Some(autonomy) = options.autonomy {
        let (approval_policy, sandbox_policy) = match autonomy {
            AutonomyLevel::ReadOnly => (
                "on-request",
                json!({
                    "type": "readOnly",
                    "networkAccess": false,
                }),
            ),
            AutonomyLevel::Default => (
                "on-request",
                json!({
                    "type": "workspaceWrite",
                    "writableRoots": options.writable_roots,
                    "networkAccess": false,
                }),
            ),
            AutonomyLevel::WorkspaceAuto => (
                "never",
                json!({
                    "type": "workspaceWrite",
                    "writableRoots": options.writable_roots,
                    "networkAccess": true,
                }),
            ),
            AutonomyLevel::FullAuto => (
                "never",
                json!({
                    "type": "dangerFullAccess",
                }),
            ),
        };
        params["approvalPolicy"] = Value::String(approval_policy.to_string());
        params["sandboxPolicy"] = sandbox_policy;
    }
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "turn/start",
        "params": params,
    })
}

pub fn build_turn_steer_request(
    id: u64,
    thread_id: &str,
    expected_turn_id: &str,
    prompt: &str,
) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "turn/steer",
        "params": {
            "threadId": thread_id,
            "expectedTurnId": expected_turn_id,
            "input": [
                {
                    "type": "text",
                    "text": prompt,
                }
            ]
        }
    })
}

pub fn build_turn_interrupt_request(id: u64, thread_id: &str, turn_id: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "turn/interrupt",
        "params": {
            "threadId": thread_id,
            "turnId": turn_id,
        }
    })
}

pub fn request_id_to_string(id: &Value) -> String {
    match id {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        other => other.to_string(),
    }
}

/// Normalize a Codex `ThreadItem` JSON object into the shared contract's `ThreadItemView`.
pub fn normalize_thread_item(item: &Value) -> ThreadItemView {
    let id = item
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let raw_type = item
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("unknown");

    match raw_type {
        "userMessage" => {
            let text = extract_user_message_text(item);
            ThreadItemView {
                id,
                kind: "user_message".to_string(),
                text,
                command: None,
                status: None,
                output: None,
            }
        }
        "agentMessage" => ThreadItemView {
            id,
            kind: "agent_message".to_string(),
            text: item.get("text").and_then(Value::as_str).map(String::from),
            command: None,
            status: None,
            output: None,
        },
        "commandExecution" => ThreadItemView {
            id,
            kind: "command_execution".to_string(),
            text: None,
            command: item
                .get("command")
                .and_then(Value::as_str)
                .map(String::from),
            status: item.get("status").and_then(Value::as_str).map(String::from),
            output: item
                .get("aggregatedOutput")
                .and_then(Value::as_str)
                .map(String::from),
        },
        "fileChange" => {
            let summary = item.get("changes").and_then(Value::as_array).map(|arr| {
                arr.iter()
                    .filter_map(|c| c.get("path").and_then(Value::as_str))
                    .collect::<Vec<_>>()
                    .join(", ")
            });
            ThreadItemView {
                id,
                kind: "file_change".to_string(),
                text: summary.filter(|s| !s.is_empty()),
                command: None,
                status: item.get("status").and_then(Value::as_str).map(String::from),
                output: None,
            }
        }
        "mcpToolCall" => {
            let server = item.get("server").and_then(Value::as_str).unwrap_or("");
            let tool = item.get("tool").and_then(Value::as_str).unwrap_or("");
            let command = if server.is_empty() {
                tool.to_string()
            } else {
                format!("{server}.{tool}")
            };
            let output = item
                .get("result")
                .and_then(|v| serde_json::to_string(v).ok())
                .or_else(|| {
                    item.get("error")
                        .and_then(|v| serde_json::to_string(v).ok())
                });
            ThreadItemView {
                id,
                kind: "mcp_tool_call".to_string(),
                text: None,
                command: Some(command),
                status: item.get("status").and_then(Value::as_str).map(String::from),
                output,
            }
        }
        "dynamicToolCall" => {
            let tool = item.get("tool").and_then(Value::as_str).map(String::from);
            let output = item
                .get("contentItems")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|c| c.get("text").and_then(Value::as_str))
                        .collect::<Vec<_>>()
                        .join("\n")
                })
                .filter(|s| !s.is_empty());
            ThreadItemView {
                id,
                kind: "dynamic_tool_call".to_string(),
                text: None,
                command: tool,
                status: item.get("status").and_then(Value::as_str).map(String::from),
                output,
            }
        }
        "reasoning" => {
            let text = item
                .get("summary")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join("\n")
                })
                .filter(|s| !s.is_empty());
            ThreadItemView {
                id,
                kind: "reasoning".to_string(),
                text,
                command: None,
                status: None,
                output: None,
            }
        }
        "plan" => ThreadItemView {
            id,
            kind: "plan".to_string(),
            text: item.get("text").and_then(Value::as_str).map(String::from),
            command: None,
            status: None,
            output: None,
        },
        other => ThreadItemView {
            id,
            kind: to_snake_case(other),
            text: item.get("text").and_then(Value::as_str).map(String::from),
            command: item
                .get("command")
                .and_then(Value::as_str)
                .map(String::from),
            status: item.get("status").and_then(Value::as_str).map(String::from),
            output: item.get("output").and_then(Value::as_str).map(String::from),
        },
    }
}

fn extract_user_message_text(item: &Value) -> Option<String> {
    if let Some(text) = item.get("text").and_then(Value::as_str) {
        return Some(text.to_string());
    }
    let parts = item.get("content").and_then(Value::as_array)?;
    let joined = parts
        .iter()
        .filter_map(|p| p.get("text").and_then(Value::as_str))
        .collect::<Vec<_>>()
        .join("\n");
    if joined.is_empty() {
        None
    } else {
        Some(joined)
    }
}

fn to_snake_case(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for (i, ch) in s.chars().enumerate() {
        if ch.is_uppercase() {
            if i > 0 {
                out.push('_');
            }
            for lower in ch.to_lowercase() {
                out.push(lower);
            }
        } else {
            out.push(ch);
        }
    }
    out
}

pub fn parse_thread_read_response(agent_id: &str, result: &Value) -> ThreadHistory {
    let thread = result.get("thread").unwrap_or(result);
    let thread_id = thread.get("id").and_then(Value::as_str).map(String::from);

    let turns = thread
        .get("turns")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .map(|t| {
                    let id = t
                        .get("id")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string();
                    let status = t
                        .get("status")
                        .and_then(Value::as_str)
                        .unwrap_or("completed")
                        .to_string();
                    let items = t
                        .get("items")
                        .and_then(Value::as_array)
                        .map(|items| items.iter().map(normalize_thread_item).collect())
                        .unwrap_or_default();
                    ThreadTurn { id, status, items }
                })
                .collect()
        })
        .unwrap_or_default();

    ThreadHistory {
        agent_id: agent_id.to_string(),
        thread_id,
        turns,
    }
}

pub struct ParsedApprovalRequest {
    pub thread_id: String,
    pub kind: ApprovalKind,
    pub title: String,
    pub detail: String,
    pub requested_permissions: Option<Value>,
}

pub fn parse_approval_request(method: &str, params: &Value) -> Option<ParsedApprovalRequest> {
    let thread_id = params
        .get("threadId")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();

    match method {
        "item/commandExecution/requestApproval" => {
            let command = params
                .get("command")
                .and_then(Value::as_str)
                .unwrap_or("Execute command");
            let reason = params.get("reason").and_then(Value::as_str);
            let cwd = params.get("cwd").and_then(Value::as_str);
            let detail = match (reason, cwd) {
                (Some(r), Some(c)) => format!("{r} (cwd: {c})"),
                (Some(r), None) => r.to_string(),
                (None, Some(c)) => format!("cwd: {c}"),
                (None, None) => command.to_string(),
            };
            Some(ParsedApprovalRequest {
                thread_id,
                kind: ApprovalKind::Command,
                title: command.to_string(),
                detail,
                requested_permissions: None,
            })
        }
        "item/fileChange/requestApproval" => {
            let reason = params
                .get("reason")
                .and_then(Value::as_str)
                .or_else(|| params.get("grantRoot").and_then(Value::as_str))
                .unwrap_or("Approve file changes in workspace");
            Some(ParsedApprovalRequest {
                thread_id,
                kind: ApprovalKind::FileChange,
                title: "Apply file changes".to_string(),
                detail: reason.to_string(),
                requested_permissions: None,
            })
        }
        "item/permissions/requestApproval" => {
            let reason = params
                .get("reason")
                .and_then(Value::as_str)
                .map(String::from)
                .or_else(|| {
                    params
                        .get("permissions")
                        .and_then(|v| serde_json::to_string(v).ok())
                })
                .unwrap_or_else(|| "Additional sandbox permissions requested".to_string());
            Some(ParsedApprovalRequest {
                thread_id,
                kind: ApprovalKind::Permissions,
                title: "Additional permissions requested".to_string(),
                detail: reason,
                requested_permissions: params.get("permissions").cloned(),
            })
        }
        _ => None,
    }
}

pub fn build_approval_response(
    id: Value,
    kind: ApprovalKind,
    decision: ApprovalDecisionKind,
    requested_permissions: Option<Value>,
) -> Value {
    let result = match kind {
        ApprovalKind::Command | ApprovalKind::FileChange => {
            json!({ "decision": decision.as_str() })
        }
        ApprovalKind::Permissions => {
            let perms = match decision {
                ApprovalDecisionKind::Accept => requested_permissions.unwrap_or_else(|| json!({})),
                ApprovalDecisionKind::Decline => json!({}),
            };
            json!({
                "permissions": perms,
                "scope": "turn",
            })
        }
    };

    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result,
    })
}

pub fn parse_dynamic_tool_call(
    workstream_id: &str,
    method: &str,
    params: &Value,
) -> Option<DynamicToolCallRequest> {
    if method != "item/tool/call" {
        return None;
    }

    let call_id = params
        .get("callId")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let thread_id = params
        .get("threadId")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let turn_id = params
        .get("turnId")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let tool = params
        .get("tool")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let arguments = params.get("arguments").cloned().unwrap_or(Value::Null);
    let namespace = params
        .get("namespace")
        .and_then(Value::as_str)
        .map(String::from);

    Some(DynamicToolCallRequest {
        workstream_id: workstream_id.to_string(),
        call_id,
        thread_id,
        turn_id,
        tool,
        arguments,
        namespace,
    })
}

pub fn build_dynamic_tool_call_response(id: Value, response: &DynamicToolCallResponse) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": {
            "success": response.success,
            "contentItems": [
                {
                    "type": "inputText",
                    "text": response.text,
                }
            ]
        }
    })
}

pub struct ParsedNotification {
    pub thread_id: String,
    pub event: WorkstreamEvent,
    pub turn_failed: bool,
    pub turn_completed: bool,
    pub is_terminal_error: bool,
}

pub fn parse_server_notification(
    workstream_id: &str,
    agent_id: &str,
    method: &str,
    params: &Value,
) -> Option<ParsedNotification> {
    let thread_id = params
        .get("threadId")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();

    match method {
        "turn/started" => {
            let turn_id = params
                .get("turn")
                .and_then(|t| t.get("id"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            Some(ParsedNotification {
                thread_id: thread_id.clone(),
                event: WorkstreamEvent::TurnStarted {
                    workstream_id: workstream_id.to_string(),
                    agent_id: agent_id.to_string(),
                    thread_id,
                    turn_id,
                },
                turn_failed: false,
                turn_completed: false,
                is_terminal_error: false,
            })
        }
        "item/agentMessage/delta" => {
            let item_id = params
                .get("itemId")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let delta = params
                .get("delta")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            Some(ParsedNotification {
                thread_id: thread_id.clone(),
                event: WorkstreamEvent::MessageDelta {
                    workstream_id: workstream_id.to_string(),
                    agent_id: agent_id.to_string(),
                    thread_id,
                    item_id,
                    delta,
                },
                turn_failed: false,
                turn_completed: false,
                is_terminal_error: false,
            })
        }
        "item/started" => {
            let item = normalize_thread_item(params.get("item")?);
            Some(ParsedNotification {
                thread_id: thread_id.clone(),
                event: WorkstreamEvent::ItemStarted {
                    workstream_id: workstream_id.to_string(),
                    agent_id: agent_id.to_string(),
                    thread_id,
                    item,
                },
                turn_failed: false,
                turn_completed: false,
                is_terminal_error: false,
            })
        }
        "item/completed" => {
            let item = normalize_thread_item(params.get("item")?);
            Some(ParsedNotification {
                thread_id: thread_id.clone(),
                event: WorkstreamEvent::ItemCompleted {
                    workstream_id: workstream_id.to_string(),
                    agent_id: agent_id.to_string(),
                    thread_id,
                    item,
                },
                turn_failed: false,
                turn_completed: false,
                is_terminal_error: false,
            })
        }
        "turn/completed" => {
            let turn = params.get("turn")?;
            let turn_id = turn
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let status = turn
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or("completed");
            let turn_failed = status == "failed";
            Some(ParsedNotification {
                thread_id: thread_id.clone(),
                event: WorkstreamEvent::TurnCompleted {
                    workstream_id: workstream_id.to_string(),
                    agent_id: agent_id.to_string(),
                    thread_id,
                    turn_id,
                },
                turn_failed,
                turn_completed: true,
                is_terminal_error: false,
            })
        }
        "error" => {
            let will_retry = params
                .get("willRetry")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let message = params
                .get("error")
                .and_then(|e| e.get("message"))
                .and_then(Value::as_str)
                .unwrap_or("unknown codex error")
                .to_string();
            Some(ParsedNotification {
                thread_id: thread_id.clone(),
                event: WorkstreamEvent::TurnError {
                    workstream_id: workstream_id.to_string(),
                    agent_id: agent_id.to_string(),
                    thread_id,
                    message,
                },
                turn_failed: false,
                turn_completed: false,
                is_terminal_error: !will_retry,
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_thread_read_request_disables_include_turns() {
        let req = build_thread_read_request(7, "thr_42");
        assert_eq!(req["jsonrpc"], "2.0");
        assert_eq!(req["id"], 7);
        assert_eq!(req["method"], "thread/read");
        assert_eq!(req["params"]["threadId"], "thr_42");
        assert_eq!(req["params"]["includeTurns"], false);
    }

    #[test]
    fn build_turn_start_request_handles_optional_model_and_effort() {
        let without = build_turn_start_request(1, "thr_1", "Hello", &TurnOptions::default());
        assert_eq!(without["method"], "turn/start");
        assert_eq!(without["params"]["threadId"], "thr_1");
        assert!(without["params"].get("model").is_none());
        assert!(without["params"].get("effort").is_none());
        assert!(without["params"].get("approvalPolicy").is_none());
        assert!(without["params"].get("sandboxPolicy").is_none());

        let with = build_turn_start_request(
            2,
            "thr_1",
            "Hello",
            &TurnOptions {
                model: Some("gpt-6.2-sol".to_string()),
                effort: Some("high".to_string()),
                autonomy: None,
                writable_roots: Vec::new(),
            },
        );
        assert_eq!(with["params"]["model"], "gpt-6.2-sol");
        assert_eq!(with["params"]["effort"], "high");
    }

    #[test]
    fn build_turn_start_request_maps_all_four_autonomy_levels() {
        let roots = vec!["/workspaces/ws_1".to_string()];

        let read_only = build_turn_start_request(
            1,
            "thr_1",
            "Inspect",
            &TurnOptions {
                autonomy: Some(AutonomyLevel::ReadOnly),
                writable_roots: roots.clone(),
                ..Default::default()
            },
        );
        assert_eq!(read_only["params"]["approvalPolicy"], "on-request");
        assert_eq!(
            read_only["params"]["sandboxPolicy"],
            json!({ "type": "readOnly", "networkAccess": false })
        );

        let default_req = build_turn_start_request(
            2,
            "thr_1",
            "Edit",
            &TurnOptions {
                autonomy: Some(AutonomyLevel::Default),
                writable_roots: roots.clone(),
                ..Default::default()
            },
        );
        assert_eq!(default_req["params"]["approvalPolicy"], "on-request");
        assert_eq!(
            default_req["params"]["sandboxPolicy"],
            json!({
                "type": "workspaceWrite",
                "writableRoots": ["/workspaces/ws_1"],
                "networkAccess": false
            })
        );

        let workspace_auto = build_turn_start_request(
            3,
            "thr_1",
            "Run tests",
            &TurnOptions {
                autonomy: Some(AutonomyLevel::WorkspaceAuto),
                writable_roots: roots,
                ..Default::default()
            },
        );
        assert_eq!(workspace_auto["params"]["approvalPolicy"], "never");
        assert_eq!(
            workspace_auto["params"]["sandboxPolicy"],
            json!({
                "type": "workspaceWrite",
                "writableRoots": ["/workspaces/ws_1"],
                "networkAccess": true
            })
        );

        let full_auto = build_turn_start_request(
            4,
            "thr_1",
            "Deploy",
            &TurnOptions {
                autonomy: Some(AutonomyLevel::FullAuto),
                writable_roots: vec!["/workspaces/ws_1".to_string()],
                ..Default::default()
            },
        );
        assert_eq!(full_auto["params"]["approvalPolicy"], "never");
        assert_eq!(
            full_auto["params"]["sandboxPolicy"],
            json!({ "type": "dangerFullAccess" })
        );
    }

    #[test]
    fn build_turn_interrupt_request_formats_params() {
        let req = build_turn_interrupt_request(7, "thr_1", "turn_9");
        assert_eq!(req["jsonrpc"], "2.0");
        assert_eq!(req["id"], 7);
        assert_eq!(req["method"], "turn/interrupt");
        assert_eq!(req["params"]["threadId"], "thr_1");
        assert_eq!(req["params"]["turnId"], "turn_9");
    }

    #[test]
    fn build_turn_steer_request_formats_params() {
        let req = build_turn_steer_request(9, "thr_1", "turn_42", "Also check tests");
        assert_eq!(req["jsonrpc"], "2.0");
        assert_eq!(req["id"], 9);
        assert_eq!(req["method"], "turn/steer");
        assert_eq!(req["params"]["threadId"], "thr_1");
        assert_eq!(req["params"]["expectedTurnId"], "turn_42");
        assert_eq!(req["params"]["input"][0]["type"], "text");
        assert_eq!(req["params"]["input"][0]["text"], "Also check tests");
    }

    #[test]
    fn parses_model_list_response_objects_and_filters_hidden() {
        let raw = json!({
            "data": [
                {
                    "id": "gpt-6.2-sol",
                    "displayName": "GPT-6.2-Sol",
                    "isDefault": true,
                    "hidden": false,
                    "supportedReasoningEfforts": [
                        { "reasoningEffort": "low", "description": "Fast" },
                        { "reasoningEffort": "high", "description": "Deep" }
                    ]
                },
                {
                    "id": "gpt-hidden",
                    "displayName": "Hidden Model",
                    "hidden": true,
                    "supportedReasoningEfforts": ["low"]
                },
                {
                    "id": "gpt-6.2-astra",
                    "displayName": "GPT-6.2-Astra",
                    "isDefault": false,
                    "supportedReasoningEfforts": ["medium", "max"]
                }
            ]
        });

        let models = parse_model_list_response(&raw);
        assert_eq!(models.len(), 2);
        assert_eq!(models[0].id, "gpt-6.2-sol");
        assert_eq!(models[0].display_name, "GPT-6.2-Sol");
        assert!(models[0].is_default);
        assert_eq!(models[0].supported_reasoning_efforts, vec!["low", "high"]);

        assert_eq!(models[1].id, "gpt-6.2-astra");
        assert!(!models[1].is_default);
        assert_eq!(models[1].supported_reasoning_efforts, vec!["medium", "max"]);
    }

    #[test]
    fn normalizes_thread_read_response_items() {
        let raw = json!({
            "thread": {
                "id": "thr_01",
                "turns": [
                    {
                        "id": "turn_01",
                        "status": "completed",
                        "items": [
                            {
                                "id": "item_1",
                                "type": "userMessage",
                                "content": [{ "type": "text", "text": "Summarize Cargo.toml" }]
                            },
                            {
                                "id": "item_2",
                                "type": "commandExecution",
                                "command": "cat Cargo.toml",
                                "status": "completed",
                                "aggregatedOutput": "[package]"
                            },
                            {
                                "id": "item_3",
                                "type": "agentMessage",
                                "text": "Here are the crates..."
                            }
                        ]
                    }
                ]
            }
        });

        let history = parse_thread_read_response("ag_1", &raw);
        assert_eq!(history.agent_id, "ag_1");
        assert_eq!(history.thread_id.as_deref(), Some("thr_01"));
        assert_eq!(history.turns.len(), 1);
        assert_eq!(history.turns[0].items.len(), 3);
        assert_eq!(history.turns[0].items[0].kind, "user_message");
        assert_eq!(
            history.turns[0].items[0].text.as_deref(),
            Some("Summarize Cargo.toml")
        );
        assert_eq!(history.turns[0].items[1].kind, "command_execution");
        assert_eq!(
            history.turns[0].items[1].command.as_deref(),
            Some("cat Cargo.toml")
        );
        assert_eq!(
            history.turns[0].items[1].output.as_deref(),
            Some("[package]")
        );
        assert_eq!(history.turns[0].items[2].kind, "agent_message");
        assert_eq!(
            history.turns[0].items[2].text.as_deref(),
            Some("Here are the crates...")
        );
    }

    #[test]
    fn build_thread_requests_include_writable_roots_only_when_non_empty() {
        let with_roots = ThreadStartConfig::for_agent(
            "/repo".to_string(),
            vec!["/workspaces/ws_1".to_string()],
            &["workspace:write".to_string()],
            Some("instructions".to_string()),
        );
        let start = build_thread_start_request(1, &with_roots);
        assert_eq!(start["params"]["cwd"], "/repo");
        assert_eq!(
            start["params"]["config"]["sandbox_workspace_write"]["writable_roots"],
            json!(["/workspaces/ws_1"])
        );
        let resume = build_thread_resume_request(2, "thr_1", &with_roots);
        assert_eq!(
            resume["params"]["config"]["sandbox_workspace_write"]["writable_roots"],
            json!(["/workspaces/ws_1"])
        );

        let read_only = ThreadStartConfig::for_agent(
            "/repo".to_string(),
            vec!["/workspaces/ws_1".to_string()],
            &["workspace:read".to_string()],
            None,
        );
        let ro_start = build_thread_start_request(3, &read_only);
        assert!(ro_start["params"].get("config").is_none());
    }

    #[test]
    fn parses_command_approval_and_builds_response() {
        let req = parse_approval_request(
            "item/commandExecution/requestApproval",
            &json!({
                "threadId": "thr_1",
                "turnId": "turn_1",
                "itemId": "item_1",
                "startedAtMs": 123,
                "command": "rm -rf build",
                "reason": "Clean build artifacts",
                "cwd": "/tmp/ws"
            }),
        )
        .unwrap();

        assert_eq!(req.kind, ApprovalKind::Command);
        assert_eq!(req.title, "rm -rf build");
        assert!(req.detail.contains("Clean build artifacts"));

        let resp = build_approval_response(
            json!(42),
            req.kind,
            ApprovalDecisionKind::Accept,
            req.requested_permissions,
        );
        assert_eq!(resp["id"], 42);
        assert_eq!(resp["result"]["decision"], "accept");
    }

    #[test]
    fn maps_server_notifications_to_workstream_events() {
        let delta = parse_server_notification(
            "ws_1",
            "ag_1",
            "item/agentMessage/delta",
            &json!({
                "threadId": "thr_1",
                "turnId": "turn_1",
                "itemId": "item_3",
                "delta": "Hello "
            }),
        )
        .unwrap();
        assert_eq!(delta.event.event_name(), "message.delta");

        let done = parse_server_notification(
            "ws_1",
            "ag_1",
            "turn/completed",
            &json!({
                "threadId": "thr_1",
                "turn": { "id": "turn_1", "status": "completed", "items": [] }
            }),
        )
        .unwrap();
        assert_eq!(done.event.event_name(), "turn.completed");
        assert!(done.turn_completed);
        assert!(!done.turn_failed);
    }

    #[test]
    fn build_initialize_request_enables_experimental_api() {
        let req = build_initialize_request(1);
        assert_eq!(req["jsonrpc"], "2.0");
        assert_eq!(req["id"], 1);
        assert_eq!(req["method"], "initialize");
        assert_eq!(req["params"]["capabilities"]["experimentalApi"], true);
    }

    #[test]
    fn build_thread_start_emits_dynamic_tools_only_when_non_empty() {
        let without = ThreadStartConfig::for_agent(
            "/repo".to_string(),
            Vec::new(),
            &["workspace:read".to_string()],
            None,
        );
        let req_without = build_thread_start_request(1, &without);
        assert!(req_without["params"].get("dynamicTools").is_none());

        let tool = super::super::types::DynamicToolSpec::function(
            "spawn_worker",
            "Spawn a worker",
            json!({
                "type": "object",
                "properties": { "name": { "type": "string" } },
                "required": ["name"]
            }),
        );
        let with = ThreadStartConfig::for_agent(
            "/repo".to_string(),
            Vec::new(),
            &["workspace:write".to_string()],
            None,
        )
        .with_dynamic_tools(vec![tool]);
        let req_with = build_thread_start_request(2, &with);
        let tools = req_with["params"]["dynamicTools"].as_array().unwrap();
        assert_eq!(tools.len(), 1);
        assert_eq!(tools[0]["type"], "function");
        assert_eq!(tools[0]["name"], "spawn_worker");
        assert_eq!(tools[0]["inputSchema"]["required"], json!(["name"]));
    }

    #[test]
    fn parses_dynamic_tool_call_and_builds_response() {
        assert!(parse_dynamic_tool_call("ws_1", "other/method", &json!({})).is_none());

        let parsed = parse_dynamic_tool_call(
            "ws_1",
            "item/tool/call",
            &json!({
                "callId": "call_1",
                "threadId": "thr_1",
                "turnId": "turn_1",
                "tool": "spawn_worker",
                "arguments": {
                    "name": "Audit deps",
                    "prompt": "Check Cargo.toml",
                    "model": "gpt-5.3-codex",
                    "effort": "low"
                },
                "namespace": null
            }),
        )
        .unwrap();

        assert_eq!(parsed.workstream_id, "ws_1");
        assert_eq!(parsed.call_id, "call_1");
        assert_eq!(parsed.thread_id, "thr_1");
        assert_eq!(parsed.turn_id, "turn_1");
        assert_eq!(parsed.tool, "spawn_worker");
        assert_eq!(parsed.arguments["model"], "gpt-5.3-codex");
        assert_eq!(parsed.namespace, None);

        let ok_resp = build_dynamic_tool_call_response(
            json!(99),
            &DynamicToolCallResponse::ok(r#"{"id":"ag_2"}"#),
        );
        assert_eq!(ok_resp["jsonrpc"], "2.0");
        assert_eq!(ok_resp["id"], 99);
        assert_eq!(ok_resp["result"]["success"], true);
        assert_eq!(ok_resp["result"]["contentItems"][0]["type"], "inputText");
        assert_eq!(
            ok_resp["result"]["contentItems"][0]["text"],
            r#"{"id":"ag_2"}"#
        );

        let err_resp = build_dynamic_tool_call_response(
            json!("req-2"),
            &DynamicToolCallResponse::err("forbidden"),
        );
        assert_eq!(err_resp["id"], "req-2");
        assert_eq!(err_resp["result"]["success"], false);
        assert_eq!(err_resp["result"]["contentItems"][0]["text"], "forbidden");
    }
}
