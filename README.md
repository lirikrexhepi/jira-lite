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
- "Create an epic for onboarding and put PROJ-12 and PROJ-13 under it"
- "Tag PROJ-40 with frontend"

## Tools

| Tool | What it does |
|---|---|
| `search` | Find tickets with JQL |
| `get_issue` | Read a ticket with its comments, subtasks, links and attachments |
| `get_attachment` | Look at an image attachment |
| `get_transitions` | List the statuses a ticket can move to |
| `list_projects` | List projects and their issue types |
| `create_issue` | Create a task, bug or epic, with labels, priority and parent epic |
| `update_issue` | Edit the summary, description, priority, labels or parent epic |
| `transition_issue` | Change the status, optionally with a comment |
| `assign_issue` | Assign to you, a teammate or nobody |
| `add_comment`, `edit_comment` | Comment on a ticket |
| `move_to_board` | Move tickets from the backlog onto the board |
| `change_issue_type` | Turn subtasks into tasks and keep their keys |
| `delete_issue` | Delete a ticket, only when you explicitly ask |
| `jira_request` | Call any Jira REST endpoint, for anything not covered above |
| `save_tool`, `remove_tool` | Turn a `jira_request` call into your own tool |

## It grows with you

jira-lite ships with the basics. When you ask for something it has no tool for, like linking tickets, setting a due date or adding a watcher, your agent does it through `jira_request`. If you're likely to need it again, it offers to save it as a tool.

Saved tools live in `~/.jira-lite/tools`, appear next to the built-in ones and belong only to you. To share one, send the JSON file to a teammate.

## Security

- Your token is stored in Windows Credential Manager or the macOS Keychain. It never goes into agent config files, command lines or the chat.
- `~/.jira-lite/config.json` only holds your site, email and default project.
- It only talks to your Jira site, over HTTPS. `jira_request` and saved tools can only reach its REST API.
- It acts as you: everything it does shows up under your name, with your permissions.

## Commands

| | |
|---|---|
| `jira-lite login` | Sign in or switch account |
| `jira-lite status` | Show the connection and test it |
| `jira-lite logout` | Remove the saved token and settings |
| `jira-lite --read-only` | Run with read tools and GET requests only |

To update, run the install again. To uninstall, run `jira-lite logout`, delete `~/.jira-lite`, remove `jira` from your agent's MCP config, and delete the token on the Atlassian page above.
