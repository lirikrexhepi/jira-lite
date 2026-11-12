mod adf;
mod jira;
mod read;
mod tools;
mod write;

use serde_json::{json, Value};
use std::io::{BufRead, Write};

pub fn truncate_text(s: &str) -> String {
    const MAX_CHARS: usize = 50_000;
    for (count, (idx, _)) in s.char_indices().enumerate() {
        if count == MAX_CHARS {
            let mut res = s[..idx].to_string();
            res.push_str("\n…(truncated)");
            return res;
        }
    }
    s.to_string()
}

fn sanitize_content(mut content: Vec<Value>) -> Vec<Value> {
    for item in &mut content {
        if item.get("type").and_then(|t| t.as_str()) == Some("text") {
            if let Some(txt) = item.get("text").and_then(|t| t.as_str()) {
                let truncated = truncate_text(txt);
                if let Some(obj) = item.as_object_mut() {
                    obj.insert("text".to_string(), json!(truncated));
                }
            }
        }
    }
    content
}

fn execute_tool(name: &str, args: &Value) -> Result<Vec<Value>, String> {
    let config = crate::jira::JiraConfig::from_env()?;
    match name {
        "get_issue" => {
            let text = crate::read::get_issue(&config, args)?;
            Ok(vec![json!({"type": "text", "text": text})])
        }
        "search" => {
            let text = crate::read::search(&config, args)?;
            Ok(vec![json!({"type": "text", "text": text})])
        }
        "get_transitions" => {
            let text = crate::read::get_transitions(&config, args)?;
            Ok(vec![json!({"type": "text", "text": text})])
        }
        "get_attachment" => crate::read::get_attachment(&config, args),
        "add_comment" => {
            let text = crate::write::add_comment(&config, args)?;
            Ok(vec![json!({"type": "text", "text": text})])
        }
        "edit_comment" => {
            let text = crate::write::edit_comment(&config, args)?;
            Ok(vec![json!({"type": "text", "text": text})])
        }
        "update_issue" => {
            let text = crate::write::update_issue(&config, args)?;
            Ok(vec![json!({"type": "text", "text": text})])
        }
        "create_issue" => {
            let text = crate::write::create_issue(&config, args)?;
            Ok(vec![json!({"type": "text", "text": text})])
        }
        "transition_issue" => {
            let text = crate::write::transition_issue(&config, args)?;
            Ok(vec![json!({"type": "text", "text": text})])
        }
        "assign_issue" => {
            let text = crate::write::assign_issue(&config, args)?;
            Ok(vec![json!({"type": "text", "text": text})])
        }
        "move_to_board" => {
            let text = crate::write::move_to_board(&config, args)?;
            Ok(vec![json!({"type": "text", "text": text})])
        }
        "change_issue_type" => {
            let text = crate::write::change_issue_type(&config, args)?;
            Ok(vec![json!({"type": "text", "text": text})])
        }
        "delete_issue" => {
            let text = crate::write::delete_issue(&config, args)?;
            Ok(vec![json!({"type": "text", "text": text})])
        }
        _ => Err(format!("Unknown tool: {name}")),
    }
}

pub fn handle_line(line: &str, is_read_only: bool) -> Option<String> {
    let val: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(_) => {
            return Some(
                json!({
                    "jsonrpc": "2.0",
                    "id": Value::Null,
                    "error": {
                        "code": -32700,
                        "message": "Parse error"
                    }
                })
                .to_string(),
            );
        }
    };

    if val.is_array() {
        return Some(
            json!({
                "jsonrpc": "2.0",
                "id": Value::Null,
                "error": {
                    "code": -32600,
                    "message": "Batch requests are not supported"
                }
            })
            .to_string(),
        );
    }

    if val.get("method").is_none() && (val.get("result").is_some() || val.get("error").is_some()) {
        return None;
    }

    let method = val.get("method").and_then(|m| m.as_str())?;

    let id = match val.get("id") {
        Some(i) if !i.is_null() => i.clone(),
        _ => return None,
    };

    match method {
        "initialize" => {
            let proto = val
                .get("params")
                .and_then(|p| p.get("protocolVersion"))
                .and_then(|pv| pv.as_str())
                .unwrap_or("2025-06-18");
            Some(
                json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "protocolVersion": proto,
                        "capabilities": {"tools": {}},
                        "serverInfo": {
                            "name": "jira-lite",
                            "version": "0.1.0"
                        }
                    }
                })
                .to_string(),
            )
        }
        "ping" => Some(
            json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {}
            })
            .to_string(),
        ),
        "tools/list" => Some(
            json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "tools": tools::get_tools(is_read_only)
                }
            })
            .to_string(),
        ),
        "tools/call" => {
            let name = match val.get("params").and_then(|p| p.get("name")).and_then(|n| n.as_str()) {
                Some(n) => n,
                None => {
                    return Some(
                        json!({
                            "jsonrpc": "2.0",
                            "id": id,
                            "error": {
                                "code": -32602,
                                "message": "Missing tool name"
                            }
                        })
                        .to_string(),
                    );
                }
            };

            if !tools::is_valid_tool(name) || (is_read_only && tools::is_write_tool(name)) {
                return Some(
                    json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "error": {
                            "code": -32602,
                            "message": format!("Unknown tool: {name}")
                        }
                    })
                    .to_string(),
                );
            }

            let args = match val.get("params").and_then(|p| p.get("arguments")) {
                Some(a) if a.is_object() => a.clone(),
                _ => json!({}),
            };

            let tool_name = name.to_string();
            let tool_exec_result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                execute_tool(&tool_name, &args)
            }));

            let (content, is_error) = match tool_exec_result {
                Ok(Ok(c)) => (sanitize_content(c), false),
                Ok(Err(err_msg)) => (vec![json!({"type": "text", "text": truncate_text(&err_msg)})], true),
                Err(_) => (vec![json!({"type": "text", "text": "Tool panicked"})], true),
            };

            Some(
                json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "content": content,
                        "isError": is_error
                    }
                })
                .to_string(),
            )
        }
        _ => Some(
            json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": {
                    "code": -32601,
                    "message": "Method not found"
                }
            })
            .to_string(),
        ),
    }
}

#[cfg(windows)]
fn trim_working_set() {
    extern "system" {
        fn SetProcessWorkingSetSize(
            process: *mut std::ffi::c_void,
            min: usize,
            max: usize,
        ) -> i32;
        fn GetCurrentProcess() -> *mut std::ffi::c_void;
    }
    unsafe {
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

#[cfg(not(windows))]
fn trim_working_set() {}

fn main() {
    let is_read_only = match std::env::var("JIRA_READ_ONLY") {
        Ok(v) => v == "1",
        Err(_) => false,
    };
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    trim_working_set();
    for line in stdin.lock().lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => break,
        };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(resp) = handle_line(trimmed, is_read_only) {
            let _ = writeln!(stdout, "{resp}");
            let _ = stdout.flush();
        }
        trim_working_set();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_notification_returns_none() {
        let line = "{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}";
        assert_eq!(handle_line(line, false), None);
    }

    #[test]
    fn test_ping_echoes_string_id() {
        let line = "{\"jsonrpc\":\"2.0\",\"id\":\"req-abc\",\"method\":\"ping\"}";
        let resp = handle_line(line, false).unwrap();
        let parsed: Value = serde_json::from_str(&resp).unwrap();
        assert_eq!(parsed["id"], "req-abc");
        assert_eq!(parsed["result"], json!({}));
    }

    #[test]
    fn test_unknown_method_returns_32601() {
        let line = "{\"jsonrpc\":\"2.0\",\"id\":42,\"method\":\"unknown_method\"}";
        let resp = handle_line(line, false).unwrap();
        let parsed: Value = serde_json::from_str(&resp).unwrap();
        assert_eq!(parsed["id"], 42);
        assert_eq!(parsed["error"]["code"], -32601);
    }

    #[test]
    fn test_bad_json_returns_32700() {
        let resp = handle_line("not a valid json", false).unwrap();
        let parsed: Value = serde_json::from_str(&resp).unwrap();
        assert_eq!(parsed["id"], Value::Null);
        assert_eq!(parsed["error"]["code"], -32700);
    }

    #[test]
    fn test_tools_list_counts() {
        let req = "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/list\"}";
        let resp_all = handle_line(req, false).unwrap();
        let parsed_all: Value = serde_json::from_str(&resp_all).unwrap();
        assert_eq!(parsed_all["result"]["tools"].as_array().unwrap().len(), 13);

        let resp_ro = handle_line(req, true).unwrap();
        let parsed_ro: Value = serde_json::from_str(&resp_ro).unwrap();
        assert_eq!(parsed_ro["result"]["tools"].as_array().unwrap().len(), 4);
    }
}
