use crate::jira::JiraConfig;
use serde_json::{json, Map, Value};
use std::path::PathBuf;

const METHODS: [&str; 4] = ["GET", "POST", "PUT", "DELETE"];
const TYPES: [&str; 5] = ["string", "integer", "number", "boolean", "array"];
const BUILTIN_VARS: [&str; 1] = ["default_project"];

fn tools_dir() -> Option<PathBuf> {
    crate::config::home_dir().map(|d| d.join("tools"))
}

pub fn valid_name(name: &str) -> bool {
    name.len() <= 48
        && name.chars().next().is_some_and(|c| c.is_ascii_lowercase())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

pub fn check_path(path: &str) -> Result<(), String> {
    let bad = !path.starts_with("/rest/")
        || path.contains("..")
        || path.contains("://")
        || path.contains('@')
        || path.contains('#')
        || path.contains('?')
        || path.contains('\\')
        || path.chars().any(|c| c.is_whitespace() || c.is_control());
    if bad {
        return Err(format!(
            "Path must be a Jira REST path like /rest/api/3/issue/PROJ-1, with query parameters passed separately: {path}"
        ));
    }
    Ok(())
}

fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

struct Placeholder {
    raw: String,
    adf: bool,
    name: String,
}

fn placeholders(s: &str) -> Vec<Placeholder> {
    let mut out = Vec::new();
    let mut rest = s;
    while let Some(start) = rest.find("{{") {
        let after = &rest[start + 2..];
        let end = match after.find("}}") {
            Some(e) => e,
            None => break,
        };
        let inner = after[..end].trim();
        let (adf, name) = match inner.strip_prefix("adf:") {
            Some(n) => (true, n.trim()),
            None => (false, inner),
        };
        out.push(Placeholder {
            raw: rest[start..start + 2 + end + 2].to_string(),
            adf,
            name: name.to_string(),
        });
        rest = &after[end + 2..];
    }
    out
}

fn collect_names(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::String(s) => out.extend(placeholders(s).into_iter().map(|p| p.name)),
        Value::Object(m) => m.values().for_each(|c| collect_names(c, out)),
        Value::Array(a) => a.iter().for_each(|c| collect_names(c, out)),
        _ => {}
    }
}

fn as_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

fn lookup(name: &str, args: &Value, config: &JiraConfig) -> Option<Value> {
    if name == "default_project" {
        if let Some(v) = args.get(name).filter(|v| !v.is_null()) {
            return Some(v.clone());
        }
        return config.default_project.clone().map(Value::String);
    }
    args.get(name)
        .filter(|v| !v.is_null() && v.as_str() != Some(""))
        .cloned()
}

fn render(v: &Value, args: &Value, config: &JiraConfig) -> Option<Value> {
    match v {
        Value::String(s) => {
            let holders = placeholders(s);
            if holders.is_empty() {
                return Some(v.clone());
            }
            if holders.len() == 1 && holders[0].raw == s.trim() {
                let val = lookup(&holders[0].name, args, config)?;
                if holders[0].adf {
                    return Some(crate::adf::text_to_adf(&as_text(&val)));
                }
                return Some(val);
            }
            let mut out = s.clone();
            for h in holders {
                let val = lookup(&h.name, args, config)?;
                out = out.replace(&h.raw, &as_text(&val));
            }
            Some(Value::String(out))
        }
        Value::Object(m) => {
            let mut out = Map::new();
            for (k, child) in m {
                if let Some(r) = render(child, args, config) {
                    out.insert(k.clone(), r);
                }
            }
            Some(Value::Object(out))
        }
        Value::Array(a) => Some(Value::Array(
            a.iter().filter_map(|c| render(c, args, config)).collect(),
        )),
        other => Some(other.clone()),
    }
}

fn render_path(template: &str, args: &Value, config: &JiraConfig) -> Result<String, String> {
    let mut out = template.to_string();
    for h in placeholders(template) {
        let val = lookup(&h.name, args, config)
            .ok_or_else(|| format!("Missing required argument: {}", h.name))?;
        out = out.replace(&h.raw, &encode(as_text(&val).trim()));
    }
    check_path(&out)?;
    Ok(out)
}

fn json_arg(args: &Value, key: &str) -> Result<Option<Value>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) if s.trim().is_empty() => Ok(None),
        Some(Value::String(s)) => serde_json::from_str(s)
            .map(Some)
            .map_err(|e| format!("{key} is not valid JSON: {e}")),
        Some(other) => Ok(Some(other.clone())),
    }
}

fn query_arg(args: &Value) -> Result<Vec<(String, String)>, String> {
    match args.get("query") {
        Some(Value::String(s)) if !s.trim().is_empty() && !s.trim_start().starts_with('{') => Ok(s
            .trim()
            .trim_start_matches('?')
            .split('&')
            .filter(|p| !p.is_empty())
            .map(|p| match p.split_once('=') {
                Some((k, v)) => (k.to_string(), v.to_string()),
                None => (p.to_string(), String::new()),
            })
            .collect()),
        _ => Ok(json_arg(args, "query")?
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default()
            .into_iter()
            .map(|(k, v)| (k, as_text(&v)))
            .collect()),
    }
}

fn format_response(method: &str, status: u16, val: &Value) -> String {
    if val.is_null() {
        return format!("{method} succeeded (HTTP {status}).");
    }
    serde_json::to_string(val).unwrap_or_default()
}

pub fn jira_request(config: &JiraConfig, args: &Value, read_only: bool) -> Result<String, String> {
    let method = args
        .get("method")
        .and_then(|v| v.as_str())
        .unwrap_or("GET")
        .trim()
        .to_uppercase();
    if !METHODS.contains(&method.as_str()) {
        return Err(format!("method must be one of {}", METHODS.join(", ")));
    }
    if read_only && method != "GET" {
        return Err("Read-only mode: only GET requests are allowed".to_string());
    }
    let path = args
        .get("path")
        .and_then(|v| v.as_str())
        .ok_or("Missing required argument: path")?
        .trim();
    check_path(path)?;
    let query = query_arg(args)?;
    let body = json_arg(args, "body")?;
    let (status, val) = crate::jira::jira_send(config, &method, path, &query, body.as_ref())?;
    Ok(format_response(&method, status, &val))
}

pub fn validate(def: &Value) -> Result<Value, String> {
    let name = def.get("name").and_then(|v| v.as_str()).unwrap_or_default().trim();
    if !valid_name(name) {
        return Err("name must be lowercase letters, digits and underscores, starting with a letter (max 48)".to_string());
    }
    if crate::tools::is_builtin(name) {
        return Err(format!("{name} is a built-in tool name"));
    }
    let description = def
        .get("description")
        .and_then(|v| v.as_str())
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .ok_or("description is required")?;
    let method = def
        .get("method")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .trim()
        .to_uppercase();
    if !METHODS.contains(&method.as_str()) {
        return Err(format!("method must be one of {}", METHODS.join(", ")));
    }
    let path = def.get("path").and_then(|v| v.as_str()).unwrap_or_default().trim();
    let mut probe = path.to_string();
    for h in placeholders(path) {
        probe = probe.replace(&h.raw, "x");
    }
    check_path(&probe)?;

    let mut params = Map::new();
    if let Some(p) = def.get("params").filter(|p| !p.is_null()) {
        let obj = p.as_object().ok_or("params must be an object")?;
        for (pname, spec) in obj {
            if !valid_name(pname) {
                return Err(format!("Invalid parameter name: {pname}"));
            }
            let ptype = spec.get("type").and_then(|t| t.as_str()).unwrap_or("string");
            if !TYPES.contains(&ptype) {
                return Err(format!("Parameter {pname} has unsupported type {ptype}"));
            }
            let mut clean = Map::new();
            clean.insert("type".to_string(), json!(ptype));
            if let Some(d) = spec.get("description").and_then(|d| d.as_str()) {
                clean.insert("description".to_string(), json!(d));
            }
            if spec.get("required").and_then(|r| r.as_bool()).unwrap_or(false) {
                clean.insert("required".to_string(), json!(true));
            }
            params.insert(pname.clone(), Value::Object(clean));
        }
    }

    let query = def.get("query").filter(|q| !q.is_null()).cloned();
    if let Some(q) = &query {
        if !q.as_object().is_some_and(|o| o.values().all(|v| v.is_string())) {
            return Err("query must be an object of string values".to_string());
        }
    }
    let body = def.get("body").filter(|b| !b.is_null()).cloned();
    if body.is_some() && method == "GET" {
        return Err("GET tools cannot have a body".to_string());
    }

    let mut used = Vec::new();
    collect_names(&Value::String(path.to_string()), &mut used);
    if let Some(q) = &query {
        collect_names(q, &mut used);
    }
    if let Some(b) = &body {
        collect_names(b, &mut used);
    }
    for u in &used {
        if !params.contains_key(u) && !BUILTIN_VARS.contains(&u.as_str()) {
            return Err(format!("Placeholder {{{{{u}}}}} is not a declared parameter"));
        }
    }
    for h in placeholders(path) {
        let required = params
            .get(&h.name)
            .and_then(|p| p.get("required"))
            .and_then(|r| r.as_bool())
            .unwrap_or(false);
        if !required && !BUILTIN_VARS.contains(&h.name.as_str()) {
            return Err(format!("Path parameter {} must be required", h.name));
        }
    }

    let mut out = Map::new();
    out.insert("name".to_string(), json!(name));
    out.insert("description".to_string(), json!(description));
    out.insert("method".to_string(), json!(method));
    out.insert("path".to_string(), json!(path));
    out.insert("params".to_string(), Value::Object(params));
    if let Some(q) = query {
        out.insert("query".to_string(), q);
    }
    if let Some(b) = body {
        out.insert("body".to_string(), b);
    }
    Ok(Value::Object(out))
}

pub fn to_mcp_tool(def: &Value) -> Value {
    let name = def["name"].as_str().unwrap_or_default();
    let method = def["method"].as_str().unwrap_or("GET");
    let mut properties = Map::new();
    let mut required = Vec::new();
    if let Some(params) = def["params"].as_object() {
        for (pname, spec) in params {
            let ptype = spec["type"].as_str().unwrap_or("string");
            let mut prop = Map::new();
            prop.insert("type".to_string(), json!(ptype));
            if ptype == "array" {
                prop.insert("items".to_string(), json!({"type": "string"}));
            }
            if let Some(d) = spec["description"].as_str() {
                prop.insert("description".to_string(), json!(d));
            }
            properties.insert(pname.clone(), Value::Object(prop));
            if spec["required"].as_bool().unwrap_or(false) {
                required.push(json!(pname));
            }
        }
    }
    let title = name.replace('_', " ");
    json!({
        "name": name,
        "title": title,
        "description": format!("{} (custom tool)", def["description"].as_str().unwrap_or_default()),
        "inputSchema": {"type": "object", "properties": properties, "required": required},
        "annotations": {
            "title": title,
            "readOnlyHint": method == "GET",
            "destructiveHint": method == "DELETE",
            "idempotentHint": method != "POST",
            "openWorldHint": true
        }
    })
}

pub fn load_all() -> Vec<Value> {
    let dir = match tools_dir() {
        Some(d) => d,
        None => return Vec::new(),
    };
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return Vec::new(),
    };
    let mut defs: Vec<Value> = entries
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .filter_map(|p| std::fs::read_to_string(p).ok())
        .filter_map(|raw| serde_json::from_str::<Value>(&raw).ok())
        .filter_map(|v| validate(&v).ok())
        .collect();
    defs.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    defs
}

pub fn find(name: &str) -> Option<Value> {
    if !valid_name(name) {
        return None;
    }
    let path = tools_dir()?.join(format!("{name}.json"));
    let raw = std::fs::read_to_string(path).ok()?;
    let def = validate(&serde_json::from_str(&raw).ok()?).ok()?;
    (def["name"] == name).then_some(def)
}

pub fn execute(config: &JiraConfig, def: &Value, args: &Value) -> Result<String, String> {
    if let Some(params) = def["params"].as_object() {
        for (pname, spec) in params {
            if spec["required"].as_bool().unwrap_or(false) && lookup(pname, args, config).is_none() {
                return Err(format!("Missing required argument: {pname}"));
            }
        }
    }
    let method = def["method"].as_str().unwrap_or("GET");
    let path = render_path(def["path"].as_str().unwrap_or_default(), args, config)?;
    let mut query = Vec::new();
    if let Some(q) = def["query"].as_object() {
        for (k, tmpl) in q {
            if let Some(v) = render(tmpl, args, config) {
                query.push((k.clone(), as_text(&v)));
            }
        }
    }
    let body = def.get("body").and_then(|b| render(b, args, config));
    let (status, val) = crate::jira::jira_send(config, method, &path, &query, body.as_ref())?;
    Ok(format_response(method, status, &val))
}

pub fn save(args: &Value) -> Result<String, String> {
    let mut def = Map::new();
    for key in ["name", "description", "method", "path"] {
        if let Some(v) = args.get(key) {
            def.insert(key.to_string(), v.clone());
        }
    }
    for key in ["params", "query", "body"] {
        if let Some(v) = json_arg(args, key)? {
            def.insert(key.to_string(), v);
        }
    }
    let def = validate(&Value::Object(def))?;
    let name = def["name"].as_str().unwrap_or_default().to_string();
    let dir = tools_dir().ok_or("Could not find the home folder")?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
    let path = dir.join(format!("{name}.json"));
    let existed = path.exists();
    let body = serde_json::to_string_pretty(&def).map_err(|e| e.to_string())?;
    std::fs::write(&path, body).map_err(|e| format!("Could not write {}: {e}", path.display()))?;
    Ok(format!(
        "{} custom tool {name} ({}). It is available now; if the agent does not list it yet, reload MCP servers or start a new session.",
        if existed { "Updated" } else { "Saved" },
        path.display()
    ))
}

pub fn remove(args: &Value) -> Result<String, String> {
    let name = args.get("name").and_then(|v| v.as_str()).unwrap_or_default().trim();
    if !valid_name(name) {
        return Err(format!("Invalid tool name: {name}"));
    }
    let path = tools_dir()
        .ok_or("Could not find the home folder")?
        .join(format!("{name}.json"));
    std::fs::remove_file(&path).map_err(|_| format!("No custom tool named {name}"))?;
    Ok(format!("Removed custom tool {name}."))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> JiraConfig {
        JiraConfig {
            url: "https://acme.atlassian.net".to_string(),
            username: "a@b.c".to_string(),
            token: "t".to_string(),
            default_project: Some("PROJ".to_string()),
            default_board: None,
        }
    }

    fn due_date_def() -> Value {
        json!({
            "name": "set_due_date",
            "description": "Set the due date",
            "method": "put",
            "path": "/rest/api/3/issue/{{issue_key}}",
            "params": {
                "issue_key": {"type": "string", "required": true},
                "due_date": {"type": "string", "description": "YYYY-MM-DD", "required": true},
                "note": {"type": "string"}
            },
            "body": {"fields": {"duedate": "{{due_date}}", "description": "{{adf:note}}"}}
        })
    }

    #[test]
    fn test_validate_and_render() {
        let def = validate(&due_date_def()).unwrap();
        assert_eq!(def["method"], "PUT");
        let args = json!({"issue_key": "PROJ-1", "due_date": "2027-01-31"});
        let body = render(&def["body"], &args, &cfg()).unwrap();
        assert_eq!(body, json!({"fields": {"duedate": "2027-01-31"}}));
        let args = json!({"issue_key": "PROJ-1", "due_date": "2027-01-31", "note": "hi"});
        let body = render(&def["body"], &args, &cfg()).unwrap();
        assert_eq!(body["fields"]["description"]["type"], "doc");
        assert_eq!(render_path("/rest/api/3/issue/{{issue_key}}", &args, &cfg()).unwrap(), "/rest/api/3/issue/PROJ-1");
    }

    #[test]
    fn test_path_values_are_encoded() {
        let args = json!({"issue_key": "a b/c?x=1"});
        let p = render_path("/rest/api/3/issue/{{issue_key}}", &args, &cfg()).unwrap();
        assert_eq!(p, "/rest/api/3/issue/a%20b%2Fc%3Fx%3D1");
        let args = json!({"issue_key": "../../admin"});
        assert!(render_path("/rest/api/3/issue/{{issue_key}}", &args, &cfg()).is_err());
        assert!(render_path("/rest/api/3/issue/{{issue_key}}", &json!({}), &cfg()).is_err());
    }

    #[test]
    fn test_typed_and_builtin_values() {
        let tmpl = json!({"labels": "{{labels}}", "project": {"key": "{{default_project}}"}, "summary": "Epic: {{title}}"});
        let out = render(&tmpl, &json!({"labels": ["a", "b"], "title": "Login"}), &cfg()).unwrap();
        assert_eq!(out, json!({"labels": ["a", "b"], "project": {"key": "PROJ"}, "summary": "Epic: Login"}));
        let out = render(&tmpl, &json!({}), &cfg()).unwrap();
        assert_eq!(out, json!({"project": {"key": "PROJ"}}));
    }

    #[test]
    fn test_validate_rejects_bad_definitions() {
        let mut d = due_date_def();
        d["name"] = json!("search");
        assert!(validate(&d).is_err());
        let mut d = due_date_def();
        d["path"] = json!("https://evil.example/x");
        assert!(validate(&d).is_err());
        let mut d = due_date_def();
        d["body"] = json!({"x": "{{undeclared}}"});
        assert!(validate(&d).is_err());
        let mut d = due_date_def();
        d["params"]["issue_key"]["required"] = json!(false);
        assert!(validate(&d).is_err());
        let mut d = due_date_def();
        d["method"] = json!("GET");
        assert!(validate(&d).is_err());
    }

    #[test]
    fn test_check_path() {
        assert!(check_path("/rest/api/3/issueLink").is_ok());
        assert!(check_path("/rest/api/3/../x").is_err());
        assert!(check_path("/rest/api/3/search?jql=x").is_err());
        assert!(check_path("//evil.com/rest/").is_err());
        assert!(check_path("/secure/admin").is_err());
    }

    #[test]
    fn test_mcp_tool_shape() {
        let t = to_mcp_tool(&validate(&due_date_def()).unwrap());
        assert_eq!(t["inputSchema"]["required"], json!(["due_date", "issue_key"]));
        assert_eq!(t["annotations"]["readOnlyHint"], false);
    }
}
