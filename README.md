# jira-lite

Jira for your AI agent. A small, fast MCP server that lets Claude Code, Cursor, Codex, Antigravity and other agents read and update Jira Cloud tickets.

## Install

Paste this to your agent:

```
Install the Jira MCP server from https://github.com/lirikrexhepi/jira-lite by following its INSTALL.md
```

It downloads jira-lite and adds it to its config. You only do one thing yourself: sign in.

## Sign in

When the agent asks, run `jira-lite login` in a terminal. It asks for:

1. **Jira site**: the address you open Jira at, like `yourcompany.atlassian.net`
2. **Email**: your Atlassian account email
3. **API token**:
   - Open [id.atlassian.com/manage-profile/security/api-tokens](https://id.atlassian.com/manage-profile/security/api-tokens)
   - Click **Create API token** (not "with scopes")
   - Name it, pick an expiry date, copy it
   - Paste it into the terminal (it stays hidden)
4. **Default project** (optional): the project new tickets go to, like `PROJ`

It checks the token with Jira and you're done.

## Use it

Just ask your agent:

- "What's on my plate?"
- "Create a bug for the broken login button and put it in progress"
- "Move PROJ-123 to review and comment that it's ready"
- "Summarize PROJ-88 and its comments"

It can search, read tickets (with comments, subtasks, links and images), create, edit, comment, change status, assign, move to the board and change issue types. It only deletes a ticket when you explicitly ask.

## Security

- Your token is stored in Windows Credential Manager or the macOS Keychain. It never goes into agent config files, command lines or the chat.
- `~/.jira-lite/config.json` only holds your site, email and default project.
- It only talks to your Jira site, over HTTPS.
- It acts as you: everything it does shows up under your name, with your permissions.

## Commands

| | |
|---|---|
| `jira-lite login` | Sign in or switch account |
| `jira-lite status` | Show the connection and test it |
| `jira-lite logout` | Remove the saved token and settings |
| `jira-lite --read-only` | Run with read tools only |

To update, run the install again. To uninstall, run `jira-lite logout`, delete `~/.jira-lite`, remove `jira` from your agent's MCP config, and delete the token on the Atlassian page above.
