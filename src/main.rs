mod adf;
mod cli;
mod config;
mod custom;
mod jira;
mod read;
mod server;
mod tools;
mod write;

use std::io::IsTerminal;

const HELP: &str = "jira-lite: a small Jira Cloud MCP server

Usage:
  jira-lite login      Connect to Jira (asks for your site, email and API token)
  jira-lite status     Show the saved connection and test it
  jira-lite logout     Remove the saved token and settings
  jira-lite            Run the MCP server over stdio (what your agent starts)
  jira-lite --read-only  Run the MCP server with read tools only
  jira-lite --version

login options:
  --url <site>  --email <email>  --project <KEY>  --token-stdin  --no-browser";

fn report(result: Result<(), String>) -> i32 {
    match result {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("Error: {e}");
            1
        }
    }
}

fn read_only_requested(args: &[String]) -> bool {
    if args.iter().any(|a| a == "--read-only") {
        return true;
    }
    matches!(
        std::env::var("JIRA_READ_ONLY").map(|v| v.trim().to_lowercase()).as_deref(),
        Ok("1") | Ok("true") | Ok("yes")
    )
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match args.first().map(|s| s.as_str()) {
        None if std::io::stdin().is_terminal() => {
            println!("{HELP}");
            0
        }
        None | Some("serve") | Some("mcp") | Some("--read-only") => {
            server::run(read_only_requested(&args));
            0
        }
        Some("login") => report(cli::login(&args[1..])),
        Some("status") => report(cli::status()),
        Some("logout") => report(cli::logout()),
        Some("--version") | Some("-V") | Some("version") => {
            println!("jira-lite {}", env!("CARGO_PKG_VERSION"));
            0
        }
        Some("help") | Some("--help") | Some("-h") => {
            println!("{HELP}");
            0
        }
        Some(other) => {
            eprintln!("Unknown command: {other}\n\n{HELP}");
            2
        }
    };
    std::process::exit(code);
}
