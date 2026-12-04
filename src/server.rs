use crate::tools;
use serde_json::{json, Value};
use std::io::{BufRead, Write};

const SUPPORTED_VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

const INSTRUCTIONS: &str = "Jira Cloud tools. Issue keys look like PROJ-123.
- search takes JQL and needs a bounded query, e.g. `project = PROJ AND status != Done` or `assignee = currentUser() AND resolution = Unresolved`.
- To change status, call transition_issue with the target status name; get_transitions lists the options.
- create_issue uses the user's default project unless project_key is given. Except on Scrum boards, the issue is placed on the board (out of the backlog) unless backlog is true.
- Epics are issues: create one with create_issue and issue_type Epic, then put tickets under it with parent_key. Tags are labels: labels on create_issue, labels_add / labels_remove on update_issue. list_projects shows which issue types a project has.
- To turn subtasks into standalone tickets, use change_issue_type instead of creating new issues; the keys stay the same.
- If no tool fits, do it with jira_request and the Jira Cloud REST API. Tell the user before changing anything with it. Once it works and is something the user is likely to need again, offer to save it with save_tool so it becomes a normal tool from then on.
- Descriptions and comments are plain text; only ``` code fences are formatted.
- Only delete issues when the user explicitly asks.
- If a tool says Jira is not connected, ask the user to run the login command it shows in their own terminal. Never ask for the API token in chat.";

fn negotiate_version(requested: &str) -> &'static str {
    SUPPORTED_VERSIONS
        .iter()
        .find(|v| **v == requested)
        .copied()
        .unwrap_or(SUPPORTED_VERSIONS[0])
}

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

fn text(t: String) -> Vec<Value> {
    vec![json!({"type": "text", "text": t})]
}

fn execute_tool(name: &str, args: &Value, is_read_only: bool) -> Result<Vec<Value>, String> {
    match name {
        "save_tool" => return crate::custom::save(args).map(text),
        "remove_tool" => return crate::custom::remove(args).map(text),
        _ => {}
    }
    let config = crate::config::load()?;
    match name {
        "list_projects" => crate::read::list_projects(&config, args).map(text),
        "jira_request" => crate::custom::jira_request(&config, args, is_read_only).map(text),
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
        _ => match crate::custom::find(name) {
            Some(def) => crate::custom::execute(&config, &def, args).map(text),
            None => Err(format!("Unknown tool: {name}")),
        },
    }
}

fn blocked_in_read_only(name: &str) -> bool {
    if tools::is_builtin(name) {
        return tools::is_write_tool(name);
    }
    crate::custom::find(name).is_none_or(|d| d["method"] != "GET")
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
            let requested = val
                .get("params")
                .and_then(|p| p.get("protocolVersion"))
                .and_then(|pv| pv.as_str())
                .unwrap_or_default();
            let proto = negotiate_version(requested);
            Some(
                json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "protocolVersion": proto,
                        "capabilities": {"tools": {"listChanged": true}},
                        "serverInfo": {
                            "name": "jira-lite",
                            "title": "Jira",
                            "version": env!("CARGO_PKG_VERSION")
                        },
                        "instructions": INSTRUCTIONS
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
        "resources/list" => Some(json!({"jsonrpc": "2.0", "id": id, "result": {"resources": []}}).to_string()),
        "resources/templates/list" => Some(json!({"jsonrpc": "2.0", "id": id, "result": {"resourceTemplates": []}}).to_string()),
        "prompts/list" => Some(json!({"jsonrpc": "2.0", "id": id, "result": {"prompts": []}}).to_string()),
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

            if !tools::is_valid_tool(name) || (is_read_only && blocked_in_read_only(name)) {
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
                execute_tool(&tool_name, &args, is_read_only)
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

fn tools_changed(request: &str, response: &str) -> bool {
    let req: Value = serde_json::from_str(request).unwrap_or(Value::Null);
    if req.get("method").and_then(|m| m.as_str()) != Some("tools/call") {
        return false;
    }
    let name = req.get("params").and_then(|p| p.get("name")).and_then(|n| n.as_str());
    if !matches!(name, Some("save_tool") | Some("remove_tool")) {
        return false;
    }
    let resp: Value = serde_json::from_str(response).unwrap_or(Value::Null);
    resp.get("result").and_then(|r| r.get("isError")).and_then(|e| e.as_bool()) == Some(false)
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

pub fn run(is_read_only: bool) {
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
            let mut out = resp;
            if tools_changed(trimmed, &out) {
                out.push('\n');
                out.push_str(&json!({"jsonrpc": "2.0", "method": "notifications/tools/list_changed"}).to_string());
            }
            if writeln!(stdout, "{out}").is_err() || stdout.flush().is_err() {
                break;
            }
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
    fn test_initialize_negotiates_version() {
        let known = "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{\"protocolVersion\":\"2025-03-26\"}}";
        let parsed: Value = serde_json::from_str(&handle_line(known, false).unwrap()).unwrap();
        assert_eq!(parsed["result"]["protocolVersion"], "2025-03-26");
        assert!(parsed["result"]["instructions"].as_str().unwrap().contains("transition_issue"));
        let unknown = "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{\"protocolVersion\":\"1999-01-01\"}}";
        let parsed: Value = serde_json::from_str(&handle_line(unknown, false).unwrap()).unwrap();
        assert_eq!(parsed["result"]["protocolVersion"], SUPPORTED_VERSIONS[0]);
    }

    #[test]
    fn test_empty_resource_and_prompt_lists() {
        let req = "{\"jsonrpc\":\"2.0\",\"id\":7,\"method\":\"prompts/list\"}";
        let parsed: Value = serde_json::from_str(&handle_line(req, false).unwrap()).unwrap();
        assert_eq!(parsed["result"]["prompts"], json!([]));
    }

    #[test]
    fn test_write_tool_blocked_in_read_only() {
        let req = "{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"tools/call\",\"params\":{\"name\":\"delete_issue\",\"arguments\":{}}}";
        let parsed: Value = serde_json::from_str(&handle_line(req, true).unwrap()).unwrap();
        assert_eq!(parsed["error"]["code"], -32602);
    }

    #[test]
    fn test_tools_list_counts() {
        let req = "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/list\"}";
        let resp_all = handle_line(req, false).unwrap();
        let parsed_all: Value = serde_json::from_str(&resp_all).unwrap();
        assert_eq!(parsed_all["result"]["tools"].as_array().unwrap().len(), 17);

        let resp_ro = handle_line(req, true).unwrap();
        let parsed_ro: Value = serde_json::from_str(&resp_ro).unwrap();
        assert_eq!(parsed_ro["result"]["tools"].as_array().unwrap().len(), 6);
    }
}
