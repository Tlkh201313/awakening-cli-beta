# User Guide — AWAKENED CLI

> **Version:** 0.1-dev  
> **Target:** First-time users and developers using AWAKENED for coding tasks
>
> **⚠️ Disclaimer:** This guide describes the **target v0.1 interface**. Some commands and features (marked with *(planned)*) are not yet implemented. See `ROADMAP.md` for current phase status.

---

## 1. Quick Start

After [installing](INSTALL.md) and [setting up](SETUP.md), start AWAKENED:

```bash
# Interactive TUI mode
awakened

# Or with a specific directory
awakened --cwd /path/to/project
```

---

## 2. Core Concepts

### Session

A **session** is a persistent conversation with the agent. It includes:
- Message history
- Tool call history
- Checkpoints
- Memory entries

Sessions survive crashes and can be resumed.

### Turn

A **turn** is one cycle of:
1. User prompt →
2. Agent thinks →
3. Tool calls (optional) →
4. Tool results →
5. Agent responds

### Tool

AWAKENED can invoke **tools** — functions that read files, run shell commands, edit code, or interact with git. Every tool has safety metadata (timeout, retry safety, side effects).

### Checkpoint

Before destructive operations (file writes, git operations), AWAKENED creates a **checkpoint** so you can roll back.

---

## 3. Modes of Operation

### TUI Mode (Default)

The terminal UI is the primary interface. Features:
- Streaming agent responses
- Syntax-highlighted code blocks
- Diff viewer for proposed changes
- Tool approval modal for destructive actions
- Session browser sidebar

```bash
awakened
```

### Server Mode

Run AWAKENED as a background server for remote or multi-client access:

```bash
awakened server --port 8080
```

Communicates via NDJSON over HTTP/WebSocket.

### Daemon + Client Mode

For fastest startup, keep the runtime warm:

```bash
# Terminal 1: Start daemon
awakened daemon

# Terminal 2: Attach lightweight client
awakened client
```

---

## 4. Basic Workflow

### Ask a Question

```
[You] How does the authentication flow work in this project?
```

AWAKENED will:
1. Read relevant files
2. Explain the flow
3. Cite specific file paths and line numbers

### Request a Change

```
[You] Refactor the error handling in src/db.rs to use thiserror
```

AWAKENED will:
1. Read the file
2. Show a diff
3. Wait for your approval
4. Apply the change
5. Run tests (if configured)

### Run a Shell Command

```
[You] Run cargo test and tell me what failed
```

AWAKENED will:
1. Execute `cargo test`
2. Parse the output
3. Summarize failures with file locations

### Search the Codebase

```
[You] Find all uses of the deprecated Config struct
```

AWAKENED will:
1. Search across the repository
2. List files and line numbers
3. Optionally generate a patch to migrate them

---

## 5. Tool Approval

Destructive tools require explicit approval. The approval modal shows:
- Tool name and parameters
- Expected side effects
- Whether the operation is retry-safe
- One-click Approve / Deny / Always Allow

You can configure the default permission mode:

```toml
[permissions]
mode = "auto"   # auto | read_only | dont_ask | plan | bypass
```

Modes:
- `auto`: Auto-approve safe tools (reads, searches), ask for writes
- `read_only`: Only allow read operations
- `dont_ask`: Auto-approve all tools without prompting
- `plan`: Require approval for entire plans before execution
- `bypass`: Allow everything (dangerous)

---

## 6. Session Management

### Save a Session *(planned)*

Sessions auto-save after every turn. Manual save:

```
[You] /save
```

### List Sessions *(planned)*

```
[You] /sessions
```

### Resume a Session *(planned)*

```bash
awakened --resume <session-id>
```

Or from within TUI:

```
[You] /resume <session-id>
```

### Export a Session *(planned)*

```
[You] /export markdown session.md
```

---

## 7. Git Integration

AWAKENED understands git context:

```
[You] Show me the diff for the last 3 commits
[You] Create a branch fix-auth and commit these changes
[You] What files are uncommitted?
```

Safety: Force push, `git clean -fd`, and `git reset --hard` are blocked by default.

---

## 8. MCP (Model Context Protocol)

AWAKENED can load external MCP servers for additional tools:

### Auto-Discovery

Place `.claude/mcp.json` in your project root or home directory. AWAKENED loads it on startup.

### Manual Registration *(planned)*

```
[You] /mcp add filesystem npx -y @modelcontextprotocol/server-filesystem /path/to/project
```

### List Loaded Servers *(planned)*

```
[You] /mcp list
```

---

## 9. Configuration

### Config File Locations

| Platform | Path |
|---|---|
| Linux | `~/.config/awakened/config.toml` |
| macOS | `~/Library/Application Support/awakened/config.toml` |
| Windows | `%APPDATA%\awakened\config.toml` |

### Key Options

```toml
[provider]
default = "anthropic"

[provider.anthropic]
api_key = "${ANTHROPIC_API_KEY}"
model = "claude-3-5-sonnet-latest"

[tui]
theme = "default"
animation = false
sidebar_width = 32

[permissions]
mode = "ask"

[memory]
enabled = true
max_entries = 1000

[performance]
streaming = true
parallel_tools = false
```

---

## 10. Keyboard Shortcuts (TUI) *(planned)*

| Key | Action |
|---|---|
| `Ctrl+C` | Cancel current operation |
| `Ctrl+D` | Exit |
| `Tab` | Switch focus (input → sidebar → output) |
| `↑ / ↓` | Scroll output |
| `Ctrl+S` | Save session |
| `Ctrl+R` | Resume last session |
| `Esc` | Close modal / cancel approval |

---

## 11. Troubleshooting

### "No provider configured"

Set `ANTHROPIC_API_KEY` or add a provider block to `config.toml`.

### Slow first response

Ensure you are using the daemon mode (`awakened daemon`) or that your provider API key is valid.

### Tool execution blocked

Check your permission mode (`/permissions` or config). If in `readonly`, switch to `ask` or `auto`.

### Session not saving

Ensure `shutdown()` is wired (see `ROADMAP.md` Phase 0). This is a known issue in current development builds.

---

## 12. Getting Help *(planned)*

```
[You] /help
[You] /help tools
[You] /help config
```

Or consult:
- `ROADMAP.md` — Strategic plan and architecture
- `ARCHITECTURE.md` — Technical blueprint
- `DESIGN_SPEC.md` — TUI design system
- `SETUP.md` — Development setup

---

*This guide covers the v0.1 target interface. Some features may not yet be implemented. Refer to `ROADMAP.md` for current phase status.*
