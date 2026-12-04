# Installing jira-lite (for AI agents)

You are installing jira-lite, a stdio MCP server for Jira Cloud, for the user you are working with. Follow the steps in order.

Rules:

- Never ask the user to paste their API token into the chat, and never put a token in a command line, config file or environment variable. `jira-lite login` asks for it privately.
- Install only into the user's home folder. No `sudo` or admin rights.
- When editing an existing MCP config file, merge the `jira` entry in. Keep every other server and setting.

## 1. Download

macOS / Linux:

```sh
curl -fsSL https://raw.githubusercontent.com/lirikrexhepi/jira-lite/main/install.sh | JIRA_LITE_NO_LOGIN=1 sh
```

Windows (PowerShell):

```powershell
$env:JIRA_LITE_NO_LOGIN = '1'; irm https://raw.githubusercontent.com/lirikrexhepi/jira-lite/main/install.ps1 | iex
```

The script downloads the latest release, verifies its SHA-256 checksum and installs it to:

- macOS / Linux: `~/.jira-lite/bin/jira-lite`
- Windows: `%USERPROFILE%\.jira-lite\bin\jira-lite.exe`

Below, `<path>` means that file as a full absolute path (expand `~` and `%USERPROFILE%`). On Windows, write it with forward slashes in JSON and TOML files, like `C:/Users/name/.jira-lite/bin/jira-lite.exe`.

If the script can't run, download the asset for the platform from https://github.com/lirikrexhepi/jira-lite/releases/latest (`jira-lite-windows-x64.exe`, `jira-lite-macos-arm64`, `jira-lite-macos-x64`, `jira-lite-linux-x64`, `jira-lite-linux-arm64`), check it against `SHA256SUMS`, save it to the path above and make it executable.

Check it runs: `<path> --version`

## 2. Sign the user in

Run `<path> status`. If it prints `Status:   connected as ...`, skip to step 3.

Otherwise the user signs in themselves, in a real terminal, because the token is typed hidden. Open one for them:

- Windows: `Start-Process powershell -ArgumentList '-NoExit', '-Command', "& '<path>' login"`
- macOS: `osascript -e 'tell application "Terminal" to do script "<path> login"' -e 'tell application "Terminal" to activate'`
- Linux, or if opening fails: ask the user to run `<path> login` in their terminal.

Tell the user briefly what it will ask:

- **Jira site**: the address they open Jira at, like `yourcompany.atlassian.net`
- **Email**: their Atlassian account email
- **API token**: create it at https://id.atlassian.com/manage-profile/security/api-tokens with **Create API token** (not "with scopes"), copy it and paste it into the terminal
- **Default project** (optional): the project key new tickets go to

Wait until they say they're done, then run `<path> status` again and confirm it shows `connected as <name>`.

## 3. Add it to the agent

Add a server named `jira` that runs `<path>` with no arguments and no environment variables. Configure the agent you are running in. Then ask the user whether they also use any of the others listed here and want it there too.

**Claude Code**

```sh
claude mcp add --scope user jira -- "<path>"
```

**Cursor**: `~/.cursor/mcp.json`

```json
{ "mcpServers": { "jira": { "command": "<path>" } } }
```

**Codex**

```sh
codex mcp add jira -- "<path>"
```

or `~/.codex/config.toml`:

```toml
[mcp_servers.jira]
command = "<path>"
```

**Antigravity**: `~/.gemini/config/mcp_config.json` (older versions use `~/.gemini/antigravity/mcp_config.json`. Use the one that exists. In the app, MCP Servers > Manage > View raw config opens the right file.)

```json
{ "mcpServers": { "jira": { "type": "stdio", "command": "<path>" } } }
```

**Gemini CLI**: `~/.gemini/settings.json`

```json
{ "mcpServers": { "jira": { "command": "<path>" } } }
```

**VS Code (Copilot)**

```sh
code --add-mcp "{\"name\":\"jira\",\"command\":\"<path>\"}"
```

**OpenCode**: `~/.config/opencode/opencode.json`

```json
{ "mcp": { "jira": { "type": "local", "command": ["<path>"], "enabled": true } } }
```

**Windsurf**: `~/.codeium/windsurf/mcp_config.json`

```json
{ "mcpServers": { "jira": { "command": "<path>" } } }
```

**Anything else**: a stdio MCP server whose command is `<path>`.

For read-only access, which hides every tool that changes Jira and limits `jira_request` to GET, add the argument `--read-only`.

## 4. Finish

Tell the user to restart the agent or reload its MCP servers so the `jira` tools appear (Claude Code and Codex: start a new session; Cursor: Settings > MCP). Then suggest a first try: "What Jira tickets are assigned to me?"

## What the user gets

Built-in tools: `search`, `get_issue`, `get_attachment`, `get_transitions`, `list_projects`, `create_issue`, `update_issue`, `transition_issue`, `assign_issue`, `add_comment`, `edit_comment`, `move_to_board`, `change_issue_type`, `delete_issue`.

Custom tools:

- `jira_request` calls any Jira REST endpoint on the user's site. Use it when no built-in tool fits, such as issue links, due dates, watchers, components or sprints. Tell the user before changing anything with it.
- `save_tool` saves a working request as a named tool in `~/.jira-lite/tools`, so it is a single call next time. Offer this when the user is likely to repeat the task.
- `remove_tool` deletes a saved tool.

The server also sends these rules to the agent automatically when it connects.

## Troubleshooting

- `Jira is not connected yet`: the user hasn't signed in. Repeat step 2. No restart is needed after signing in.
- `401`: the token expired or was revoked. Have the user run `<path> login` again with a new token.
- `403` or `404` on a ticket: the user's Jira account has no access to that project.
- macOS asks whether jira-lite may use the keychain: choose **Always Allow**. It asks again after updates.
- Updating: re-run step 1. The sign-in is kept.
