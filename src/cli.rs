use crate::config::{self, Settings, TokenSource};
use crate::jira::JiraConfig;
use std::io::{BufRead, IsTerminal, Read, Write};

struct LoginArgs {
    url: Option<String>,
    email: Option<String>,
    project: Option<String>,
    token_stdin: bool,
    no_browser: bool,
}

fn parse_login_args(args: &[String]) -> Result<LoginArgs, String> {
    let mut out = LoginArgs {
        url: None,
        email: None,
        project: None,
        token_stdin: false,
        no_browser: false,
    };
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        let (flag, inline) = match a.split_once('=') {
            Some((f, v)) => (f, Some(v.to_string())),
            None => (a, None),
        };
        let mut value = || -> Result<String, String> {
            if let Some(v) = inline.clone() {
                return Ok(v);
            }
            i += 1;
            args.get(i).cloned().ok_or(format!("{flag} needs a value"))
        };
        match flag {
            "--url" | "--site" => out.url = Some(value()?),
            "--email" => out.email = Some(value()?),
            "--project" => out.project = Some(value()?),
            "--token-stdin" => out.token_stdin = true,
            "--no-browser" => out.no_browser = true,
            "--token" => {
                return Err("Passing the token as an argument is not supported because it would be saved in your shell history. Use --token-stdin or run login without it to type it privately.".to_string())
            }
            _ => return Err(format!("Unknown option for login: {a}")),
        }
        i += 1;
    }
    Ok(out)
}

fn ask(question: &str, current: Option<&str>) -> Result<String, String> {
    match current {
        Some(c) => print!("{question} [{c}]: "),
        None => print!("{question}: "),
    }
    let _ = std::io::stdout().flush();
    let mut line = String::new();
    std::io::stdin()
        .lock()
        .read_line(&mut line)
        .map_err(|e| format!("Could not read input: {e}"))?;
    let answer = line.trim().to_string();
    if answer.is_empty() {
        return Ok(current.unwrap_or_default().to_string());
    }
    Ok(answer)
}

fn open_browser(url: &str) {
    #[cfg(windows)]
    let cmd = std::process::Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", url])
        .spawn();
    #[cfg(target_os = "macos")]
    let cmd = std::process::Command::new("open").arg(url).spawn();
    #[cfg(not(any(windows, target_os = "macos")))]
    let cmd = std::process::Command::new("xdg-open")
        .arg(url)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
    let _ = cmd;
}

fn verify(url: &str, email: &str, token: &str) -> Result<String, String> {
    let cfg = JiraConfig {
        url: url.to_string(),
        username: email.to_string(),
        token: token.to_string(),
        default_project: None,
        default_board: None,
    };
    let me = crate::jira::jira_get(&cfg, "/rest/api/3/myself", &[]).map_err(|e| {
        if e.contains("(401)") {
            "Jira rejected the email or API token. Check both and try again. Use a token from \"Create API token\" (not the one with scopes).".to_string()
        } else {
            e
        }
    })?;
    Ok(me
        .get("displayName")
        .and_then(|v| v.as_str())
        .unwrap_or(email)
        .to_string())
}

fn project_keys(url: &str, email: &str, token: &str) -> Vec<String> {
    let cfg = JiraConfig {
        url: url.to_string(),
        username: email.to_string(),
        token: token.to_string(),
        default_project: None,
        default_board: None,
    };
    crate::jira::jira_get(&cfg, "/rest/api/3/project/search", &[("maxResults", "15")])
        .ok()
        .and_then(|v| v.get("values").and_then(|a| a.as_array()).cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|p| {
            let key = p.get("key")?.as_str()?;
            let name = p.get("name").and_then(|n| n.as_str()).unwrap_or_default();
            Some(format!("{key} ({name})"))
        })
        .collect()
}

pub fn login(args: &[String]) -> Result<(), String> {
    let opts = parse_login_args(args)?;
    let interactive = std::io::stdin().is_terminal();
    let saved = config::read_settings();

    let url_raw = match opts.url {
        Some(u) => u,
        None if interactive => {
            println!("Connect jira-lite to your Jira Cloud site.\n");
            ask("Jira site, e.g. yourcompany.atlassian.net", saved.url.as_deref().map(|u| u.trim_start_matches("https://")))?
        }
        None => return Err("Missing --url (or run login in a terminal)".to_string()),
    };
    let url = config::normalize_url(&url_raw)?;

    let email = match opts.email {
        Some(e) => e.trim().to_string(),
        None if interactive => ask("Atlassian account email", saved.email.as_deref())?,
        None => return Err("Missing --email (or run login in a terminal)".to_string()),
    };
    if !email.contains('@') {
        return Err(format!("Not an email address: {email}"));
    }

    let token = if opts.token_stdin {
        let mut t = String::new();
        std::io::stdin()
            .read_to_string(&mut t)
            .map_err(|e| format!("Could not read the token from stdin: {e}"))?;
        t.trim().to_string()
    } else if interactive {
        println!("\nYou need an Atlassian API token. Create one here:\n  {}", config::TOKEN_URL);
        println!("Click \"Create API token\" (not \"with scopes\"), give it a name, pick an expiry, and copy it.");
        if !opts.no_browser {
            let open = ask("Open that page in your browser now? (Y/n)", None)?;
            if !open.to_lowercase().starts_with('n') {
                open_browser(config::TOKEN_URL);
            }
        }
        rpassword::prompt_password("Paste the API token (hidden): ")
            .map_err(|e| format!("Could not read the token: {e}"))?
            .trim()
            .to_string()
    } else {
        return Err("This terminal cannot hide input. Run login from PowerShell, Windows Terminal or macOS Terminal, or pipe the token with --token-stdin.".to_string());
    };
    if token.is_empty() {
        return Err("The API token is empty".to_string());
    }

    print!("Checking with Jira... ");
    let _ = std::io::stdout().flush();
    let name = match verify(&url, &email, &token) {
        Ok(n) => n,
        Err(e) => {
            println!("failed");
            return Err(e);
        }
    };
    println!("signed in as {name}");

    let default_project = match opts.project {
        Some(p) => Some(p.trim().to_uppercase()).filter(|p| !p.is_empty()),
        None if interactive && !opts.token_stdin => {
            let keys = project_keys(&url, &email, &token);
            if !keys.is_empty() {
                println!("\nYour projects: {}", keys.join(", "));
            }
            let p = ask("Default project key for new tickets (Enter to skip)", saved.default_project.as_deref())?;
            Some(p.trim().to_uppercase()).filter(|p| !p.is_empty())
        }
        None => saved.default_project.clone(),
    };

    if let (Some(old_url), Some(old_email)) = (&saved.url, &saved.email) {
        if old_url != &url || !old_email.eq_ignore_ascii_case(&email) {
            config::delete_token(old_url, old_email);
        }
    }
    let source = config::store_token(&url, &email, &token)?;
    config::write_settings(&Settings {
        url: Some(url.clone()),
        email: Some(email.clone()),
        default_project,
        default_board: saved.default_board,
    })?;

    println!("\nDone. Your token is saved in {}.", source.describe());
    if source == TokenSource::File {
        println!("No system keyring was available, so it is stored in a file only your user can read.");
    }
    println!("Your agent can use Jira now. Check any time with: \"{}\" status", config::exe_path());
    Ok(())
}

pub fn status() -> Result<(), String> {
    let (url, email, s) = config::site_and_email();
    let url = url.map(|u| config::normalize_url(&u)).transpose()?;
    println!("Site:     {}", url.as_deref().unwrap_or("not set"));
    println!("Email:    {}", email.as_deref().unwrap_or("not set"));
    let project = std::env::var("JIRA_DEFAULT_PROJECT")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .or(s.default_project);
    println!("Project:  {}", project.as_deref().unwrap_or("none"));
    let (url, email) = match (url, email) {
        (Some(u), Some(e)) => (u, e),
        _ => return Err(config::not_connected()),
    };
    let (token, source) = match config::read_token(&url, &email) {
        Some(t) => t,
        None => {
            println!("Token:    missing");
            return Err(config::not_connected());
        }
    };
    println!("Token:    saved in {}", source.describe());
    let name = verify(&url, &email, &token)?;
    println!("Status:   connected as {name}");
    Ok(())
}

pub fn logout() -> Result<(), String> {
    let (url, email, _) = config::site_and_email();
    let removed = match (url, email) {
        (Some(u), Some(e)) => match config::normalize_url(&u) {
            Ok(u) => config::delete_token(&u, &e),
            Err(_) => false,
        },
        _ => false,
    };
    config::delete_settings();
    if removed {
        println!("Signed out. The saved token and settings were removed.");
    } else {
        println!("Signed out. No saved token was found.");
    }
    println!("To fully revoke the token, delete it at {}", config::TOKEN_URL);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn test_login_args() {
        let a = parse_login_args(&s(&["--url", "acme", "--email=a@b.c", "--token-stdin"])).unwrap();
        assert_eq!(a.url.as_deref(), Some("acme"));
        assert_eq!(a.email.as_deref(), Some("a@b.c"));
        assert!(a.token_stdin);
        assert!(parse_login_args(&s(&["--token", "secret"])).is_err());
        assert!(parse_login_args(&s(&["--token=secret"])).is_err());
        assert!(parse_login_args(&s(&["--url"])).is_err());
    }
}
