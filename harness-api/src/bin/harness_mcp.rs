use serde_json::{Value, json};
use std::io::{self, BufRead, Read, Write};
use std::net::TcpStream;

struct Config {
    workstream_id: String,
    api_url: String,
}

fn parse_config() -> Config {
    let mut workstream_id = std::env::var("HARNESS_WORKSTREAM_ID").unwrap_or_default();
    let mut api_url =
        std::env::var("HARNESS_API_URL").unwrap_or_else(|_| "http://127.0.0.1:3000".to_string());

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--workstream-id" => {
                if let Some(val) = args.next() {
                    workstream_id = val;
                }
            }
            "--api-url" => {
                if let Some(val) = args.next() {
                    api_url = val;
                }
            }
            _ => {}
        }
    }

    Config {
        workstream_id,
        api_url,
    }
}

fn post_spawn_worker(
    api_url: &str,
    workstream_id: &str,
    name: &str,
    prompt: &str,
) -> Result<(u16, String), String> {
    let stripped = api_url
        .strip_prefix("http://")
        .unwrap_or(api_url)
        .trim_end_matches('/');
    let (host_port, base_path) = match stripped.find('/') {
        Some(idx) => (&stripped[..idx], &stripped[idx..]),
        None => (stripped, ""),
    };

    let mut stream = TcpStream::connect(host_port)
        .map_err(|e| format!("failed to connect to harness-api at {host_port}: {e}"))?;

    let body = json!({
        "name": name,
        "prompt": prompt,
    })
    .to_string();

    let path = format!("{base_path}/workstreams/{workstream_id}/workers");
    let request = format!(
        "POST {path} HTTP/1.1\r\nHost: {host_port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );

    stream
        .write_all(request.as_bytes())
        .map_err(|e| format!("failed to write HTTP request: {e}"))?;
    stream
        .flush()
        .map_err(|e| format!("failed to flush HTTP request: {e}"))?;

    let mut raw = String::new();
    stream
        .read_to_string(&mut raw)
        .map_err(|e| format!("failed to read HTTP response: {e}"))?;

    let (headers, resp_body) = raw
        .split_once("\r\n\r\n")
        .ok_or_else(|| "malformed HTTP response from harness-api".to_string())?;

    let status_code = headers
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|code| code.parse::<u16>().ok())
        .ok_or_else(|| "missing HTTP status code".to_string())?;

    Ok((status_code, resp_body.to_string()))
}

fn handle_message<F>(msg: &Value, cfg: &Config, poster: F) -> Option<Value>
where
    F: FnOnce(&str, &str, &str, &str) -> Result<(u16, String), String>,
{
    let method = msg.get("method").and_then(Value::as_str)?;
    let id = msg.get("id").cloned();

    // JSON-RPC notifications have no id and expect no response.
    let id = id?;

    match method {
        "initialize" => Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "protocolVersion": "2024-11-05",
                "capabilities": {
                    "tools": {}
                },
                "serverInfo": {
                    "name": "harness-mcp",
                    "version": env!("CARGO_PKG_VERSION")
                }
            }
        })),
        "ping" => Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {}
        })),
        "tools/list" => Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "tools": [
                    {
                        "name": "spawn_worker",
                        "description": "Spawn a read-only worker agent in the current workstream to inspect files or investigate a focused sub-task.",
                        "inputSchema": {
                            "type": "object",
                            "properties": {
                                "name": {
                                    "type": "string",
                                    "description": "Short descriptive name for the worker"
                                },
                                "prompt": {
                                    "type": "string",
                                    "description": "Task prompt for the worker to execute"
                                }
                            },
                            "required": ["name", "prompt"]
                        }
                    }
                ]
            }
        })),
        "tools/call" => {
            let params = msg.get("params").cloned().unwrap_or(Value::Null);
            let tool_name = params.get("name").and_then(Value::as_str).unwrap_or("");
            if tool_name != "spawn_worker" {
                return Some(json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "error": {
                        "code": -32602,
                        "message": format!("unknown tool: {tool_name}")
                    }
                }));
            }

            let args = params.get("arguments").cloned().unwrap_or(Value::Null);
            let name = args.get("name").and_then(Value::as_str).unwrap_or("");
            let prompt = args.get("prompt").and_then(Value::as_str).unwrap_or("");

            if cfg.workstream_id.trim().is_empty() {
                return Some(json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "content": [{ "type": "text", "text": "missing workstream_id configuration" }],
                        "isError": true
                    }
                }));
            }

            match poster(&cfg.api_url, &cfg.workstream_id, name, prompt) {
                Ok((status, body)) if (200..300).contains(&status) => Some(json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "content": [{ "type": "text", "text": body }],
                        "isError": false
                    }
                })),
                Ok((status, body)) => Some(json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "content": [{ "type": "text", "text": format!("harness-api returned HTTP {status}: {body}") }],
                        "isError": true
                    }
                })),
                Err(err) => Some(json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "content": [{ "type": "text", "text": err }],
                        "isError": true
                    }
                })),
            }
        }
        _ => Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": {
                "code": -32601,
                "message": format!("method not found: {method}")
            }
        })),
    }
}

fn main() {
    let cfg = parse_config();
    let stdin = io::stdin();
    let mut stdout = io::stdout();

    for line in stdin.lock().lines() {
        let Ok(line) = line else {
            break;
        };
        if line.trim().is_empty() {
            continue;
        }
        let Ok(msg) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if let Some(reply) = handle_message(&msg, &cfg, post_spawn_worker) {
            let _ = writeln!(stdout, "{reply}");
            let _ = stdout.flush();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_spawn_worker_tool() {
        let cfg = Config {
            workstream_id: "ws_1".to_string(),
            api_url: "http://127.0.0.1:3000".to_string(),
        };
        let req = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" });
        let resp = handle_message(&req, &cfg, |_, _, _, _| unreachable!()).unwrap();
        assert_eq!(resp["result"]["tools"][0]["name"], "spawn_worker");
    }

    #[test]
    fn calls_spawn_worker_endpoint() {
        let cfg = Config {
            workstream_id: "ws_1".to_string(),
            api_url: "http://127.0.0.1:3000".to_string(),
        };
        let req = json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {
                "name": "spawn_worker",
                "arguments": {
                    "name": "Inspect Cargo.toml",
                    "prompt": "Read Cargo.toml and list dependencies"
                }
            }
        });
        let resp = handle_message(&req, &cfg, |url, ws, name, prompt| {
            assert_eq!(url, "http://127.0.0.1:3000");
            assert_eq!(ws, "ws_1");
            assert_eq!(name, "Inspect Cargo.toml");
            assert_eq!(prompt, "Read Cargo.toml and list dependencies");
            Ok((201, r#"{"id":"ag_2","role_name":"worker"}"#.to_string()))
        })
        .unwrap();

        assert_eq!(resp["result"]["isError"], false);
        assert!(
            resp["result"]["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("ag_2")
        );
    }
}
