use crate::jira::JiraConfig;
use serde_json::{json, Value};

pub fn add_comment(config: &JiraConfig, args: &Value) -> Result<String, String> {
    let key = match args.get("issue_key").and_then(|v| v.as_str()) {
        Some(k) => k,
        None => return Err("Missing required argument: issue_key".to_string()),
    };
    let valid_key = crate::jira::validate_issue_key(key)?;
    let body_text = match args.get("body").and_then(|v| v.as_str()) {
        Some(b) if !b.trim().is_empty() => b,
        _ => return Err("Comment body must not be blank".to_string()),
    };
    let adf = crate::adf::text_to_adf(body_text);
    let payload = json!({"body": adf});
    let resp = crate::jira::jira_post(config, &format!("/rest/api/3/issue/{valid_key}/comment"), &payload)?;
    let comment_id = resp.get("id").and_then(|v| v.as_str()).unwrap_or("-");
    Ok(format!("Added comment {comment_id} to {valid_key}."))
}

pub fn edit_comment(config: &JiraConfig, args: &Value) -> Result<String, String> {
    let key = match args.get("issue_key").and_then(|v| v.as_str()) {
        Some(k) => k,
        None => return Err("Missing required argument: issue_key".to_string()),
    };
    let valid_key = crate::jira::validate_issue_key(key)?;
    let comment_id_raw = match args.get("comment_id").and_then(|v| v.as_str()) {
        Some(i) => i,
        None => return Err("Missing required argument: comment_id".to_string()),
    };
    let valid_comment_id = crate::jira::validate_digits_id(comment_id_raw, "comment_id")?;
    let body_text = match args.get("body").and_then(|v| v.as_str()) {
        Some(b) if !b.trim().is_empty() => b,
        _ => return Err("Comment body must not be blank".to_string()),
    };

    let old_comment = crate::jira::jira_get(config, &format!("/rest/api/3/issue/{valid_key}/comment/{valid_comment_id}"), &[])?;
    let old_body = match old_comment.get("body") {
        Some(b) => b.clone(),
        None => Value::Null,
    };
    let new_body = crate::adf::keep_media(&old_body, crate::adf::text_to_adf(body_text));
    let payload = json!({"body": new_body});
    crate::jira::jira_put(config, &format!("/rest/api/3/issue/{valid_key}/comment/{valid_comment_id}"), &payload)?;
    Ok(format!("Updated comment {valid_comment_id} on {valid_key}."))
}

pub fn update_issue(config: &JiraConfig, args: &Value) -> Result<String, String> {
    let key = match args.get("issue_key").and_then(|v| v.as_str()) {
        Some(k) => k,
        None => return Err("Missing required argument: issue_key".to_string()),
    };
    let valid_key = crate::jira::validate_issue_key(key)?;

    let summary_opt = args.get("summary").and_then(|v| v.as_str());
    let description_opt = args.get("description").and_then(|v| v.as_str());
    let priority_opt = args.get("priority").and_then(|v| v.as_str());
    let labels_add_opt = args.get("labels_add").and_then(|v| v.as_array());
    let labels_remove_opt = args.get("labels_remove").and_then(|v| v.as_array());
    let parent_key_opt = args.get("parent_key").and_then(|v| v.as_str());

    if summary_opt.is_none()
        && description_opt.is_none()
        && priority_opt.is_none()
        && labels_add_opt.is_none()
        && labels_remove_opt.is_none()
        && parent_key_opt.is_none()
    {
        return Err("Nothing to update.".to_string());
    }

    let mut fields = serde_json::Map::new();
    let mut updated_parts = Vec::new();

    if let Some(summary) = summary_opt {
        fields.insert("summary".to_string(), json!(summary));
        updated_parts.push("summary");
    }

    if let Some(desc) = description_opt {
        if desc.is_empty() {
            fields.insert("description".to_string(), Value::Null);
        } else {
            let current = crate::jira::jira_get(config, &format!("/rest/api/3/issue/{valid_key}"), &[("fields", "description")])?;
            let old_desc = match current.get("fields").and_then(|f| f.get("description")) {
                Some(d) => d.clone(),
                None => Value::Null,
            };
            let merged = crate::adf::keep_media(&old_desc, crate::adf::text_to_adf(desc));
            fields.insert("description".to_string(), merged);
        }
        updated_parts.push("description");
    }

    if let Some(priority) = priority_opt {
        fields.insert("priority".to_string(), json!({"name": priority}));
        updated_parts.push("priority");
    }

    if let Some(pk) = parent_key_opt {
        let trimmed_pk = pk.trim();
        if trimmed_pk.is_empty() || trimmed_pk.eq_ignore_ascii_case("none") || trimmed_pk.eq_ignore_ascii_case("null") {
            fields.insert("parent".to_string(), Value::Null);
        } else {
            let valid_parent = crate::jira::validate_issue_key(trimmed_pk)?;
            fields.insert("parent".to_string(), json!({"key": valid_parent}));
        }
        updated_parts.push("parent");
    }

    let mut update = serde_json::Map::new();
    let mut label_ops = Vec::new();
    if let Some(to_add) = labels_add_opt {
        for l in to_add {
            if let Some(s) = l.as_str() {
                label_ops.push(json!({"add": s}));
            }
        }
    }
    if let Some(to_remove) = labels_remove_opt {
        for l in to_remove {
            if let Some(s) = l.as_str() {
                label_ops.push(json!({"remove": s}));
            }
        }
    }
    if !label_ops.is_empty() {
        update.insert("labels".to_string(), Value::Array(label_ops));
        updated_parts.push("labels");
    }

    let mut payload = serde_json::Map::new();
    if !fields.is_empty() {
        payload.insert("fields".to_string(), Value::Object(fields));
    }
    if !update.is_empty() {
        payload.insert("update".to_string(), Value::Object(update));
    }

    crate::jira::jira_put(config, &format!("/rest/api/3/issue/{valid_key}"), &Value::Object(payload))?;
    Ok(format!("Updated {valid_key}: {}.", updated_parts.join(", ")))
}

pub fn create_issue(config: &JiraConfig, args: &Value) -> Result<String, String> {
    let summary = match args.get("summary").and_then(|v| v.as_str()) {
        Some(s) if !s.trim().is_empty() => s.trim(),
        _ => return Err("Missing required argument: summary".to_string()),
    };

    let project_key = match args.get("project_key").and_then(|v| v.as_str()) {
        Some(p) if !p.trim().is_empty() => p.trim().to_uppercase(),
        _ => match &config.default_project {
            Some(dp) => dp.clone(),
            None => return Err("Missing project key and JIRA_DEFAULT_PROJECT is not set.".to_string()),
        },
    };

    let issue_type = match args.get("issue_type").and_then(|v| v.as_str()) {
        Some(it) if !it.trim().is_empty() => it.trim(),
        _ => "Task",
    };

    let mut fields = serde_json::Map::new();
    fields.insert("project".to_string(), json!({"key": project_key}));
    fields.insert("issuetype".to_string(), json!({"name": issue_type}));
    fields.insert("summary".to_string(), json!(summary));

    if let Some(desc) = args.get("description").and_then(|v| v.as_str()) {
        if !desc.trim().is_empty() {
            fields.insert("description".to_string(), crate::adf::text_to_adf(desc));
        }
    }

    if let Some(priority) = args.get("priority").and_then(|v| v.as_str()) {
        if !priority.trim().is_empty() {
            fields.insert("priority".to_string(), json!({"name": priority}));
        }
    }

    if let Some(labels) = args.get("labels").and_then(|v| v.as_array()) {
        fields.insert("labels".to_string(), json!(labels));
    }

    if let Some(parent_key_raw) = args.get("parent_key").and_then(|v| v.as_str()) {
        let valid_parent = crate::jira::validate_issue_key(parent_key_raw)?;
        fields.insert("parent".to_string(), json!({"key": valid_parent}));
    }

    let payload = json!({"fields": Value::Object(fields)});
    let resp = crate::jira::jira_post(config, "/rest/api/3/issue", &payload)?;
    let created_key = resp.get("key").and_then(|v| v.as_str()).unwrap_or("-");
    let link = format!("{}/browse/{created_key}", config.url);
    if args.get("backlog").and_then(|v| v.as_bool()).unwrap_or(false) || created_key == "-" {
        return Ok(format!("Created {created_key} in the backlog: {link}"));
    }
    let board = match &config.default_board {
        Some(id) => Some(id.clone()),
        None => match project_board(config, &project_key) {
            Ok(Some((id, kind))) if kind != "scrum" => Some(id),
            _ => None,
        },
    };
    let board = match board {
        Some(b) => b,
        None => return Ok(format!("Created {created_key}: {link}")),
    };
    match put_on_board(config, &project_key, Some(board), &[created_key.to_string()]) {
        Ok(board) => Ok(format!("Created {created_key} on board {board}: {link}")),
        Err(e) => Ok(format!("Created {created_key}: {link} (it may still be in the backlog; moving it to the board failed: {e})")),
    }
}

fn project_board(config: &JiraConfig, project_key: &str) -> Result<Option<(String, String)>, String> {
    let resp = crate::jira::jira_get(config, "/rest/agile/1.0/board", &[("projectKeyOrId", project_key), ("maxResults", "1")])?;
    let board = resp.get("values").and_then(|v| v.as_array()).and_then(|v| v.first());
    Ok(board.and_then(|b| {
        let id = b.get("id").and_then(|id| id.as_u64())?.to_string();
        let kind = b.get("type").and_then(|t| t.as_str()).unwrap_or_default().to_lowercase();
        Some((id, kind))
    }))
}

fn project_board_id(config: &JiraConfig, project_key: &str) -> Result<String, String> {
    if let Some(id) = &config.default_board {
        return crate::jira::validate_digits_id(id, "default board");
    }
    project_board(config, project_key)?
        .map(|(id, _)| id)
        .ok_or_else(|| format!("No board found for project {project_key}"))
}

fn put_on_board(config: &JiraConfig, project_key: &str, board_id: Option<String>, keys: &[String]) -> Result<String, String> {
    let board = match board_id {
        Some(id) => crate::jira::validate_digits_id(&id, "board id")?,
        None => project_board_id(config, project_key)?,
    };
    crate::jira::jira_post(config, &format!("/rest/agile/1.0/board/{board}/issue"), &json!({"issues": keys}))?;
    Ok(board)
}

pub fn move_to_board(config: &JiraConfig, args: &Value) -> Result<String, String> {
    let raw = match args.get("issue_keys").and_then(|v| v.as_array()) {
        Some(list) if !list.is_empty() => list,
        _ => return Err("Missing required argument: issue_keys".to_string()),
    };
    if raw.len() > 50 {
        return Err("At most 50 issues per call".to_string());
    }
    let mut keys = Vec::with_capacity(raw.len());
    for value in raw {
        let key = value.as_str().ok_or_else(|| "issue_keys must be strings".to_string())?;
        keys.push(crate::jira::validate_issue_key(key)?);
    }
    let board_id = match args.get("board_id").and_then(|v| v.as_str()) {
        Some(id) if !id.trim().is_empty() => Some(crate::jira::validate_digits_id(id, "board_id")?),
        _ => None,
    };
    let project_key = keys[0].split('-').next().unwrap_or_default().to_string();
    let board = put_on_board(config, &project_key, board_id, &keys)?;
    Ok(format!("Moved {} to board {board}.", keys.join(", ")))
}

fn move_mapping_key(project_key: &str, type_id: &str) -> String {
    format!("{project_key},{type_id}")
}

fn build_move_body(project_key: &str, type_id: &str, keys: &[String]) -> Value {
    json!({
        "sendBulkNotification": false,
        "targetToSourcesMapping": {
            move_mapping_key(project_key, type_id): {
                "inferClassificationDefaults": true,
                "inferFieldDefaults": true,
                "inferStatusDefaults": true,
                "inferSubtaskTypeDefault": true,
                "issueIdsOrKeys": keys
            }
        }
    })
}

fn resolve_issue_type_id(config: &JiraConfig, project_key: &str, name: &str) -> Result<String, String> {
    let resp = crate::jira::jira_get(config, &format!("/rest/api/3/issue/createmeta/{project_key}/issuetypes"), &[])?;
    let list = resp
        .get("issueTypes")
        .or_else(|| resp.get("values"))
        .and_then(|v| v.as_array())
        .ok_or_else(|| "No issue types returned from Jira".to_string())?;
    let target = name.trim().to_lowercase();
    let mut names = Vec::new();
    for t in list {
        let t_name = t.get("name").and_then(|v| v.as_str()).unwrap_or_default();
        if t_name.to_lowercase() == target {
            if let Some(id) = t.get("id").and_then(|v| v.as_str()) {
                return Ok(id.to_string());
            }
        }
        names.push(t_name.to_string());
    }
    Err(format!("Unknown issue type '{}' for project {project_key}. Available: {}", name.trim(), names.join(", ")))
}

fn wait_for_bulk_task(config: &JiraConfig, task_id: &str) -> Result<(), String> {
    let mut last = Value::Null;
    for _ in 0..60 {
        let resp = crate::jira::jira_get(config, &format!("/rest/api/3/bulk/queue/{task_id}"), &[])?;
        let status = resp.get("status").and_then(|v| v.as_str()).unwrap_or_default().to_string();
        match status.as_str() {
            "COMPLETE" => {
                let failed = resp.get("failedAccessibleIssues").cloned().unwrap_or(Value::Null);
                let empty = match &failed {
                    Value::Null => true,
                    Value::Object(o) => o.is_empty(),
                    Value::Array(a) => a.is_empty(),
                    _ => false,
                };
                if empty {
                    return Ok(());
                }
                return Err(format!("Issue type change failed for: {failed}"));
            }
            "FAILED" | "CANCELLED" | "DEAD" => {
                return Err(format!("Issue type change {status}: {resp}"));
            }
            _ => {}
        }
        last = resp;
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    Err(format!("Timed out waiting for bulk task {task_id}: {last}"))
}

pub fn change_issue_type(config: &JiraConfig, args: &Value) -> Result<String, String> {
    let raw = match args.get("issue_keys").and_then(|v| v.as_array()) {
        Some(list) if !list.is_empty() => list,
        _ => return Err("Missing required argument: issue_keys".to_string()),
    };
    if raw.len() > 50 {
        return Err("At most 50 issues per call".to_string());
    }
    let mut keys = Vec::with_capacity(raw.len());
    for value in raw {
        let key = value.as_str().ok_or_else(|| "issue_keys must be strings".to_string())?;
        keys.push(crate::jira::validate_issue_key(key)?);
    }
    let type_name = match args.get("issue_type").and_then(|v| v.as_str()) {
        Some(t) if !t.trim().is_empty() => t.trim(),
        _ => return Err("Missing required argument: issue_type".to_string()),
    };
    let parent = match args.get("parent_key").and_then(|v| v.as_str()) {
        Some(p) if !p.trim().is_empty() && !p.trim().eq_ignore_ascii_case("none") => {
            Some(crate::jira::validate_issue_key(p)?)
        }
        _ => None,
    };
    let project_key = keys[0].split('-').next().unwrap_or_default().to_string();
    if keys.iter().any(|k| k.split('-').next().unwrap_or_default() != project_key) {
        return Err("All issues must belong to the same project".to_string());
    }
    let type_id = resolve_issue_type_id(config, &project_key, type_name)?;
    let body = build_move_body(&project_key, &type_id, &keys);
    let resp = crate::jira::jira_post(config, "/rest/api/3/bulk/issues/move", &body)?;
    let task_id = resp
        .get("taskId")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "No taskId returned from Jira".to_string())?
        .to_string();
    wait_for_bulk_task(config, &task_id)?;
    if let Some(parent_key) = &parent {
        for key in &keys {
            crate::jira::jira_put(
                config,
                &format!("/rest/api/3/issue/{key}"),
                &json!({"fields": {"parent": {"key": parent_key}}}),
            )
            .map_err(|e| format!("Changed type but failed to set parent of {key}: {e}"))?;
        }
    }
    let parent_text = parent.as_deref().unwrap_or("unchanged");
    let lines: Vec<String> = keys
        .iter()
        .map(|k| format!("{k}: type {type_name}, parent {parent_text}"))
        .collect();
    Ok(lines.join("\n"))
}

pub fn transition_issue(config: &JiraConfig, args: &Value) -> Result<String, String> {
    let key = match args.get("issue_key").and_then(|v| v.as_str()) {
        Some(k) => k,
        None => return Err("Missing required argument: issue_key".to_string()),
    };
    let valid_key = crate::jira::validate_issue_key(key)?;
    let transition_input = match args.get("transition").and_then(|v| v.as_str()) {
        Some(t) if !t.trim().is_empty() => t.trim(),
        _ => return Err("Missing required argument: transition".to_string()),
    };

    let resp = crate::jira::jira_get(config, &format!("/rest/api/3/issue/{valid_key}/transitions"), &[])?;
    let transitions = match resp.get("transitions").and_then(|v| v.as_array()) {
        Some(arr) => arr,
        None => return Err("No transitions returned from Jira".to_string()),
    };

    let mut matched: Option<(String, String, String)> = None;
    let target = transition_input.to_lowercase();

    for t in transitions {
        let t_id = match t.get("id").and_then(|v| v.as_str()) {
            Some(i) => i,
            None => continue,
        };
        if t_id.to_lowercase() == target {
            let t_name = t.get("name").and_then(|v| v.as_str()).unwrap_or(t_id);
            let to_name = t.get("to").and_then(|to| to.get("name")).and_then(|v| v.as_str()).unwrap_or("-");
            matched = Some((t_id.to_string(), t_name.to_string(), to_name.to_string()));
            break;
        }
    }

    if matched.is_none() {
        for t in transitions {
            let t_name = match t.get("name").and_then(|v| v.as_str()) {
                Some(n) => n,
                None => continue,
            };
            if t_name.to_lowercase() == target {
                let t_id = t.get("id").and_then(|v| v.as_str()).unwrap_or("-");
                let to_name = t.get("to").and_then(|to| to.get("name")).and_then(|v| v.as_str()).unwrap_or("-");
                matched = Some((t_id.to_string(), t_name.to_string(), to_name.to_string()));
                break;
            }
        }
    }

    if matched.is_none() {
        for t in transitions {
            let to_name = match t.get("to").and_then(|to| to.get("name")).and_then(|v| v.as_str()) {
                Some(n) => n,
                None => continue,
            };
            if to_name.to_lowercase() == target {
                let t_id = t.get("id").and_then(|v| v.as_str()).unwrap_or("-");
                let t_name = t.get("name").and_then(|v| v.as_str()).unwrap_or(t_id);
                matched = Some((t_id.to_string(), t_name.to_string(), to_name.to_string()));
                break;
            }
        }
    }

    let (trans_id, trans_name, to_status) = match matched {
        Some(m) => m,
        None => {
            let mut avail = Vec::new();
            for t in transitions {
                let id = t.get("id").and_then(|v| v.as_str()).unwrap_or("-");
                let name = t.get("name").and_then(|v| v.as_str()).unwrap_or("-");
                let to = t.get("to").and_then(|to| to.get("name")).and_then(|v| v.as_str()).unwrap_or("-");
                avail.push(format!("{id} {name} → {to}"));
            }
            return Err(format!("No transition \"{transition_input}\". Available: {}", avail.join("; ")));
        }
    };

    let payload = json!({"transition": {"id": trans_id}});
    crate::jira::jira_post(config, &format!("/rest/api/3/issue/{valid_key}/transitions"), &payload)?;

    let moved = format!("Moved {valid_key} to {to_status} via \"{trans_name}\".");
    if let Some(comment) = args.get("comment").and_then(|v| v.as_str()) {
        if !comment.trim().is_empty() {
            let c_body = crate::adf::text_to_adf(comment);
            if let Err(e) = crate::jira::jira_post(config, &format!("/rest/api/3/issue/{valid_key}/comment"), &json!({"body": c_body})) {
                return Ok(format!("{moved} The comment was not added: {e}"));
            }
            return Ok(format!("{moved} Comment added."));
        }
    }

    Ok(moved)
}

pub fn assign_issue(config: &JiraConfig, args: &Value) -> Result<String, String> {
    let key = match args.get("issue_key").and_then(|v| v.as_str()) {
        Some(k) => k,
        None => return Err("Missing required argument: issue_key".to_string()),
    };
    let valid_key = crate::jira::validate_issue_key(key)?;
    let assignee_input = match args.get("assignee").and_then(|v| v.as_str()) {
        Some(a) if !a.trim().is_empty() => a.trim(),
        _ => return Err("Missing required argument: assignee".to_string()),
    };

    let lower = assignee_input.to_lowercase();
    let (account_id, display_name): (Option<String>, String) = if lower == "none" || lower == "unassigned" {
        (None, "Unassigned".to_string())
    } else if lower == "me" {
        let me = crate::jira::jira_get(config, "/rest/api/3/myself", &[])?;
        let id = match me.get("accountId").and_then(|v| v.as_str()) {
            Some(i) => i.to_string(),
            None => return Err("Failed to retrieve current user accountId".to_string()),
        };
        let name = match me.get("displayName").and_then(|v| v.as_str()) {
            Some(n) => n.to_string(),
            None => "me".to_string(),
        };
        (Some(id), name)
    } else if assignee_input.contains(':') && !assignee_input.contains(' ') {
        (Some(assignee_input.to_string()), assignee_input.to_string())
    } else {
        let users = crate::jira::jira_get(
            config,
            "/rest/api/3/user/assignable/search",
            &[("issueKey", &valid_key), ("query", assignee_input)],
        )?;
        let user_list = match users.as_array() {
            Some(arr) => arr,
            None => return Err("Invalid user search response from Jira".to_string()),
        };

        let mut exact_match: Option<(String, String)> = None;
        for u in user_list {
            let email = u.get("emailAddress").and_then(|v| v.as_str()).unwrap_or("");
            let d_name = u.get("displayName").and_then(|v| v.as_str()).unwrap_or("");
            if email.to_lowercase() == lower || d_name.to_lowercase() == lower {
                if let Some(id) = u.get("accountId").and_then(|v| v.as_str()) {
                    exact_match = Some((id.to_string(), d_name.to_string()));
                    break;
                }
            }
        }

        if let Some(m) = exact_match {
            (Some(m.0), m.1)
        } else if user_list.len() == 1 {
            let u = &user_list[0];
            let id = match u.get("accountId").and_then(|v| v.as_str()) {
                Some(i) => i.to_string(),
                None => return Err("User accountId is missing".to_string()),
            };
            let d_name = match u.get("displayName").and_then(|v| v.as_str()) {
                Some(n) => n.to_string(),
                None => id.clone(),
            };
            (Some(id), d_name)
        } else {
            let mut candidates = Vec::new();
            for u in user_list.iter().take(10) {
                let name = u.get("displayName").and_then(|v| v.as_str()).unwrap_or("-");
                let id = u.get("accountId").and_then(|v| v.as_str()).unwrap_or("-");
                candidates.push(format!("{name} ({id})"));
            }
            if candidates.is_empty() {
                return Err(format!("No assignable user found matching \"{assignee_input}\"."));
            }
            return Err(format!("Cannot resolve unique assignee \"{assignee_input}\". Candidates: {}", candidates.join("; ")));
        }
    };

    let payload = match account_id {
        Some(ref id) => json!({"accountId": id}),
        None => json!({"accountId": Value::Null}),
    };
    crate::jira::jira_put(config, &format!("/rest/api/3/issue/{valid_key}/assignee"), &payload)?;

    if account_id.is_none() {
        Ok(format!("Unassigned {valid_key}."))
    } else {
        Ok(format!("Assigned {valid_key} to {display_name}."))
    }
}

pub fn delete_issue(config: &JiraConfig, args: &Value) -> Result<String, String> {
    let key = match args.get("issue_key").and_then(|v| v.as_str()) {
        Some(k) => k,
        None => return Err("Missing required argument: issue_key".to_string()),
    };
    let valid_key = crate::jira::validate_issue_key(key)?;
    let confirmation = match args.get("confirmation").and_then(|v| v.as_str()) {
        Some(c) if !c.trim().is_empty() => c.trim(),
        _ => return Err(format!("Missing required confirmation sentence. Must contain: 'delete ticket {valid_key}'")),
    };

    let required_phrase = format!("delete ticket {}", valid_key.to_lowercase());
    if !confirmation.to_lowercase().contains(&required_phrase) {
        return Err(format!(
            "Safety check failed: confirmation sentence must explicitly contain 'delete ticket {valid_key}'. Provided: \"{confirmation}\""
        ));
    }

    crate::jira::jira_delete(config, &format!("/rest/api/3/issue/{valid_key}"))?;
    Ok(format!("Deleted {valid_key}."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_move_body_mapping_key() {
        let keys = vec!["PROJ-1".to_string(), "PROJ-2".to_string()];
        assert_eq!(move_mapping_key("PROJ", "10029"), "PROJ,10029");
        let body = build_move_body("PROJ", "10029", &keys);
        assert_eq!(body["sendBulkNotification"], false);
        let entry = &body["targetToSourcesMapping"]["PROJ,10029"];
        assert_eq!(entry["issueIdsOrKeys"], json!(["PROJ-1", "PROJ-2"]));
        assert_eq!(entry["inferStatusDefaults"], true);
        assert_eq!(entry["inferSubtaskTypeDefault"], true);
    }
}
