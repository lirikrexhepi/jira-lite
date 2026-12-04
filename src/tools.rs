use serde_json::{json, Value};

pub fn is_write_tool(name: &str) -> bool {
    matches!(
        name,
        "add_comment"
            | "edit_comment"
            | "update_issue"
            | "create_issue"
            | "transition_issue"
            | "assign_issue"
            | "move_to_board"
            | "change_issue_type"
            | "delete_issue"
            | "save_tool"
            | "remove_tool"
    )
}

pub fn is_valid_tool(name: &str) -> bool {
    is_builtin(name) || crate::custom::find(name).is_some()
}

pub fn is_builtin(name: &str) -> bool {
    matches!(
        name,
        "get_issue"
            | "search"
            | "get_transitions"
            | "get_attachment"
            | "add_comment"
            | "edit_comment"
            | "update_issue"
            | "create_issue"
            | "transition_issue"
            | "assign_issue"
            | "move_to_board"
            | "change_issue_type"
            | "delete_issue"
            | "list_projects"
            | "jira_request"
            | "save_tool"
            | "remove_tool"
    )
}

pub fn get_tools(is_read_only: bool) -> Value {
    let read_tools = vec![
        json!({
            "name": "get_issue",
            "description": "Get details, comments, subtasks and links for a Jira issue.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "issue_key": {
                        "type": "string",
                        "description": "Issue key, e.g. PROJ-123"
                    },
                    "comment_limit": {
                        "type": "integer",
                        "description": "Max comments to return (0-100, default 20)"
                    }
                },
                "required": ["issue_key"]
            }
        }),
        json!({
            "name": "search",
            "description": "Search issues with JQL. Must be bounded, e.g. \"project = PROJ AND status != Done\". Use currentUser() for me, \"sprint in openSprints()\" for the current sprint.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "jql": {
                        "type": "string",
                        "description": "JQL query string"
                    },
                    "limit": {
                        "type": "integer",
                        "description": "Max issues to return (1-50, default 20)"
                    },
                    "next_page_token": {
                        "type": "string",
                        "description": "Token for next page of results"
                    }
                },
                "required": ["jql"]
            }
        }),
        json!({
            "name": "get_transitions",
            "description": "Get available status transitions for a Jira issue.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "issue_key": {
                        "type": "string",
                        "description": "Issue key, e.g. PROJ-123"
                    }
                },
                "required": ["issue_key"]
            }
        }),
        json!({
            "name": "get_attachment",
            "description": "Download and view an image attachment by its ID.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "attachment_id": {
                        "type": "string",
                        "description": "Attachment ID (digits only)"
                    }
                },
                "required": ["attachment_id"]
            }
        }),
        json!({
            "name": "list_projects",
            "description": "List Jira projects with their keys and issue types (for example to check that Epic exists).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {
                        "type": "string",
                        "description": "Optional filter on project name or key"
                    }
                }
            }
        }),
        json!({
            "name": "jira_request",
            "description": "Call any Jira Cloud REST endpoint on the user's site, for things no other tool covers (issue links, due dates, components, sprints, worklogs, watchers, versions...). Paths start with /rest/, e.g. /rest/api/3/issueLink. Tell the user before changing anything with it.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "method": {
                        "type": "string",
                        "description": "GET, POST, PUT or DELETE (default GET)"
                    },
                    "path": {
                        "type": "string",
                        "description": "REST path without query string, e.g. /rest/api/3/issue/PROJ-123"
                    },
                    "query": {
                        "type": "string",
                        "description": "Query parameters, e.g. fields=summary&expand=names"
                    },
                    "body": {
                        "type": "string",
                        "description": "JSON request body as a string"
                    }
                },
                "required": ["path"]
            }
        }),
    ];

    if is_read_only {
        let mut tools: Vec<Value> = read_tools.into_iter().map(annotate).collect();
        tools.extend(
            crate::custom::load_all()
                .iter()
                .filter(|d| d["method"] == "GET")
                .map(crate::custom::to_mcp_tool),
        );
        return Value::Array(tools);
    }

    let mut all_tools = read_tools;
    all_tools.extend(vec![
        json!({
            "name": "add_comment",
            "description": "Add a comment to an issue. Plain text; only ``` code fences are formatted.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "issue_key": {
                        "type": "string",
                        "description": "Issue key, e.g. PROJ-123"
                    },
                    "body": {
                        "type": "string",
                        "description": "Comment text"
                    }
                },
                "required": ["issue_key", "body"]
            }
        }),
        json!({
            "name": "edit_comment",
            "description": "Edit an existing comment on an issue. Existing media is preserved.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "issue_key": {
                        "type": "string",
                        "description": "Issue key, e.g. PROJ-123"
                    },
                    "comment_id": {
                        "type": "string",
                        "description": "Comment ID (digits only)"
                    },
                    "body": {
                        "type": "string",
                        "description": "New comment text"
                    }
                },
                "required": ["issue_key", "comment_id", "body"]
            }
        }),
        json!({
            "name": "update_issue",
            "description": "Update issue fields (summary, description, priority, labels, parent/epic on board).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "issue_key": {
                        "type": "string",
                        "description": "Issue key, e.g. PROJ-123"
                    },
                    "summary": {
                        "type": "string",
                        "description": "New summary"
                    },
                    "description": {
                        "type": "string",
                        "description": "New description"
                    },
                    "priority": {
                        "type": "string",
                        "description": "Priority name, e.g. High, Medium, Low"
                    },
                    "labels_add": {
                        "type": "array",
                        "items": {"type": "string"},
                        "description": "Labels to add"
                    },
                    "labels_remove": {
                        "type": "array",
                        "items": {"type": "string"},
                        "description": "Labels to remove"
                    },
                    "parent_key": {
                        "type": "string",
                        "description": "Parent key to attach to an epic/parent on the board, or 'none' to detach"
                    }
                },
                "required": ["issue_key"]
            }
        }),
        json!({
            "name": "create_issue",
            "description": "Create a Jira issue in the default project unless project_key is set. Except on Scrum boards it is placed on the board instead of the backlog; pass backlog: true only when the user asks for the backlog. Set parent_key (e.g. PROJ-100) for the epic/parent.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "summary": {
                        "type": "string",
                        "description": "Issue summary"
                    },
                    "project_key": {
                        "type": "string",
                        "description": "Project key (defaults to the default project chosen at login)"
                    },
                    "issue_type": {
                        "type": "string",
                        "description": "Issue type, e.g. Task, Bug, Epic (default Task)"
                    },
                    "description": {
                        "type": "string",
                        "description": "Issue description"
                    },
                    "priority": {
                        "type": "string",
                        "description": "Priority name, e.g. High, Medium, Low"
                    },
                    "labels": {
                        "type": "array",
                        "items": {"type": "string"},
                        "description": "Labels"
                    },
                    "parent_key": {
                        "type": "string",
                        "description": "Parent issue key to place under an epic/parent on the board"
                    },
                    "backlog": {
                        "type": "boolean",
                        "description": "Keep the new issue in the backlog instead of the board (default false)"
                    }
                },
                "required": ["summary"]
            }
        }),
        json!({
            "name": "transition_issue",
            "description": "Transition an issue to a new status.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "issue_key": {
                        "type": "string",
                        "description": "Issue key, e.g. PROJ-123"
                    },
                    "transition": {
                        "type": "string",
                        "description": "Transition ID, transition name, or target status name"
                    },
                    "comment": {
                        "type": "string",
                        "description": "Optional comment to add after transitioning"
                    }
                },
                "required": ["issue_key", "transition"]
            }
        }),
        json!({
            "name": "assign_issue",
            "description": "Assign an issue to a user, me, or unassign it.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "issue_key": {
                        "type": "string",
                        "description": "Issue key, e.g. PROJ-123"
                    },
                    "assignee": {
                        "type": "string",
                        "description": "me, none/unassigned, email, display name, or accountId"
                    }
                },
                "required": ["issue_key", "assignee"]
            }
        }),
        json!({
            "name": "move_to_board",
            "description": "Move issues out of the backlog onto the board (Kanban and team-managed boards).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "issue_keys": {
                        "type": "array",
                        "items": {"type": "string"},
                        "description": "Issue keys, e.g. [\"PROJ-123\"]"
                    },
                    "board_id": {
                        "type": "string",
                        "description": "Board id (defaults to the configured board or the project's first board)"
                    }
                },
                "required": ["issue_keys"]
            }
        }),
        json!({
            "name": "change_issue_type",
            "description": "Change the type of one or more issues (e.g. Subtask to Task), keeping their keys; optionally set the parent/epic afterwards.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "issue_keys": {
                        "type": "array",
                        "items": {"type": "string"},
                        "description": "Issue keys, e.g. [\"PROJ-123\"]"
                    },
                    "issue_type": {
                        "type": "string",
                        "description": "Target issue type name, e.g. Task"
                    },
                    "parent_key": {
                        "type": "string",
                        "description": "Parent/epic key to set after the change (omit or 'none' to skip)"
                    }
                },
                "required": ["issue_keys", "issue_type"]
            }
        }),
        json!({
            "name": "delete_issue",
            "description": "Permanently delete an issue. Requires confirmation phrase containing 'delete ticket <issue_key>'.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "issue_key": {
                        "type": "string",
                        "description": "Issue key, e.g. PROJ-123"
                    },
                    "confirmation": {
                        "type": "string",
                        "description": "Safety phrase required to confirm deletion. Must contain 'delete ticket <issue_key>'."
                    }
                },
                "required": ["issue_key", "confirmation"]
            }
        }),
        json!({
            "name": "save_tool",
            "description": "Save a reusable custom tool that calls one Jira REST endpoint, so something done with jira_request becomes a normal tool next time. Use {{param}} placeholders in path, query and body. A value that is exactly \"{{param}}\" keeps its JSON type and is left out when the argument is missing; {{adf:param}} turns plain text into Jira rich text; {{default_project}} is the user's default project. Saving an existing name updates it. Example: name set_due_date, method PUT, path /rest/api/3/issue/{{issue_key}}, params {\"issue_key\":{\"type\":\"string\",\"required\":true},\"due_date\":{\"type\":\"string\",\"description\":\"YYYY-MM-DD\",\"required\":true}}, body {\"fields\":{\"duedate\":\"{{due_date}}\"}}",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": {
                        "type": "string",
                        "description": "snake_case tool name, e.g. link_issues"
                    },
                    "description": {
                        "type": "string",
                        "description": "What the tool does, written for an AI agent"
                    },
                    "method": {
                        "type": "string",
                        "description": "GET, POST, PUT or DELETE"
                    },
                    "path": {
                        "type": "string",
                        "description": "REST path template, e.g. /rest/api/3/issue/{{issue_key}}"
                    },
                    "params": {
                        "type": "string",
                        "description": "JSON object of parameters: {\"name\": {\"type\": \"string|integer|number|boolean|array\", \"description\": \"...\", \"required\": true}}"
                    },
                    "query": {
                        "type": "string",
                        "description": "Optional JSON object of query parameter templates"
                    },
                    "body": {
                        "type": "string",
                        "description": "Optional JSON body template"
                    }
                },
                "required": ["name", "description", "method", "path"]
            }
        }),
        json!({
            "name": "remove_tool",
            "description": "Remove a custom tool created with save_tool.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": {
                        "type": "string",
                        "description": "Custom tool name"
                    }
                },
                "required": ["name"]
            }
        }),
    ]);

    let mut tools: Vec<Value> = all_tools.into_iter().map(annotate).collect();
    tools.extend(crate::custom::load_all().iter().map(crate::custom::to_mcp_tool));
    Value::Array(tools)
}

fn annotate(mut tool: Value) -> Value {
    let name = tool.get("name").and_then(|n| n.as_str()).unwrap_or_default().to_string();
    let (title, read_only, destructive, idempotent) = match name.as_str() {
        "get_issue" => ("Get Jira issue", true, false, true),
        "search" => ("Search Jira issues", true, false, true),
        "get_transitions" => ("List status transitions", true, false, true),
        "get_attachment" => ("View attachment image", true, false, true),
        "add_comment" => ("Add comment", false, false, false),
        "edit_comment" => ("Edit comment", false, false, true),
        "update_issue" => ("Update issue", false, false, true),
        "create_issue" => ("Create issue", false, false, false),
        "transition_issue" => ("Change issue status", false, false, false),
        "assign_issue" => ("Assign issue", false, false, true),
        "move_to_board" => ("Move issues to board", false, false, true),
        "change_issue_type" => ("Change issue type", false, true, true),
        "delete_issue" => ("Delete issue", false, true, true),
        "list_projects" => ("List projects", true, false, true),
        "jira_request" => ("Call Jira REST API", false, true, false),
        "save_tool" => ("Save custom tool", false, false, true),
        "remove_tool" => ("Remove custom tool", false, true, true),
        _ => ("", false, true, false),
    };
    if let Some(obj) = tool.as_object_mut() {
        obj.insert("title".to_string(), json!(title));
        obj.insert(
            "annotations".to_string(),
            json!({
                "title": title,
                "readOnlyHint": read_only,
                "destructiveHint": destructive,
                "idempotentHint": idempotent,
                "openWorldHint": true
            }),
        );
    }
    tool
}

#[cfg(test)]
mod tests {
    use super::*;

    fn walk(v: &Value, bad: &mut Vec<String>) {
        match v {
            Value::Object(o) => {
                for (k, child) in o {
                    if ["additionalProperties", "minimum", "maximum", "$schema", "default"].contains(&k.as_str()) {
                        bad.push(k.clone());
                    }
                    walk(child, bad);
                }
            }
            Value::Array(a) => a.iter().for_each(|c| walk(c, bad)),
            _ => {}
        }
    }

    #[test]
    fn test_schemas_are_portable() {
        let tools = get_tools(false);
        for tool in tools.as_array().unwrap() {
            let mut bad = Vec::new();
            walk(&tool["inputSchema"], &mut bad);
            assert!(bad.is_empty(), "{} uses {:?}", tool["name"], bad);
            assert_eq!(tool["inputSchema"]["type"], "object");
            assert!(tool["annotations"]["readOnlyHint"].is_boolean());
            assert!(is_builtin(tool["name"].as_str().unwrap()));
        }
    }
}
