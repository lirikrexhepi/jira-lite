use crate::jira::JiraConfig;
use serde_json::{json, Value};
use std::path::PathBuf;

const SERVICE: &str = "jira-lite";
pub const TOKEN_URL: &str = "https://id.atlassian.com/manage-profile/security/api-tokens";

#[derive(Default, Clone)]
pub struct Settings {
    pub url: Option<String>,
    pub email: Option<String>,
    pub default_project: Option<String>,
    pub default_board: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum TokenSource {
    Env,
    Keychain,
    File,
}

impl TokenSource {
    pub fn describe(self) -> String {
        match self {
            TokenSource::Env => "JIRA_API_TOKEN environment variable".to_string(),
            TokenSource::Keychain => keychain_name().to_string(),
            TokenSource::File => format!("{} (readable only by you)", token_file_display()),
        }
    }
}

pub fn keychain_name() -> &'static str {
    if cfg!(windows) {
        "Windows Credential Manager"
    } else if cfg!(target_os = "macos") {
        "macOS Keychain"
    } else {
        "the system keyring"
    }
}

pub fn home_dir() -> Option<PathBuf> {
    if let Some(p) = non_empty_env("JIRA_LITE_HOME") {
        return Some(PathBuf::from(p));
    }
    let base = if cfg!(windows) {
        std::env::var_os("USERPROFILE")
            .filter(|v| !v.is_empty())
            .or_else(|| std::env::var_os("HOME").filter(|v| !v.is_empty()))
    } else {
        std::env::var_os("HOME").filter(|v| !v.is_empty())
    }?;
    Some(PathBuf::from(base).join(".jira-lite"))
}

fn settings_file() -> Option<PathBuf> {
    home_dir().map(|d| d.join("config.json"))
}

fn token_file() -> Option<PathBuf> {
    home_dir().map(|d| d.join("token"))
}

fn token_file_display() -> String {
    token_file()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "~/.jira-lite/token".to_string())
}

pub fn exe_path() -> String {
    std::env::current_exe()
        .ok()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "jira-lite".to_string())
}

pub fn login_hint() -> String {
    format!(
        "Ask the user to run this in their own terminal, which asks for the API token privately (never ask for the token in chat): \"{}\" login",
        exe_path()
    )
}

pub fn not_connected() -> String {
    format!("Jira is not connected yet. {}", login_hint())
}

fn non_empty_env(name: &str) -> Option<String> {
    std::env::var(name).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

fn str_field(val: &Value, key: &str) -> Option<String> {
    val.get(key)
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub fn read_settings() -> Settings {
    let path = match settings_file() {
        Some(p) => p,
        None => return Settings::default(),
    };
    let raw = match std::fs::read_to_string(path) {
        Ok(r) => r,
        Err(_) => return Settings::default(),
    };
    let val: Value = serde_json::from_str(&raw).unwrap_or(Value::Null);
    Settings {
        url: str_field(&val, "url"),
        email: str_field(&val, "email"),
        default_project: str_field(&val, "default_project"),
        default_board: str_field(&val, "default_board"),
    }
}

pub fn write_settings(s: &Settings) -> Result<(), String> {
    let dir = home_dir().ok_or("Could not find your home folder")?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
    let mut obj = serde_json::Map::new();
    for (k, v) in [
        ("url", &s.url),
        ("email", &s.email),
        ("default_project", &s.default_project),
        ("default_board", &s.default_board),
    ] {
        if let Some(v) = v {
            obj.insert(k.to_string(), json!(v));
        }
    }
    let body = serde_json::to_string_pretty(&Value::Object(obj)).map_err(|e| e.to_string())?;
    write_private(&dir.join("config.json"), &body)
}

pub fn delete_settings() {
    if let Some(p) = settings_file() {
        let _ = std::fs::remove_file(p);
    }
}

fn write_private(path: &std::path::Path, body: &str) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        use std::os::unix::fs::PermissionsExt;
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(path)
            .map_err(|e| format!("Could not write {}: {e}", path.display()))?;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
        f.write_all(body.as_bytes())
            .map_err(|e| format!("Could not write {}: {e}", path.display()))
    }
    #[cfg(not(unix))]
    {
        std::fs::write(path, body).map_err(|e| format!("Could not write {}: {e}", path.display()))
    }
}

pub fn normalize_url(input: &str) -> Result<String, String> {
    let mut s = input.trim().to_string();
    if s.is_empty() {
        return Err("Jira site is empty".to_string());
    }
    let lower = s.to_lowercase();
    if lower.starts_with("http://") {
        return Err("The Jira site must use https://".to_string());
    }
    if lower.starts_with("https://") {
        s = s[8..].to_string();
    }
    let host = s.split(['/', '?', '#']).next().unwrap_or_default().to_lowercase();
    if host.is_empty()
        || !host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.' || c == ':')
    {
        return Err(format!("Not a valid Jira site: {input}"));
    }
    let host = if host.contains('.') {
        host
    } else {
        format!("{host}.atlassian.net")
    };
    Ok(format!("https://{host}"))
}

fn account(url: &str, email: &str) -> String {
    let host = url.trim_start_matches("https://");
    format!("{}:{}", host, email.trim().to_lowercase())
}

fn keyring_entry(url: &str, email: &str) -> Option<keyring::Entry> {
    keyring::Entry::new(SERVICE, &account(url, email)).ok()
}

pub fn read_token(url: &str, email: &str) -> Option<(String, TokenSource)> {
    if let Some(t) = non_empty_env("JIRA_API_TOKEN") {
        return Some((t, TokenSource::Env));
    }
    if let Some(entry) = keyring_entry(url, email) {
        if let Ok(t) = entry.get_password() {
            let t = t.trim().to_string();
            if !t.is_empty() {
                return Some((t, TokenSource::Keychain));
            }
        }
    }
    if let Some(p) = token_file() {
        if let Ok(t) = std::fs::read_to_string(p) {
            let t = t.trim().to_string();
            if !t.is_empty() {
                return Some((t, TokenSource::File));
            }
        }
    }
    None
}

pub fn store_token(url: &str, email: &str, token: &str) -> Result<TokenSource, String> {
    let keychain_ok = match keyring_entry(url, email) {
        Some(entry) => {
            entry.set_password(token).is_ok()
                && entry.get_password().map(|t| t == token).unwrap_or(false)
        }
        None => false,
    };
    if keychain_ok {
        if let Some(p) = token_file() {
            let _ = std::fs::remove_file(p);
        }
        return Ok(TokenSource::Keychain);
    }
    if cfg!(unix) {
        let dir = home_dir().ok_or("Could not find your home folder")?;
        std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
        write_private(&dir.join("token"), token)?;
        return Ok(TokenSource::File);
    }
    Err(format!("Could not save the token in {}", keychain_name()))
}

pub fn delete_token(url: &str, email: &str) -> bool {
    let mut removed = false;
    if let Some(entry) = keyring_entry(url, email) {
        removed |= entry.delete_credential().is_ok();
    }
    if let Some(p) = token_file() {
        removed |= std::fs::remove_file(p).is_ok();
    }
    removed
}

pub fn site_and_email() -> (Option<String>, Option<String>, Settings) {
    let s = read_settings();
    let url = non_empty_env("JIRA_URL").or_else(|| s.url.clone());
    let email = non_empty_env("JIRA_EMAIL")
        .or_else(|| non_empty_env("JIRA_USERNAME"))
        .or_else(|| s.email.clone());
    (url, email, s)
}

pub fn load() -> Result<JiraConfig, String> {
    let (url, email, s) = site_and_email();
    let (url, email) = match (url, email) {
        (Some(u), Some(e)) => (normalize_url(&u)?, e),
        _ => return Err(not_connected()),
    };
    let (token, _) = read_token(&url, &email).ok_or_else(not_connected)?;
    let default_project = non_empty_env("JIRA_DEFAULT_PROJECT")
        .or(s.default_project)
        .map(|p| p.to_uppercase());
    let default_board = non_empty_env("JIRA_DEFAULT_BOARD").or(s.default_board);
    Ok(JiraConfig {
        url,
        username: email,
        token,
        default_project,
        default_board,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_url() {
        assert_eq!(normalize_url("acme").unwrap(), "https://acme.atlassian.net");
        assert_eq!(normalize_url("acme.atlassian.net").unwrap(), "https://acme.atlassian.net");
        assert_eq!(
            normalize_url(" https://Acme.atlassian.net/jira/software/projects/X/boards/1 ").unwrap(),
            "https://acme.atlassian.net"
        );
        assert!(normalize_url("http://acme.atlassian.net").is_err());
        assert!(normalize_url("").is_err());
        assert!(normalize_url("https://ac me.net").is_err());
        assert!(normalize_url("https://evil@acme.net").is_err());
    }

    #[test]
    fn test_account_key() {
        assert_eq!(account("https://acme.atlassian.net", " Me@Acme.com "), "acme.atlassian.net:me@acme.com");
    }
}
