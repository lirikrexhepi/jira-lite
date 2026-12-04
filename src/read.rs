use crate::jira::JiraConfig;
use serde_json::{json, Value};

fn format_date(s: &str) -> String {
    if s.len() >= 16 {
        s[..16].replace('T', " ")
    } else if !s.is_empty() {
        s.to_string()
    } else {
        "-".to_string()
    }
}

pub fn get_issue(config: &JiraConfig, args: &Value) -> Result<String, String> {
    let key = match args.get("issue_key").and_then(|v| v.as_str()) {
        Some(k) => k,
        None => return Err("Missing required argument: issue_key".to_string()),
    };
    let valid_key = crate::jira::validate_issue_key(key)?;
    let comment_limit = match args.get("comment_limit").and_then(|v| v.as_i64()) {
        Some(l) if (0..=100).contains(&l) => l,
        _ => 20,
    };

    let fields_query = "summary,status,issuetype,priority,assignee,reporter,labels,created,updated,parent,description,attachment,issuelinks,subtasks";
    let resp = crate::jira::jira_get(
        config,
        &format!("/rest/api/3/issue/{valid_key}"),
        &[("fields", fields_query)],
    )?;

    let fields = match resp.get("fields") {
        Some(f) => f,
        None => return Err("Missing fields in Jira response".to_string()),
    };

    let summary = fields.get("summary").and_then(|v| v.as_str()).unwrap_or("-");
    let status = fields.get("status").and_then(|st| st.get("name")).and_then(|v| v.as_str()).unwrap_or("-");
    let issue_type = fields.get("issuetype").and_then(|it| it.get("name")).and_then(|v| v.as_str()).unwrap_or("-");
    let priority = fields.get("priority").and_then(|p| p.get("name")).and_then(|v| v.as_str()).unwrap_or("-");
    let assignee = fields.get("assignee").and_then(|a| a.get("displayName")).and_then(|v| v.as_str()).unwrap_or("Unassigned");
    let reporter = fields.get("reporter").and_then(|r| r.get("displayName")).and_then(|v| v.as_str()).unwrap_or("-");
    let created = format_date(fields.get("created").and_then(|v| v.as_str()).unwrap_or_default());
    let updated = format_date(fields.get("updated").and_then(|v| v.as_str()).unwrap_or_default());

    let mut out = String::new();
    out.push_str(&format!("{valid_key}: {summary}\n"));
    out.push_str(&format!("Type: {issue_type} | Status: {status} | Priority: {priority}\n"));
    out.push_str(&format!("Assignee: {assignee} | Reporter: {reporter}\n"));

    let labels_list: Vec<&str> = match fields.get("labels").and_then(|v| v.as_array()) {
        Some(arr) => arr.iter().filter_map(|v| v.as_str()).collect(),
        None => Vec::new(),
    };
    let labels_str = labels_list.join(", ");
    let parent_str = if let Some(parent) = fields.get("parent") {
        let p_key = parent.get("key").and_then(|v| v.as_str()).unwrap_or_default();
        let p_summary = parent.get("fields").and_then(|f| f.get("summary")).and_then(|v| v.as_str()).unwrap_or_default();
        if !p_key.is_empty() {
            Some(format!("{p_key} {p_summary}"))
        } else {
            None
        }
    } else {
        None
    };

    let mut meta_parts = Vec::new();
    if !labels_str.is_empty() {
        meta_parts.push(format!("Labels: {labels_str}"));
    }
    if let Some(p) = parent_str {
        meta_parts.push(format!("Parent: {p}"));
    }
    if !meta_parts.is_empty() {
        out.push_str(&meta_parts.join(" | "));
        out.push('\n');
    }

    out.push_str(&format!("Created: {created} | Updated: {updated}\n"));
    out.push_str(&format!("URL: {}/browse/{valid_key}\n", config.url));

    if let Some(desc) = fields.get("description") {
        let desc_text = crate::adf::adf_to_text(desc);
        if !desc_text.is_empty() {
            out.push_str(&format!("\nDescription:\n{desc_text}\n"));
        }
    }

    if let Some(subtasks) = fields.get("subtasks").and_then(|v| v.as_array()) {
        let mut sub_lines = Vec::new();
        for st in subtasks {
            let k = st.get("key").and_then(|v| v.as_str()).unwrap_or("-");
            let s = st.get("fields").and_then(|f| f.get("status")).and_then(|st| st.get("name")).and_then(|v| v.as_str()).unwrap_or("-");
            let sm = st.get("fields").and_then(|f| f.get("summary")).and_then(|v| v.as_str()).unwrap_or_default();
            sub_lines.push(format!("- {k} [{s}] {sm}"));
        }
        if !sub_lines.is_empty() {
            out.push_str(&format!("\nSubtasks:\n{}\n", sub_lines.join("\n")));
        }
    }

    if let Some(links) = fields.get("issuelinks").and_then(|v| v.as_array()) {
        let mut link_lines = Vec::new();
        for link in links {
            let type_obj = link.get("type");
            if let Some(outward) = link.get("outwardIssue") {
                let rel = type_obj.and_then(|t| t.get("outward")).and_then(|v| v.as_str()).unwrap_or("relates to");
                let k = outward.get("key").and_then(|v| v.as_str()).unwrap_or("-");
                let s = outward.get("fields").and_then(|f| f.get("status")).and_then(|st| st.get("name")).and_then(|v| v.as_str()).unwrap_or("-");
                let sm = outward.get("fields").and_then(|f| f.get("summary")).and_then(|v| v.as_str()).unwrap_or_default();
                link_lines.push(format!("- {rel} {k} [{s}] {sm}"));
            } else if let Some(inward) = link.get("inwardIssue") {
                let rel = type_obj.and_then(|t| t.get("inward")).and_then(|v| v.as_str()).unwrap_or("relates to");
                let k = inward.get("key").and_then(|v| v.as_str()).unwrap_or("-");
                let s = inward.get("fields").and_then(|f| f.get("status")).and_then(|st| st.get("name")).and_then(|v| v.as_str()).unwrap_or("-");
                let sm = inward.get("fields").and_then(|f| f.get("summary")).and_then(|v| v.as_str()).unwrap_or_default();
                link_lines.push(format!("- {rel} {k} [{s}] {sm}"));
            }
        }
        if !link_lines.is_empty() {
            out.push_str(&format!("\nLinks:\n{}\n", link_lines.join("\n")));
        }
    }

    if let Some(attachments) = fields.get("attachment").and_then(|v| v.as_array()) {
        let mut att_lines = Vec::new();
        for att in attachments {
            let id = att.get("id").and_then(|v| v.as_str()).unwrap_or("-");
            let fn_name = att.get("filename").and_then(|v| v.as_str()).unwrap_or("-");
            let mime = att.get("mimeType").and_then(|v| v.as_str()).unwrap_or("-");
            let size = att.get("size").and_then(|v| v.as_u64()).unwrap_or_default();
            let size_kb = size / 1024;
            att_lines.push(format!("- {id} {fn_name} ({mime}, {size_kb} KB)"));
        }
        if !att_lines.is_empty() {
            out.push_str(&format!("\nAttachments:\n{}\n", att_lines.join("\n")));
        }
    }

    if comment_limit > 0 {
        let limit_str = comment_limit.to_string();
        let comments_val = crate::jira::jira_get(
            config,
            &format!("/rest/api/3/issue/{valid_key}/comment"),
            &[("orderBy", "-created"), ("maxResults", &limit_str)],
        )?;
        let total = comments_val.get("total").and_then(|v| v.as_u64()).unwrap_or_default();
        if let Some(mut comments) = comments_val.get("comments").and_then(|v| v.as_array()).cloned() {
            if !comments.is_empty() {
                comments.reverse();
                let showing = comments.len();
                let mut comment_blocks = Vec::new();
                for c in comments {
                    let c_id = c.get("id").and_then(|v| v.as_str()).unwrap_or("-");
                    let author = c.get("author").and_then(|a| a.get("displayName")).and_then(|v| v.as_str()).unwrap_or("-");
                    let c_created = format_date(c.get("created").and_then(|v| v.as_str()).unwrap_or_default());
                    let body = match c.get("body") {
                        Some(b) => crate::adf::adf_to_text(b),
                        None => String::new(),
                    };
                    comment_blocks.push(format!("[{c_id}] {author}, {c_created}:\n{body}"));
                }
                out.push_str(&format!(
                    "\nComments (showing {showing} of {total}, oldest first):\n{}\n",
                    comment_blocks.join("\n\n")
                ));
            }
        }
    }

    Ok(out.trim().to_string())
}

pub fn search(config: &JiraConfig, args: &Value) -> Result<String, String> {
    let jql = match args.get("jql").and_then(|v| v.as_str()) {
        Some(s) if !s.trim().is_empty() => s.trim(),
        _ => return Err("Missing required argument: jql".to_string()),
    };
    let limit = match args.get("limit").and_then(|v| v.as_i64()) {
        Some(l) if (1..=50).contains(&l) => l,
        _ => 20,
    };
    let mut payload = json!({
        "jql": jql,
        "maxResults": limit,
        "fields": ["summary", "status", "assignee", "priority", "issuetype", "updated"]
    });
    if let Some(token) = args.get("next_page_token").and_then(|v| v.as_str()) {
        if !token.is_empty() {
            if let Some(obj) = payload.as_object_mut() {
                obj.insert("nextPageToken".to_string(), json!(token));
            }
        }
    }
    let resp = crate::jira::jira_post(config, "/rest/api/3/search/jql", &payload)?;
    let issues = match resp.get("issues").and_then(|v| v.as_array()) {
        Some(arr) => arr,
        None => return Ok("No issues found.".to_string()),
    };
    if issues.is_empty() {
        return Ok("No issues found.".to_string());
    }
    let mut lines = Vec::new();
    for issue in issues {
        let key = issue.get("key").and_then(|v| v.as_str()).unwrap_or("-");
        let status = issue.get("fields").and_then(|f| f.get("status")).and_then(|st| st.get("name")).and_then(|v| v.as_str()).unwrap_or("-");
        let issuetype = issue.get("fields").and_then(|f| f.get("issuetype")).and_then(|it| it.get("name")).and_then(|v| v.as_str()).unwrap_or("-");
        let assignee = issue.get("fields").and_then(|f| f.get("assignee")).and_then(|a| a.get("displayName")).and_then(|v| v.as_str()).unwrap_or("Unassigned");
        let priority = issue.get("fields").and_then(|f| f.get("priority")).and_then(|p| p.get("name")).and_then(|v| v.as_str()).unwrap_or("-");
        let updated_raw = issue.get("fields").and_then(|f| f.get("updated")).and_then(|v| v.as_str()).unwrap_or("-");
        let updated_date = if updated_raw.len() >= 10 {
            &updated_raw[..10]
        } else {
            updated_raw
        };
        let summary = issue.get("fields").and_then(|f| f.get("summary")).and_then(|v| v.as_str()).unwrap_or_default();
        lines.push(format!("{key} [{status}] {issuetype} · {assignee} · {priority} · {updated_date} · {summary}"));
    }
    let is_last = resp.get("isLast").and_then(|v| v.as_bool()).unwrap_or_default();
    if !is_last {
        if let Some(token) = resp.get("nextPageToken").and_then(|v| v.as_str()) {
            if !token.is_empty() {
                lines.push(format!("More: next_page_token={token}"));
            }
        }
    }
    Ok(lines.join("\n"))
}

pub fn get_transitions(config: &JiraConfig, args: &Value) -> Result<String, String> {
    let key = match args.get("issue_key").and_then(|v| v.as_str()) {
        Some(k) => k,
        None => return Err("Missing required argument: issue_key".to_string()),
    };
    let valid_key = crate::jira::validate_issue_key(key)?;
    let resp = crate::jira::jira_get(config, &format!("/rest/api/3/issue/{valid_key}/transitions"), &[])?;
    let transitions = match resp.get("transitions").and_then(|v| v.as_array()) {
        Some(arr) => arr,
        None => return Ok(String::new()),
    };
    let mut lines = Vec::new();
    for t in transitions {
        let id = t.get("id").and_then(|v| v.as_str()).unwrap_or("-");
        let name = t.get("name").and_then(|v| v.as_str()).unwrap_or("-");
        let to = t.get("to").and_then(|to| to.get("name")).and_then(|v| v.as_str()).unwrap_or("-");
        lines.push(format!("- {id}: {name} → {to}"));
    }
    Ok(lines.join("\n"))
}

pub fn list_projects(config: &JiraConfig, args: &Value) -> Result<String, String> {
    let mut params = vec![("expand", "issueTypes"), ("maxResults", "50")];
    let filter = args.get("query").and_then(|v| v.as_str()).map(|s| s.trim()).unwrap_or_default();
    if !filter.is_empty() {
        params.push(("query", filter));
    }
    let resp = crate::jira::jira_get(config, "/rest/api/3/project/search", &params)?;
    let projects = resp.get("values").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    if projects.is_empty() {
        return Ok("No projects found.".to_string());
    }
    let lines: Vec<String> = projects
        .iter()
        .map(|p| {
            let key = p.get("key").and_then(|v| v.as_str()).unwrap_or("-");
            let name = p.get("name").and_then(|v| v.as_str()).unwrap_or_default();
            let style = match p.get("style").and_then(|v| v.as_str()) {
                Some("next-gen") => "team-managed",
                Some("classic") => "company-managed",
                _ => "-",
            };
            let types: Vec<&str> = p
                .get("issueTypes")
                .and_then(|v| v.as_array())
                .map(|a| a.iter().filter_map(|t| t.get("name").and_then(|n| n.as_str())).collect())
                .unwrap_or_default();
            format!("{key} · {name} · {style} · types: {}", types.join(", "))
        })
        .collect();
    let default = config
        .default_project
        .as_deref()
        .map(|d| format!("\nDefault project: {d}"))
        .unwrap_or_default();
    Ok(format!("{}{default}", lines.join("\n")))
}

pub fn get_attachment(config: &JiraConfig, args: &Value) -> Result<Vec<Value>, String> {
    let id_raw = match args.get("attachment_id").and_then(|v| v.as_str()) {
        Some(i) => i,
        None => return Err("Missing required argument: attachment_id".to_string()),
    };
    let valid_id = crate::jira::validate_digits_id(id_raw, "attachment_id")?;
    let meta = crate::jira::jira_get(config, &format!("/rest/api/3/attachment/{valid_id}"), &[])?;
    let filename = match meta.get("filename").and_then(|v| v.as_str()) {
        Some(f) => f.to_string(),
        None => "attachment".to_string(),
    };
    let mime_type = match meta.get("mimeType").and_then(|v| v.as_str()) {
        Some(m) => m.to_string(),
        None => "application/octet-stream".to_string(),
    };
    if mime_type != "image/png"
        && mime_type != "image/jpeg"
        && mime_type != "image/gif"
        && mime_type != "image/webp"
    {
        return Err(format!("Attachment {filename} is not an image ({mime_type}). Only PNG, JPEG, GIF, and WEBP are supported."));
    }
    let size = meta.get("size").and_then(|v| v.as_u64()).unwrap_or_default();
    if size > 5_000_000 {
        return Err(format!("Attachment {filename} is too large ({size} bytes). Maximum supported size is 5 MB."));
    }
    let content_url = match meta.get("content").and_then(|v| v.as_str()) {
        Some(u) => u,
        None => return Err("Attachment content URL is missing".to_string()),
    };

    let site_prefix = format!("{}/", config.url);
    if !content_url.starts_with(&site_prefix) {
        return Err("Attachment content URL is not on the configured Jira site".to_string());
    }

    let agent = ureq::AgentBuilder::new()
        .redirects(0)
        .timeout_connect(std::time::Duration::from_secs(10))
        .timeout(std::time::Duration::from_secs(30))
        .build();
    let auth = config.auth_header();
    let req = agent
        .get(content_url)
        .set("Authorization", &auth)
        .set("User-Agent", crate::jira::USER_AGENT);

    let mut resp = match req.call() {
        Ok(r) => r,
        Err(ureq::Error::Status(code, r)) => return Err(crate::jira::format_error_response(code, r)),
        Err(e) => return Err(format!("Could not reach Jira: {e}")),
    };

    if (300..=399).contains(&resp.status()) {
        let loc = match resp.header("Location") {
            Some(l) => l.to_string(),
            None => return Err("Redirect location header missing".to_string()),
        };
        let agent2 = ureq::AgentBuilder::new()
            .timeout_connect(std::time::Duration::from_secs(10))
            .timeout(std::time::Duration::from_secs(30))
            .build();
        resp = match agent2.get(&loc).set("User-Agent", crate::jira::USER_AGENT).call() {
            Ok(r) => r,
            Err(ureq::Error::Status(code, r)) => return Err(crate::jira::format_error_response(code, r)),
            Err(e) => return Err(format!("Could not download attachment: {e}")),
        };
    }

    if resp.status() != 200 {
        return Err(format!("Unexpected HTTP status when downloading attachment: {}", resp.status()));
    }

    use std::io::Read;
    let mut bytes = Vec::new();
    let mut reader = resp.into_reader().take(5_000_001);
    if let Err(e) = reader.read_to_end(&mut bytes) {
        return Err(format!("Failed to read attachment data: {e}"));
    }
    if bytes.len() > 5_000_000 {
        return Err("Attachment is too large (over 5 MB)".to_string());
    }

    use base64::Engine;
    let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    let size_kb = (bytes.len() as u64) / 1024;

    Ok(vec![
        json!({
            "type": "text",
            "text": format!("{filename} ({mime_type}, {size_kb} KB)")
        }),
        json!({
            "type": "image",
            "data": b64,
            "mimeType": mime_type
        })
    ])
}
