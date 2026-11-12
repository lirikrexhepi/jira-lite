use base64::Engine;
use serde_json::Value;

pub struct JiraConfig {
    pub url: String,
    pub username: String,
    pub token: String,
    pub default_project: Option<String>,
}

impl JiraConfig {
    pub fn from_env() -> Result<Self, String> {
        let url = match std::env::var("JIRA_URL") {
            Ok(u) => {
                let trimmed = u.trim().trim_end_matches('/').to_string();
                if trimmed.is_empty() {
                    return Err("Missing required environment variable: JIRA_URL".to_string());
                }
                trimmed
            }
            Err(_) => return Err("Missing required environment variable: JIRA_URL".to_string()),
        };
        let username = match std::env::var("JIRA_USERNAME") {
            Ok(u) => {
                let trimmed = u.trim().to_string();
                if trimmed.is_empty() {
                    return Err("Missing required environment variable: JIRA_USERNAME".to_string());
                }
                trimmed
            }
            Err(_) => return Err("Missing required environment variable: JIRA_USERNAME".to_string()),
        };
        let token = match std::env::var("JIRA_API_TOKEN") {
            Ok(t) => {
                if t.is_empty() {
                    return Err("Missing required environment variable: JIRA_API_TOKEN".to_string());
                }
                t
            }
            Err(_) => return Err("Missing required environment variable: JIRA_API_TOKEN".to_string()),
        };
        let default_project = match std::env::var("JIRA_DEFAULT_PROJECT") {
            Ok(p) => {
                let trimmed = p.trim().to_string();
                if trimmed.is_empty() {
                    None
                } else {
                    Some(trimmed)
                }
            }
            Err(_) => None,
        };
        Ok(Self {
            url,
            username,
            token,
            default_project,
        })
    }

    pub fn auth_header(&self) -> String {
        format!(
            "Basic {}",
            base64::engine::general_purpose::STANDARD.encode(format!("{}:{}", self.username, self.token))
        )
    }
}

pub fn new_agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(10))
        .timeout(std::time::Duration::from_secs(30))
        .build()
}

pub fn validate_issue_key(key: &str) -> Result<String, String> {
    let trimmed = key.trim().to_uppercase();
    let parts: Vec<&str> = trimmed.split('-').collect();
    if parts.len() != 2 {
        return Err(format!("Invalid issue key: {key}"));
    }
    let left = parts[0];
    let right = parts[1];
    let mut chars = left.chars();
    let first = match chars.next() {
        Some(c) if c.is_ascii_alphabetic() => c,
        _ => return Err(format!("Invalid issue key: {key}")),
    };
    let _ = first;
    let mut rest_count = 0;
    for c in chars {
        if c.is_ascii_alphanumeric() || c == '_' {
            rest_count += 1;
        } else {
            return Err(format!("Invalid issue key: {key}"));
        }
    }
    if rest_count == 0 {
        return Err(format!("Invalid issue key: {key}"));
    }
    if right.is_empty() || !right.chars().all(|c| c.is_ascii_digit()) {
        return Err(format!("Invalid issue key: {key}"));
    }
    Ok(format!("{left}-{right}"))
}

pub fn validate_digits_id(id: &str, field_name: &str) -> Result<String, String> {
    let trimmed = id.trim();
    if trimmed.is_empty() || !trimmed.chars().all(|c| c.is_ascii_digit()) {
        return Err(format!("Invalid {field_name}: {id} (must be digits only)"));
    }
    Ok(trimmed.to_string())
}

pub fn format_error_response(code: u16, resp: ureq::Response) -> String {
    let retry_after = resp.header("Retry-After").map(|s| s.to_string());
    let body = resp.into_string().unwrap_or_default();
    let parsed: Option<Value> = serde_json::from_str(&body).ok();
    let mut msgs: Vec<String> = Vec::new();
    if let Some(ref val) = parsed {
        if let Some(err_arr) = val.get("errorMessages").and_then(|v| v.as_array()) {
            for msg in err_arr {
                if let Some(s) = msg.as_str() {
                    if !s.is_empty() {
                        msgs.push(s.to_string());
                    }
                }
            }
        }
        if let Some(err_obj) = val.get("errors").and_then(|v| v.as_object()) {
            for (k, v) in err_obj {
                if let Some(s) = v.as_str() {
                    msgs.push(format!("{k}: {s}"));
                }
            }
        }
    }
    let jira_msgs = if !msgs.is_empty() {
        msgs.join("; ")
    } else if !body.trim().is_empty() {
        let mut end = body.len();
        for (i, (idx, _)) in body.char_indices().enumerate() {
            if i == 500 {
                end = idx;
                break;
            }
        }
        body[..end].trim().to_string()
    } else {
        String::new()
    };

    match code {
        401 => "Jira rejected the login (401). Check that JIRA_USERNAME is the Atlassian account email and JIRA_API_TOKEN is valid.".to_string(),
        403 => format!("No permission (403): {jira_msgs}"),
        404 => format!("Not found (404): {jira_msgs}"),
        429 => {
            let ra = retry_after.as_deref().unwrap_or("some");
            format!("Rate limited by Jira (429). Retry after {ra} seconds.")
        }
        _ => format!("Jira error {code}: {jira_msgs}"),
    }
}

pub fn jira_get(config: &JiraConfig, path: &str, query_params: &[(&str, &str)]) -> Result<Value, String> {
    let agent = new_agent();
    let auth = config.auth_header();
    let url = format!("{}{path}", config.url);
    let mut req = agent
        .get(&url)
        .set("Authorization", &auth)
        .set("Accept", "application/json")
        .set("User-Agent", "jira-lite/0.1");
    for (k, v) in query_params {
        req = req.query(k, v);
    }
    match req.call() {
        Ok(resp) => {
            let body = match resp.into_string() {
                Ok(b) => b,
                Err(e) => return Err(format!("Could not read response: {e}")),
            };
            if body.trim().is_empty() {
                Ok(Value::Null)
            } else {
                match serde_json::from_str(&body) {
                    Ok(val) => Ok(val),
                    Err(e) => Err(format!("Failed to parse Jira response: {e}")),
                }
            }
        }
        Err(ureq::Error::Status(code, resp)) => Err(format_error_response(code, resp)),
        Err(e) => Err(format!("Could not reach Jira: {e}")),
    }
}

pub fn jira_post(config: &JiraConfig, path: &str, body: &Value) -> Result<Value, String> {
    let agent = new_agent();
    let auth = config.auth_header();
    let url = format!("{}{path}", config.url);
    let body_str = serde_json::to_string(body).map_err(|e| format!("Serialization error: {e}"))?;
    let req = agent
        .post(&url)
        .set("Authorization", &auth)
        .set("Accept", "application/json")
        .set("Content-Type", "application/json")
        .set("User-Agent", "jira-lite/0.1");
    match req.send_string(&body_str) {
        Ok(resp) => {
            let body = match resp.into_string() {
                Ok(b) => b,
                Err(e) => return Err(format!("Could not read response: {e}")),
            };
            if body.trim().is_empty() {
                Ok(Value::Null)
            } else {
                match serde_json::from_str(&body) {
                    Ok(val) => Ok(val),
                    Err(e) => Err(format!("Failed to parse Jira response: {e}")),
                }
            }
        }
        Err(ureq::Error::Status(code, resp)) => Err(format_error_response(code, resp)),
        Err(e) => Err(format!("Could not reach Jira: {e}")),
    }
}

pub fn jira_put(config: &JiraConfig, path: &str, body: &Value) -> Result<Value, String> {
    let agent = new_agent();
    let auth = config.auth_header();
    let url = format!("{}{path}", config.url);
    let body_str = serde_json::to_string(body).map_err(|e| format!("Serialization error: {e}"))?;
    let req = agent
        .put(&url)
        .set("Authorization", &auth)
        .set("Accept", "application/json")
        .set("Content-Type", "application/json")
        .set("User-Agent", "jira-lite/0.1");
    match req.send_string(&body_str) {
        Ok(resp) => {
            let body = match resp.into_string() {
                Ok(b) => b,
                Err(e) => return Err(format!("Could not read response: {e}")),
            };
            if body.trim().is_empty() {
                Ok(Value::Null)
            } else {
                match serde_json::from_str(&body) {
                    Ok(val) => Ok(val),
                    Err(e) => Err(format!("Failed to parse Jira response: {e}")),
                }
            }
        }
        Err(ureq::Error::Status(code, resp)) => Err(format_error_response(code, resp)),
        Err(e) => Err(format!("Could not reach Jira: {e}")),
    }
}

pub fn jira_delete(config: &JiraConfig, path: &str) -> Result<Value, String> {
    let agent = new_agent();
    let auth = config.auth_header();
    let url = format!("{}{path}", config.url);
    let req = agent
        .delete(&url)
        .set("Authorization", &auth)
        .set("Accept", "application/json")
        .set("User-Agent", "jira-lite/0.1");
    match req.call() {
        Ok(resp) => {
            let body = resp.into_string().unwrap_or_default();
            if body.trim().is_empty() {
                Ok(Value::Null)
            } else {
                match serde_json::from_str(&body) {
                    Ok(val) => Ok(val),
                    Err(e) => Err(format!("Failed to parse Jira response: {e}")),
                }
            }
        }
        Err(ureq::Error::Status(code, resp)) => Err(format_error_response(code, resp)),
        Err(e) => Err(format!("Could not reach Jira: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_issue_key_validator() {
        assert_eq!(validate_issue_key("PHA-1311").unwrap(), "PHA-1311");
        assert_eq!(validate_issue_key(" pha-7 ").unwrap(), "PHA-7");
        assert!(validate_issue_key("PHA").is_err());
        assert!(validate_issue_key("1311").is_err());
        assert!(validate_issue_key("PHA-").is_err());
        assert!(validate_issue_key("PHA-12a").is_err());
        assert!(validate_issue_key("../PHA-1").is_err());
    }

    #[test]
    fn test_digits_id_validator() {
        assert_eq!(validate_digits_id("12345", "comment_id").unwrap(), "12345");
        assert!(validate_digits_id("123a", "comment_id").is_err());
        assert!(validate_digits_id("", "attachment_id").is_err());
    }
}
