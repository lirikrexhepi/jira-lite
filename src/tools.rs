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
    )
}

pub fn is_valid_tool(name: &str) -> bool {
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
                        "description": "Issue key, e.g. PHA-1311"
                    },
                    "comment_limit": {
                        "type": "integer",
                        "description": "Max comments to return (0-100, default 20)",
                        "minimum": 0,
                        "maximum": 100
                    }
                },
                "required": ["issue_key"],
                "additionalProperties": false
            },
            "annotations": {
                "readOnlyHint": true
            }
        }),
        json!({
            "name": "search",
            "description": "Search issues with JQL. Must be bounded, e.g. \"project = PHA AND status != Done\". Use currentUser() for me, \"sprint in openSprints()\" for the current sprint.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "jql": {
                        "type": "string",
                        "description": "JQL query string"
                    },
                    "limit": {
                        "type": "integer",
                        "description": "Max issues to return (1-50, default 20)",
                        "minimum": 1,
                        "maximum": 50
                    },
                    "next_page_token": {
                        "type": "string",
                        "description": "Token for next page of results"
                    }
                },
                "required": ["jql"],
                "additionalProperties": false
            },
            "annotations": {
                "readOnlyHint": true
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
                        "description": "Issue key, e.g. PHA-1311"
                    }
                },
                "required": ["issue_key"],
                "additionalProperties": false
            },
            "annotations": {
                "readOnlyHint": true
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
                "required": ["attachment_id"],
                "additionalProperties": false
            },
            "annotations": {
                "readOnlyHint": true
            }
        }),
    ];

    if is_read_only {
        return json!(read_tools);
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
                        "description": "Issue key, e.g. PHA-1311"
                    },
                    "body": {
                        "type": "string",
                        "description": "Comment text"
                    }
                },
                "required": ["issue_key", "body"],
                "additionalProperties": false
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
                        "description": "Issue key, e.g. PHA-1311"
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
                "required": ["issue_key", "comment_id", "body"],
                "additionalProperties": false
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
                        "description": "Issue key, e.g. PHA-1311"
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
                "required": ["issue_key"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "create_issue",
            "description": "Create a new Jira issue. It is put on the board automatically; pass backlog: true only when the user asks for the backlog. Set parent_key (e.g. PHA-1310) for the epic/parent.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "summary": {
                        "type": "string",
                        "description": "Issue summary"
                    },
                    "project_key": {
                        "type": "string",
                        "description": "Project key (defaults to JIRA_DEFAULT_PROJECT)"
                    },
                    "issue_type": {
                        "type": "string",
                        "description": "Issue type, e.g. Task, Bug (default Task)"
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
                "required": ["summary"],
                "additionalProperties": false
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
                        "description": "Issue key, e.g. PHA-1311"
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
                "required": ["issue_key", "transition"],
                "additionalProperties": false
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
                        "description": "Issue key, e.g. PHA-1311"
                    },
                    "assignee": {
                        "type": "string",
                        "description": "me, none/unassigned, email, display name, or accountId"
                    }
                },
                "required": ["issue_key", "assignee"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "move_to_board",
            "description": "Move issues from the backlog onto the project's board (Kanban backlog -> board).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "issue_keys": {
                        "type": "array",
                        "items": {"type": "string"},
                        "description": "Issue keys, e.g. [\"PHA-1369\"]"
                    },
                    "board_id": {
                        "type": "string",
                        "description": "Board id (defaults to JIRA_DEFAULT_BOARD or the project's first board)"
                    }
                },
                "required": ["issue_keys"],
                "additionalProperties": false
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
                        "description": "Issue keys, e.g. [\"PHA-1369\"]"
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
                "required": ["issue_keys", "issue_type"],
                "additionalProperties": false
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
                        "description": "Issue key, e.g. PHA-1311"
                    },
                    "confirmation": {
                        "type": "string",
                        "description": "Safety phrase required to confirm deletion. Must contain 'delete ticket <issue_key>'."
                    }
                },
                "required": ["issue_key", "confirmation"],
                "additionalProperties": false
            }
        }),
    ]);

    json!(all_tools)
}
