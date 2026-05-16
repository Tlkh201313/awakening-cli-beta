# AWAKENED Implementation Plan

> Rust-powered CLI framework combining jcode's speed with Claude Code's features.
> **Version:** 0.1.0 → 1.0.0 | **Timeline:** 12 weeks | **Crates:** 10

---

## Current Scaffold Status

All 10 crates exist with skeleton code: trait definitions, basic structures, placeholder implementations.
No crate has real business logic, LLM integration, or production-ready tool implementations.

| Crate | Files | Status |
|-------|-------|--------|
| `awakened` | `src/main.rs` | CLI scaffold with 3 subcommands (server, tui, run) |
| `awakened-core` | `runtime.rs`, `turn.rs`, `error.rs` | Runtime struct + turn loop (placeholder) |
| `awakened-config` | `config.rs`, `loader.rs` | TOML types + fallback loader + ArcSwap hot-reload |
| `awakened-server` | `server.rs`, `handlers.rs`, `session.rs` | Axum HTTP server with REST endpoints |
| `awakened-tui` | `tui.rs`, `app.rs`, `widgets.rs` | Basic ratatui event loop + simple message list |
| `awakened-tools` | `tool.rs`, `registry.rs` | Tool trait + registry (no built-in tools) |
| `awakened-skills` | `skill.rs`, `registry.rs` | Skill trait + registry + auto-activate stub |
| `awakened-agents` | `agent.rs`, `manager.rs` | Agent trait + manager (no orchestrator logic) |
| `awakened-plugins` | `plugin.rs`, `registry.rs` | Plugin trait + registry + dynamic loading stub |
| `awakened-memory` | `memory.rs`, `session.rs`, `store.rs` | JSON file persistence (no embeddings/RAG) |

---

## Phase 1: Foundation (Weeks 1-2)

**Goal:** Working CLI that can start, load config, run placeholder turns, and accept HTTP connections.

### 1.1 Core Agent Runtime

**Effort:** 4 days | **Risk:** Medium (LLM provider abstraction complexity)

| # | Task | File | Depends | Acceptance Criteria |
|---|------|------|---------|---------------------|
| 1.1.1 | Define `RuntimeConfig` with model provider, API key, endpoint | `crates/awakened-core/src/config.rs` | — | Struct serializable, validates required fields |
| 1.1.2 | Implement `Provider` trait (open, anthropic, local) | `crates/awakened-core/src/provider.rs` | 1.1.1 | Trait with `chat()`, `stream()` methods; 2 implementations |
| 1.1.3 | Replace placeholder `execute_turn()` with real provider call | `crates/awakened-core/src/runtime.rs:78-92` | 1.1.2 | Turn returns actual LLM response or structured error |
| 1.1.4 | Implement streaming turn execution | `crates/awakened-core/src/runtime.rs` | 1.1.2 | `run_turn_stream()` yields `Stream<String>` chunks |
| 1.1.5 | Add tool-call extraction from LLM response | `crates/awakened-core/src/turn.rs` | — | `ToolCall` populated from provider response format |
| 1.1.6 | Implement turn loop with tool-call replay | `crates/awakened-core/src/runtime.rs:129-139` | 1.1.3, 1.1.5 | Loop: prompt → LLM → tool calls → execute → replay → final |
| 1.1.7 | Add cancellation token support | `crates/awakened-core/src/runtime.rs` | — | `shutdown()` cancels in-flight turns via `tokio_util::sync::CancellationToken` |
| 1.1.8 | Expand `CoreError` with provider/tool/timeout variants | `crates/awakened-core/src/error.rs` | 1.1.2, 1.1.5 | All error paths return typed `CoreError`, not `anyhow` |

**Acceptance Criteria (Phase 1.1):**
- `awakened run "hello"` executes a turn through a configured provider
- Tool calls detected in LLM response are executed and results replayed
- `Ctrl+C` cancels in-flight turn within 500ms
- All errors are typed (no `unwrap()`, no `anyhow` in public API)

### 1.2 Configuration System

**Effort:** 3 days | **Risk:** Low

| # | Task | File | Depends | Acceptance Criteria |
|---|------|------|---------|---------------------|
| 1.2.1 | Add `ModelConfig` (provider, model, api_key, base_url) | `crates/awakened-config/src/config.rs` | — | Supports env var override via `#[serde(default)]` |
| 1.2.2 | Add `SkillsConfig` (dirs, auto_detect) | `crates/awakened-config/src/config.rs` | — | Parses skill directory paths from TOML |
| 1.2.3 | Add `PluginsConfig` (dirs, marketplace_url) | `crates/awakened-config/src/config.rs` | — | Parses plugin directory + marketplace URL |
| 1.2.4 | Implement config file watcher (hot-reload) | `crates/awakened-config/src/watcher.rs` | — | Uses `notify` crate; emits `ConfigChanged` event on file modify |
| 1.2.5 | Wire `SharedConfig` into hot-reload loop | `crates/awakened-config/src/lib.rs` | 1.2.4 | `SharedConfig::watch()` spawns background task, updates via `ArcSwap` |
| 1.2.6 | Add config validation (required fields, ranges) | `crates/awakened-config/src/validate.rs` | 1.2.1 | Returns `Vec<ConfigWarning>` for soft errors, `ConfigError` for hard |
| 1.2.7 | Add `awakened init` command to generate default config | `crates/awakened/src/main.rs` | — | Creates `~/.config/awakened/config.toml` with commented defaults |

**Acceptance Criteria (Phase 1.2):**
- `awakened init` generates valid config file
- Modifying config.toml while running updates `SharedConfig` without restart
- Invalid config produces clear error message with field path
- API keys can be set via `AWAKENED_API_KEY` env var (overrides file)

### 1.3 CLI Entry Point

**Effort:** 2 days | **Risk:** Low

| # | Task | File | Depends | Acceptance Criteria |
|---|------|------|---------|---------------------|
| 1.3.1 | Add `init` subcommand | `crates/awakened/src/main.rs` | 1.2.7 | Generates config, prints path |
| 1.3.2 | Add `--model` flag to override default model | `crates/awakened/src/main.rs` | 1.2.1 | `--model claude-sonnet-4-20250514` overrides config |
| 1.3.3 | Add `--stream` flag for streaming output | `crates/awakened/src/main.rs` | 1.1.4 | `awakened run --stream "..."` prints chunks as they arrive |
| 1.3.4 | Add `doctor` subcommand for diagnostics | `crates/awakened/src/main.rs` | 1.2.6 | Checks config, API connectivity, terminal capabilities |
| 1.3.5 | Add shell completion generation | `crates/awakened/src/main.rs` | — | `awakened completion bash` outputs completion script |
| 1.3.6 | Add man page generation | `crates/awakened/src/main.rs` | — | `awakened man` outputs roff man page |

**Acceptance Criteria (Phase 1.3):**
- `awakened --help` shows all subcommands with descriptions
- `awakened doctor` reports config status, API key presence, terminal info
- Shell completion works in bash/zsh/fish
- Binary size < 15MB in release mode

### 1.4 Server Protocol

**Effort:** 3 days | **Risk:** Medium (protocol design)

| # | Task | File | Depends | Acceptance Criteria |
|---|------|------|---------|---------------------|
| 1.4.1 | Define NDJSON message protocol | `crates/awakened-server/src/protocol.rs` | — | `ServerMessage` enum: `TurnStart`, `Chunk`, `ToolCall`, `ToolResult`, `TurnEnd`, `Error` |
| 1.4.2 | Implement WebSocket endpoint for streaming | `crates/awakened-server/src/server.rs` | 1.4.1 | `/ws` endpoint using `axum::extract::ws` |
| 1.4.3 | Implement Unix socket endpoint (local-only) | `crates/awakened-server/src/server.rs` | 1.4.1 | `tokio::net::UnixListener` on `~/.awakened/awakened.sock` |
| 1.4.4 | Add session management to WebSocket handler | `crates/awakened-server/src/handlers.rs` | 1.4.2 | Each WS connection gets a `ServerSession`, messages routed by session |
| 1.4.5 | Add authentication token for server mode | `crates/awakened-server/src/auth.rs` | — | Bearer token in WS handshake; token from config or env |
| 1.4.6 | Implement graceful shutdown for server | `crates/awakened-server/src/server.rs` | 1.1.7 | `SIGTERM` drains connections, saves sessions, exits cleanly |

**Acceptance Criteria (Phase 1.4):**
- `awakened server` starts HTTP + WS + Unix socket listeners
- Client can connect via WS, send turn requests, receive streaming chunks
- Unix socket works for local IPC (no auth required)
- Server handles 10 concurrent WS connections without dropping

**Phase 1 Dependencies Graph:**
```
1.1.1 ──→ 1.1.2 ──→ 1.1.3 ──→ 1.1.6
  │               │        ┌──→ 1.1.4
  │               └────────→ 1.1.5
  │                        └──→ 1.1.7
  └─────────────────────────────→ 1.1.8

1.2.1 ──→ 1.2.4 ──→ 1.2.5
  │
  └──→ 1.2.6 ──→ 1.2.7
  │
  └──→ 1.2.2
  └──→ 1.2.3

1.1.3 ──→ 1.3.2
1.1.4 ──→ 1.3.3
1.2.7 ──→ 1.3.1
1.2.6 ──→ 1.3.4

1.1.2 ──→ 1.4.1 ──→ 1.4.2 ──→ 1.4.4
                    └──→ 1.4.3
                    └──→ 1.4.5
1.1.7 ──→ 1.4.6
```

**Phase 1 Performance Targets:**
- Startup time: < 100ms (cold), < 50ms (warm)
- Config load: < 10ms
- Single turn (no LLM): < 5ms overhead
- Binary size: < 15MB (release, stripped)

---

## Phase 2: TUI (Weeks 3-4)

**Goal:** Production-quality terminal UI with responsive layout, theming, and smooth rendering.

### 2.1 Terminal UI Foundation

**Effort:** 4 days | **Risk:** Medium (ratatui complexity)

| # | Task | File | Depends | Acceptance Criteria |
|---|------|------|---------|---------------------|
| 2.1.1 | Refactor `App` state machine | `crates/awakened-tui/src/app.rs` | — | States: `Normal`, `Input`, `Command`, `Help`, `Loading`; transitions via events |
| 2.1.2 | Implement two-column layout (sidebar + main) | `crates/awakened-tui/src/layout.rs` | — | Sidebar 20% width (sessions/skills), main 80% (conversation) |
| 2.1.3 | Implement `Tui` struct with crossterm lifecycle | `crates/awakened-tui/src/tui.rs` | 2.1.1 | Replaces inline event loop; proper setup/teardown; panic-safe restore |
| 2.1.4 | Add input buffer with history navigation | `crates/awakened-tui/src/input.rs` | — | Up/Down arrow cycles through command history; Ctrl+R search |
| 2.1.5 | Implement event handling with keybindings | `crates/awakened-tui/src/keymap.rs` | 2.1.1 | Configurable keymap: Enter=send, Esc=cancel, Ctrl+L=clear, / = search |
| 2.1.6 | Add loading spinner during turn execution | `crates/awakened-tui/src/widgets/spinner.rs` | 2.1.3 | Animated dots/braille spinner, 60fps |

**Acceptance Criteria (Phase 2.1):**
- TUI renders two-column layout at 60fps
- Input field supports history, search, multi-line (Shift+Enter)
- Loading indicator shows during LLM calls
- Terminal restored correctly on panic/exit

### 2.2 Color & Theme System

**Effort:** 2 days | **Risk:** Low

| # | Task | File | Depends | Acceptance Criteria |
|---|------|------|---------|---------------------|
| 2.2.1 | Define ANSI color constants | `crates/awakened-tui/src/theme/colors.rs` | — | Named constants: `ACCENT`, `USER_MSG`, `ASSISTANT_MSG`, `ERROR`, `SUCCESS`, `MUTED` |
| 2.2.2 | Implement `Theme` struct with palette | `crates/awakened-tui/src/theme/mod.rs` | 2.2.1 | Loads from config; supports `default`, `dark`, `light`, `nord`, `catppuccin` |
| 2.2.3 | Add true-color detection and fallback | `crates/awakened-tui/src/theme/detect.rs` | — | Checks `COLORTERM`, `TERM`; falls back to 256-color → 16-color |
| 2.2.4 | Implement theme switching at runtime | `crates/awakened-tui/src/theme/mod.rs` | 2.2.2 | `/theme dark` command switches without restart |

**Acceptance Criteria (Phase 2.2):**
- 5 built-in themes, all visually distinct
- True-color terminals get full RGB; legacy terminals get acceptable fallback
- Theme switch applies instantly (no restart)

### 2.3 Symbol System

**Effort:** 1 day | **Risk:** Low

| # | Task | File | Depends | Acceptance Criteria |
|---|------|------|---------|---------------------|
| 2.3.1 | Define Unicode symbol constants | `crates/awakened-tui/src/symbols.rs` | — | Agent: `◈`, Skill: `⚡`, Tool: `⚙`, Status: `●○◌`, Separator: `│─├└` |
| 2.3.2 | Add Unicode capability detection | `crates/awakened-tui/src/symbols.rs` | — | Detects font support; falls back to ASCII: `[*]`, `[S]`, `[T]`, `o`, `|`, `-` |
| 2.3.3 | Create `Symbols` struct for theme-aware rendering | `crates/awakened-tui/src/symbols.rs` | 2.3.1, 2.3.2 | Single source of truth; all widgets use it |

**Acceptance Criteria (Phase 2.3):**
- Unicode symbols render correctly on modern terminals
- ASCII fallback activates on Windows CMD / legacy terminals
- All widgets reference `Symbols` (no hardcoded characters)

### 2.4 Prompt & Context Bar

**Effort:** 2 days | **Risk:** Low

| # | Task | File | Depends | Acceptance Criteria |
|---|------|------|---------|---------------------|
| 2.4.1 | Implement input prompt widget | `crates/awakened-tui/src/widgets/prompt.rs` | 2.1.4, 2.2.1 | Shows `❯ ` prefix, current mode badge, character count |
| 2.4.2 | Implement context bar (active skills/tools) | `crates/awakened-tui/src/widgets/context_bar.rs` | 2.3.1 | Shows active skill icons, tool count, session name |
| 2.4.3 | Implement mode badges | `crates/awakened-tui/src/widgets/badge.rs` | 2.2.1 | `[NORMAL]`, `[INSERT]`, `[COMMAND]`, `[STREAMING]` with color coding |
| 2.4.4 | Add status bar with metrics | `crates/awakened-tui/src/widgets/status_bar.rs` | — | Shows: session name, turn count, token usage, latency |

**Acceptance Criteria (Phase 2.4):**
- Prompt widget shows mode, input length, active context
- Context bar updates when skills auto-activate
- Status bar shows real-time metrics (updated every turn)

### 2.5 Output Blocks

**Effort:** 3 days | **Risk:** Medium (text rendering complexity)

| # | Task | File | Depends | Acceptance Criteria |
|---|------|------|---------|---------------------|
| 2.5.1 | Implement message block widget | `crates/awakened-tui/src/widgets/message.rs` | 2.2.1, 2.3.1 | User/assistant/error variants with distinct styling; word wrap |
| 2.5.2 | Implement tool result block | `crates/awakened-tui/src/widgets/tool_result.rs` | 2.3.1, 2.5.1 | Shows tool name, args (collapsed), output; expandable |
| 2.5.3 | Implement streaming text widget | `crates/awakened-tui/src/widgets/streaming.rs` | 2.5.1 | Appends chunks in real-time; auto-scrolls; cursor blink |
| 2.5.4 | Implement error block | `crates/awakened-tui/src/widgets/error.rs` | 2.2.1, 2.3.1 | Red border, error icon, stack trace (collapsed), dismissible |
| 2.5.5 | Implement code block with syntax hints | `crates/awakened-tui/src/widgets/code.rs` | 2.5.1 | Detects language fence; monospace; scrollable if > 20 lines |
| 2.5.6 | Add scrollable message history | `crates/awakened-tui/src/widgets/history.rs` | 2.5.1 | PgUp/PgDown scrolls; scrollbar indicator; jumps to bottom on new msg |

**Acceptance Criteria (Phase 2.5):**
- Messages render with proper wrapping and spacing
- Tool results show collapsed by default, expand on click/Enter
- Streaming text updates smoothly without flicker
- Code blocks preserve formatting, scroll when tall
- History scrollable with keyboard navigation

### 2.6 Responsive Layouts

**Effort:** 2 days | **Risk:** Low

| # | Task | File | Depends | Acceptance Criteria |
|---|------|------|---------|---------------------|
| 2.6.1 | Define 4 breakpoint constants | `crates/awakened-tui/src/layout.rs` | — | Wide (>120), Medium (80-120), Narrow (40-80), Micro (<40) |
| 2.6.2 | Implement responsive layout engine | `crates/awakened-tui/src/layout.rs` | 2.1.2 | Computes `Layout` constraints based on terminal size |
| 2.6.3 | Wide layout: sidebar + main + status bar | `crates/awakened-tui/src/layout.rs` | 2.6.2 | Full two-column, context bar visible |
| 2.6.4 | Medium layout: collapsed sidebar + main | `crates/awakened-tui/src/layout.rs` | 2.6.2 | Sidebar shows icons only, main full height |
| 2.6.5 | Narrow layout: single column, tabbed | `crates/awakened-tui/src/layout.rs` | 2.6.2 | Tab switcher (conversation/skills/tools), no sidebar |
| 2.6.6 | Micro layout: minimal single column | `crates/awakened-tui/src/layout.rs` | 2.6.2 | Only prompt + latest message, no decorations |
| 2.6.7 | Handle terminal resize events | `crates/awakened-tui/src/tui.rs` | 2.6.2 | `CrosstermEvent::Resize` triggers layout recalculation |

**Acceptance Criteria (Phase 2.6):**
- TUI adapts gracefully when terminal is resized
- All 4 breakpoints render usable interfaces
- No text clipping or overflow at any size

**Phase 2 Dependencies Graph:**
```
2.1.1 ──→ 2.1.3 ──→ 2.1.6
  │         │
  └──→ 2.1.2 └──→ 2.1.5
  │         │
  └──→ 2.1.4 └──→ 2.4.1

2.2.1 ──→ 2.2.2 ──→ 2.2.4
  │         │
  │         └──→ 2.4.2
  │         └──→ 2.4.3
  │         └──→ 2.5.1
  │         └──→ 2.5.4
  │
  └──→ 2.2.3

2.3.1 ──→ 2.3.3
  │         │
  │         └──→ 2.5.1
  │         └──→ 2.5.2
  │         └──→ 2.5.4
  │
  └──→ 2.3.2

2.5.1 ──→ 2.5.2
  │         │
  │         └──→ 2.5.6
  ├──→ 2.5.3
  ├──→ 2.5.4
  └──→ 2.5.5

2.6.1 ──→ 2.6.2 ──→ 2.6.3
                    ├──→ 2.6.4
                    ├──→ 2.6.5
                    └──→ 2.6.6
                    └──→ 2.6.7
```

**Phase 2 Performance Targets:**
- Frame render: < 16ms (60fps)
- Input latency: < 50ms (key press to screen)
- Memory: < 50MB RSS during normal use
- No flicker during streaming updates

---

## Phase 3: Skills & Plugins (Weeks 5-6)

**Goal:** Working skill engine with SKILL.md parsing, auto-activation, and plugin hot-reload.

### 3.1 Skill Engine

**Effort:** 4 days | **Risk:** Medium (Markdown parsing edge cases)

| # | Task | File | Depends | Acceptance Criteria |
|---|------|------|---------|---------------------|
| 3.1.1 | Define SKILL.md frontmatter schema | `crates/awakened-skills/src/parser.rs` | — | YAML frontmatter: `name`, `description`, `trigger`, `tools`, `workflow` |
| 3.1.2 | Implement SKILL.md parser | `crates/awakened-skills/src/parser.rs` | 3.1.1 | Parses frontmatter + markdown body; returns `ParsedSkill` |
| 3.1.3 | Implement skill directory scanner | `crates/awakened-skills/src/scanner.rs` | 3.1.2 | Recursively finds `SKILL.md` files in configured dirs |
| 3.1.4 | Build `SkillRegistry` from scanned skills | `crates/awakened-skills/src/registry.rs` | 3.1.3 | Replaces placeholder; loads all skills at startup |
| 3.1.5 | Implement trigger matching (keyword/regex/glob) | `crates/awakened-skills/src/trigger.rs` | 3.1.1 | `should_activate()` uses trigger patterns from frontmatter |
| 3.1.6 | Implement skill workflow execution | `crates/awakened-skills/src/workflow.rs` | 3.1.2 | Parses workflow steps from SKILL.md body; executes sequentially |
| 3.1.7 | Add skill context injection into turn | `crates/awakened-core/src/runtime.rs` | 3.1.5 | Active skill instructions prepended to system prompt |

**Acceptance Criteria (Phase 3.1):**
- Skills in `~/.awakened/skills/` are auto-discovered at startup
- SKILL.md with `trigger: ["rust", "cargo"]` activates on matching input
- Skill workflow steps execute in order with tool access
- Skill instructions appear in system prompt when active

### 3.2 Plugin System

**Effort:** 3 days | **Risk:** High (dynamic loading complexity)

| # | Task | File | Depends | Acceptance Criteria |
|---|------|------|---------|---------------------|
| 3.2.1 | Define plugin manifest schema | `crates/awakened-plugins/src/manifest.rs` | — | `plugin.toml`: name, version, description, entry_point, capabilities |
| 3.2.2 | Implement plugin discovery from directories | `crates/awakened-plugins/src/discovery.rs` | 3.2.1 | Scans `~/.awakened/plugins/` for `plugin.toml` + `.so`/`.dll` |
| 3.2.3 | Implement dynamic library loading | `crates/awakened-plugins/src/loader.rs` | 3.2.2 | Uses `libloading`; exports `create_plugin()` symbol |
| 3.2.4 | Implement plugin sandbox (capability restrictions) | `crates/awakened-plugins/src/sandbox.rs` | 3.2.1 | Capabilities: `filesystem`, `network`, `shell`; enforced at call site |
| 3.2.5 | Implement plugin marketplace client | `crates/awakened-plugins/src/marketplace.rs` | 3.2.1 | Fetches plugin index from URL; `plugin install <name>` downloads |
| 3.2.6 | Wire plugin registry into runtime | `crates/awakened-core/src/runtime.rs` | 3.2.3 | Plugins loaded at startup; available to turns |

**Acceptance Criteria (Phase 3.2):**
- Plugins in `~/.awakened/plugins/` are discovered and loaded
- `plugin install <name>` downloads from marketplace
- Plugin capabilities enforced (no filesystem access without `filesystem` cap)
- Plugin errors don't crash the runtime

### 3.3 Hot-Reload

**Effort:** 2 days | **Risk:** Medium

| # | Task | File | Depends | Acceptance Criteria |
|---|------|------|---------|---------------------|
| 3.3.1 | Implement skill file watcher | `crates/awakened-skills/src/watcher.rs` | 3.1.3 | Uses `notify`; detects SKILL.md changes |
| 3.3.2 | Implement skill hot-reload | `crates/awakened-skills/src/registry.rs` | 3.3.1 | Modified skill re-parsed and replaced in registry |
| 3.3.3 | Implement plugin file watcher | `crates/awakened-plugins/src/watcher.rs` | 3.2.2 | Detects new/modified plugin files |
| 3.3.4 | Implement plugin hot-reload | `crates/awakened-plugins/src/registry.rs` | 3.3.3 | Unloads old `.so`, loads new; preserves active state if compatible |
| 3.3.5 | Add `/reload` TUI command | `crates/awakened-tui/src/commands.rs` | 3.3.2, 3.3.4 | Manually triggers skill + plugin reload |

**Acceptance Criteria (Phase 3.3):**
- Editing a SKILL.md file reloads the skill within 1 second
- Replacing a plugin `.so` file reloads without restart
- `/reload` command in TUI forces immediate reload
- Failed reloads produce error message, don't crash

### 3.4 Context Detection

**Effort:** 2 days | **Risk:** Low

| # | Task | File | Depends | Acceptance Criteria |
|---|------|------|---------|---------------------|
| 3.4.1 | Implement file-based context detection | `crates/awakened-skills/src/context.rs` | — | Detects `Cargo.toml` → rust skills, `package.json` → node skills, etc. |
| 3.4.2 | Implement input-based context detection | `crates/awakened-skills/src/context.rs` | 3.1.5 | Analyzes user input for keywords matching skill triggers |
| 3.4.3 | Implement git-based context detection | `crates/awakened-skills/src/context.rs` | — | Detects git repo, branch, recent commits for context |
| 3.4.4 | Wire context detection into turn loop | `crates/awakened-core/src/runtime.rs` | 3.4.1, 3.4.2, 3.4.3 | Before each turn, runs context detection → auto-activates skills |
| 3.4.5 | Add context indicator to TUI | `crates/awakened-tui/src/widgets/context_bar.rs` | 3.4.4 | Shows detected context (language, project type, git branch) |

**Acceptance Criteria (Phase 3.4):**
- Opening a Rust project auto-activates rust-related skills
- Typing "fix the database migration" activates database skills
- Git branch shown in context bar
- Context detection completes in < 50ms

**Phase 3 Dependencies Graph:**
```
3.1.1 ──→ 3.1.2 ──→ 3.1.3 ──→ 3.1.4
  │               │               │
  └──→ 3.1.5 ─────┘               └──→ 3.1.7
                    │
  3.1.2 ───────────→ 3.1.6

3.2.1 ──→ 3.2.2 ──→ 3.2.3 ──→ 3.2.6
  │         │
  ├──→ 3.2.4
  └──→ 3.2.5

3.1.3 ──→ 3.3.1 ──→ 3.3.2 ──→ 3.3.5
3.2.2 ──→ 3.3.3 ──→ 3.3.4 ──→ 3.3.5

3.1.5 ──→ 3.4.2 ──→ 3.4.4 ──→ 3.4.5
3.4.1 ──→ 3.4.4
3.4.3 ──→ 3.4.4
```

**Phase 3 Performance Targets:**
- Skill discovery (100 skills): < 200ms
- SKILL.md parse: < 5ms per file
- Context detection: < 50ms
- Hot-reload: < 1s from file change to active
- Plugin load: < 500ms per plugin

---

## Phase 4: Agents & Tools (Weeks 7-8)

**Goal:** Full sub-agent orchestration with built-in tools and permission system.

### 4.1 Agent Orchestrator

**Effort:** 4 days | **Risk:** High (concurrency complexity)

| # | Task | File | Depends | Acceptance Criteria |
|---|------|------|---------|---------------------|
| 4.1.1 | Implement `SubAgent` struct with channels | `crates/awakened-agents/src/sub_agent.rs` | — | Spawn via `tokio::spawn`; communicates via `async_channel` |
| 4.1.2 | Implement agent spawn from template | `crates/awakened-agents/src/orchestrator.rs` | 4.1.1 | `spawn("investigator", prompt)` creates configured sub-agent |
| 4.1.3 | Implement agent chaining (output → input) | `crates/awakened-agents/src/orchestrator.rs` | 4.1.2 | `chain([agent_a, agent_b])` pipes A's output to B's input |
| 4.1.4 | Implement parallel agent execution | `crates/awakened-agents/src/orchestrator.rs` | 4.1.1 | `spawn_parallel([a, b, c])` runs concurrently, collects results |
| 4.1.5 | Implement agent timeout and cancellation | `crates/awakened-agents/src/sub_agent.rs` | 4.1.1 | `tokio::time::timeout` per agent; cancellation propagates |
| 4.1.6 | Implement agent result aggregation | `crates/awakened-agents/src/orchestrator.rs` | 4.1.4 | Merges parallel results; handles partial failures |
| 4.1.7 | Wire orchestrator into runtime turn loop | `crates/awakened-core/src/runtime.rs` | 4.1.2 | LLM can request sub-agent spawn via tool call |
| 4.1.8 | Add agent status display to TUI | `crates/awakened-tui/src/widgets/agent_status.rs` | 4.1.2 | Shows running agents, progress, ETA |

**Acceptance Criteria (Phase 4.1):**
- `spawn("investigator", "find all auth code")` creates sub-agent
- Sub-agents run concurrently with independent tool access
- Chained agents pass output between stages
- Timed-out agents are cancelled cleanly
- TUI shows active agent count and status

### 4.2 Tool Bus

**Effort:** 2 days | **Risk:** Low

| # | Task | File | Depends | Acceptance Criteria |
|---|------|------|---------|---------------------|
| 4.2.1 | Implement `ToolBus` wrapper around `ToolRegistry` | `crates/awakened-tools/src/bus.rs` | — | Adds permission checking, logging, metrics |
| 4.2.2 | Add tool execution logging | `crates/awakened-tools/src/bus.rs` | 4.2.1 | Logs: tool name, args (sanitized), duration, result size |
| 4.2.3 | Add tool execution metrics | `crates/awakened-tools/src/bus.rs` | 4.2.1 | Tracks: call count, avg duration, error rate per tool |
| 4.2.4 | Implement tool result caching | `crates/awakened-tools/src/cache.rs` | — | Caches idempotent tool results (e.g., `read` same file) |

**Acceptance Criteria (Phase 4.2):**
- All tool calls pass through `ToolBus`
- Tool execution logged with duration and result size
- Metrics available via `/stats` command
- Repeated reads of same file return cached result

### 4.3 Built-in Tools

**Effort:** 4 days | **Risk:** Medium (shell execution safety)

| # | Task | File | Depends | Acceptance Criteria |
|---|------|------|---------|---------------------|
| 4.3.1 | Implement `Read` tool | `crates/awakened-tools/src/tools/read.rs` | — | Reads file content; respects max size (100KB); returns error for binary |
| 4.3.2 | Implement `Write` tool | `crates/awakened-tools/src/tools/write.rs` | — | Writes file content; creates parent dirs; refuses paths outside workspace |
| 4.3.3 | Implement `Edit` tool | `crates/awakened-tools/src/tools/edit.rs` | 4.3.1 | `old_string` → `new_string` replacement; validates exact match |
| 4.3.4 | Implement `Shell` tool | `crates/awakened-tools/src/tools/shell.rs` | — | Executes command; captures stdout/stderr; timeout (30s); working dir |
| 4.3.5 | Implement `Grep` tool | `crates/awakened-tools/src/tools/grep.rs` | — | Regex search in files; respects `.gitignore`; returns file:line:match |
| 4.3.6 | Implement `Glob` tool | `crates/awakened-tools/src/tools/glob.rs` | — | Pattern matching; returns file list; respects `.gitignore` |
| 4.3.7 | Implement `WebFetch` tool | `crates/awakened-tools/src/tools/web_fetch.rs` | — | HTTP GET; extracts text content; respects robots.txt; timeout (10s) |
| 4.3.8 | Implement `TodoWrite` tool | `crates/awakened-tools/src/tools/todo.rs` | — | Manages task list in session; add/update/complete/list |
| 4.3.9 | Register all built-in tools at startup | `crates/awakened-core/src/runtime.rs` | 4.3.1-4.3.8 | All tools available in every turn |

**Acceptance Criteria (Phase 4.3):**
- `read` tool returns file content with line numbers
- `write` tool creates files safely (no path traversal)
- `shell` tool respects timeout, captures output, limits to workspace
- `grep` and `glob` respect `.gitignore`
- `web_fetch` extracts readable text from HTML
- All tools return structured `ToolResult` with success/error

### 4.4 Tool Permissions

**Effort:** 2 days | **Risk:** Medium

| # | Task | File | Depends | Acceptance Criteria |
|---|------|------|---------|---------------------|
| 4.4.1 | Define permission model | `crates/awakened-tools/src/permissions.rs` | — | Levels: `Allow`, `Deny`, `Ask`; per-tool, per-path |
| 4.4.2 | Implement sandbox policy engine | `crates/awakened-tools/src/sandbox.rs` | 4.4.1 | Evaluates tool call against policy; returns Allow/Deny/Ask |
| 4.4.3 | Implement path restriction (workspace-only) | `crates/awakened-tools/src/sandbox.rs` | 4.4.2 | File tools restricted to workspace root + subdirs |
| 4.4.4 | Implement interactive permission prompts | `crates/awakened-tui/src/widgets/permission_prompt.rs` | 4.4.2 | TUI shows "Allow shell: rm -rf?" with Allow/Deny/Always options |
| 4.4.5 | Add permission config to TOML | `crates/awakened-config/src/config.rs` | 4.4.1 | `[permissions]` section with tool-level defaults |
| 4.4.6 | Implement "always allow" persistence | `crates/awakened-tools/src/permissions.rs` | 4.4.4 | "Always" choice saved to config, not asked again |

**Acceptance Criteria (Phase 4.4):**
- Destructive commands (`rm`, `drop`) require explicit approval
- File access restricted to workspace directory
- "Always allow" choice persists across sessions
- Permission policy configurable via TOML

**Phase 4 Dependencies Graph:**
```
4.1.1 ──→ 4.1.2 ──→ 4.1.3
  │         │         │
  ├──→ 4.1.4 ──→ 4.1.6
  │         │
  ├──→ 4.1.5
  │
  └──→ 4.1.7
       │
  4.1.2 └──→ 4.1.8

4.2.1 ──→ 4.2.2
  │         │
  ├──→ 4.2.3
  └──→ 4.2.4

4.3.1 ──→ 4.3.3 ──→ 4.3.9
4.3.2 ───────────→ 4.3.9
4.3.4 ───────────→ 4.3.9
4.3.5 ───────────→ 4.3.9
4.3.6 ───────────→ 4.3.9
4.3.7 ───────────→ 4.3.9
4.3.8 ───────────→ 4.3.9

4.4.1 ──→ 4.4.2 ──→ 4.4.3
  │         │         │
  │         ├──→ 4.4.4
  │         │
  └──→ 4.4.5

4.4.4 ──→ 4.4.6

4.2.1 ──→ 4.4.2  (ToolBus uses sandbox)
4.3.9 ──→ 4.4.2  (Built-in tools registered with permissions)
```

**Phase 4 Performance Targets:**
- Sub-agent spawn: < 100ms
- Tool execution overhead: < 5ms (excluding tool work)
- Shell tool timeout: exactly 30s (not 30s + overhead)
- Permission check: < 1ms per call

---

## Phase 5: Memory & Intelligence (Weeks 9-10)

**Goal:** Persistent memory with semantic search, embeddings, and RAG on previous sessions.

### 5.1 Memory System

**Effort:** 3 days | **Risk:** Medium (storage backend choice)

| # | Task | File | Depends | Acceptance Criteria |
|---|------|------|---------|---------------------|
| 5.1.1 | Replace JSON file store with SQLite | `crates/awakened-memory/src/store.rs` | — | Uses `rusqlite` or `sqlx`; tables: sessions, messages, memories, embeddings |
| 5.1.2 | Implement message persistence | `crates/awakened-memory/src/store.rs` | 5.1.1 | Every turn's messages saved atomically |
| 5.1.3 | Implement session CRUD | `crates/awakened-memory/src/store.rs` | 5.1.1 | Create, list, load, delete sessions with metadata |
| 5.1.4 | Implement memory consolidation | `crates/awakened-memory/src/consolidate.rs` | 5.1.1 | Merges related short-term memories into long-term summaries |
| 5.1.5 | Implement memory importance decay | `crates/awakened-memory/src/decay.rs` | 5.1.1 | Older entries decay; low-importance entries pruned |
| 5.1.6 | Add memory retrieval API | `crates/awakened-memory/src/store.rs` | 5.1.1 | `search(query)`, `recent(n)`, `by_session(id)` |

**Acceptance Criteria (Phase 5.1):**
- All sessions and messages persisted to SQLite
- Session list loads in < 50ms (1000 sessions)
- Memory consolidation runs without blocking turns
- Importance decay prunes stale entries automatically

### 5.2 Embeddings

**Effort:** 4 days | **Risk:** High (ONNX integration complexity)

| # | Task | File | Depends | Acceptance Criteria |
|---|------|------|---------|---------------------|
| 5.2.1 | Add `ort` (ONNX Runtime) dependency | `crates/awakened-memory/Cargo.toml` | — | Compiles on Linux/macOS/Windows |
| 5.2.2 | Bundle embedding model (all-MiniLM-L6-v2) | `crates/awakened-memory/src/embeddings/model.rs` | 5.2.1 | Model downloaded on first use or bundled in binary |
| 5.2.3 | Implement embedding generation | `crates/awakened-memory/src/embeddings/engine.rs` | 5.2.2 | `embed(text) -> Vec<f32>` using ONNX model |
| 5.2.4 | Implement vector storage in SQLite | `crates/awakened-memory/src/store.rs` | 5.2.3 | embeddings table with BLOB column for vectors |
| 5.2.5 | Implement cosine similarity search | `crates/awakened-memory/src/search.rs` | 5.2.4 | `cosine_similarity(a, b)`; returns top-K results |
| 5.2.6 | Implement chunking for long texts | `crates/awakened-memory/src/embeddings/chunk.rs` | 5.2.3 | Splits text into 512-token chunks with overlap |
| 5.2.7 | Add embedding cache | `crates/awakened-memory/src/embeddings/cache.rs` | 5.2.3 | Caches embeddings by text hash; avoids re-computation |

**Acceptance Criteria (Phase 5.2):**
- Embedding generation: < 100ms per text (CPU)
- Cosine similarity search over 10K vectors: < 50ms
- Model auto-downloads on first use (~80MB)
- Embedding cache hit rate > 50% in normal use

### 5.3 Memory Side-Agent

**Effort:** 2 days | **Risk:** Low

| # | Task | File | Depends | Acceptance Criteria |
|---|------|------|---------|---------------------|
| 5.3.1 | Implement background extraction task | `crates/awakened-memory/src/side_agent.rs` | 5.1.2 | Runs after each turn; extracts key facts from conversation |
| 5.3.2 | Implement memory consolidation task | `crates/awakened-memory/src/side_agent.rs` | 5.1.4 | Runs periodically (every 10 turns); consolidates short-term → long-term |
| 5.3.3 | Implement embedding indexing task | `crates/awakened-memory/src/side_agent.rs` | 5.2.3 | Runs in background; embeds new memories as they're created |
| 5.3.4 | Add side-agent health monitoring | `crates/awakened-memory/src/side_agent.rs` | — | Reports queue depth, processing rate, errors |

**Acceptance Criteria (Phase 5.3):**
- Memory extraction doesn't block turn execution
- Consolidation runs without user-visible latency
- Embedding index stays within 1 turn of current state
- Side-agent errors logged, don't crash runtime

### 5.4 Session Search (RAG)

**Effort:** 3 days | **Risk:** Medium

| # | Task | File | Depends | Acceptance Criteria |
|---|------|------|---------|---------------------|
| 5.4.1 | Implement RAG context builder | `crates/awakened-memory/src/rag.rs` | 5.2.5 | Retrieves top-K relevant memories for current prompt |
| 5.4.2 | Wire RAG into turn loop | `crates/awakened-core/src/runtime.rs` | 5.4.1 | Before each turn, fetches relevant context; injects into prompt |
| 5.4.3 | Implement session search command | `crates/awakened-tui/src/commands.rs` | 5.2.5 | `/search <query>` shows relevant past conversations |
| 5.4.4 | Implement session resume | `crates/awakened-tui/src/commands.rs` | 5.1.3 | `/resume <session>` loads previous conversation context |
| 5.4.5 | Add RAG context indicator to TUI | `crates/awakened-tui/src/widgets/context_bar.rs` | 5.4.1 | Shows "Using 3 memories from 2 sessions" |

**Acceptance Criteria (Phase 5.4):**
- RAG retrieves relevant memories for each turn
- `/search` returns semantically relevant results (not just keyword match)
- Session resume loads full conversation context
- RAG adds < 100ms to turn latency

**Phase 5 Dependencies Graph:**
```
5.1.1 ──→ 5.1.2 ──→ 5.3.1
  │         │
  ├──→ 5.1.3 ──→ 5.4.4
  │         │
  ├──→ 5.1.4 ──→ 5.3.2
  │         │
  ├──→ 5.1.5
  │
  └──→ 5.1.6

5.2.1 ──→ 5.2.2 ──→ 5.2.3 ──→ 5.2.4 ──→ 5.2.5 ──→ 5.4.1 ──→ 5.4.2
                    │         │         │                   │
                    ├──→ 5.2.6  │         └──→ 5.4.3        └──→ 5.4.5
                    │           │
                    └──→ 5.2.7  │
                                │
  5.2.3 ───────────────────────→ 5.3.3

5.1.1 ─────────────────────────→ 5.2.4  (embeddings stored in same DB)
```

**Phase 5 Performance Targets:**
- SQLite query (session list): < 50ms
- Embedding generation: < 100ms per text
- Vector search (10K vectors): < 50ms
- RAG retrieval: < 100ms total
- Side-agent memory: < 20MB additional RSS

---

## Phase 6: Polish & Performance (Weeks 11-12)

**Goal:** Production-ready release with optimized binary, cross-platform support, and documentation.

### 6.1 Performance Profiling

**Effort:** 2 days | **Risk:** Low

| # | Task | File | Depends | Acceptance Criteria |
|---|------|------|---------|---------------------|
| 6.1.1 | Add `tracing` spans to all critical paths | All crates | — | Spans: `config.load`, `turn.execute`, `tool.run`, `tui.render`, `embed.generate` |
| 6.1.2 | Add startup time benchmark | `crates/awakened/src/main.rs` | — | Prints startup breakdown: config load, skill scan, plugin load, TUI init |
| 6.1.3 | Add memory usage tracking | `crates/awakened-core/src/runtime.rs` | — | Reports RSS at startup, after 10 turns, after 100 turns |
| 6.1.4 | Profile TUI frame render time | `crates/awakened-tui/src/tui.rs` | — | Logs frame render duration; warns if > 16ms |
| 6.1.5 | Optimize hot paths (identified by profiling) | All crates | 6.1.1-6.1.4 | Meets all performance targets (see below) |

**Acceptance Criteria (Phase 6.1):**
- Startup: < 100ms cold, < 50ms warm
- Turn overhead (no LLM): < 5ms
- TUI frame: < 16ms (60fps)
- Memory: < 100MB RSS after 100 turns
- All critical paths have tracing spans

### 6.2 Binary Optimization

**Effort:** 2 days | **Risk:** Low

| # | Task | File | Depends | Acceptance Criteria |
|---|------|------|---------|---------------------|
| 6.2.1 | Verify LTO + strip + panic=abort profile | `Cargo.toml` (workspace) | — | `cargo build --release` produces optimized binary |
| 6.2.2 | Add `mimalloc` allocator for performance | `crates/awakened/Cargo.toml` | — | Replaces system allocator; measurable improvement on Linux |
| 6.2.3 | Optimize dependency features (remove unused) | All `Cargo.toml` | — | `cargo tree --duplicates` shows no dupes; minimal feature set |
| 6.2.4 | Add binary size check to CI | `.github/workflows/ci.yml` | 6.2.1 | Fails if binary > 20MB (release, stripped) |
| 6.2.5 | Create `release-fast` profile for dev testing | `Cargo.toml` (workspace) | — | Thin LTO, opt-level 3, no strip; faster build than full release |

**Acceptance Criteria (Phase 6.2):**
- Release binary < 15MB (Linux), < 18MB (macOS), < 20MB (Windows)
- `mimalloc` reduces allocation latency by > 10%
- No duplicate dependencies in release build
- CI enforces binary size limit

### 6.3 Cross-Platform Testing

**Effort:** 3 days | **Risk:** Medium (platform-specific bugs)

| # | Task | File | Depends | Acceptance Criteria |
|---|------|------|---------|---------------------|
| 6.3.1 | Test on Linux (Ubuntu 22.04+) | CI / manual | — | All features work; TUI renders correctly |
| 6.3.2 | Test on macOS (13+) | CI / manual | — | All features work; Unix socket works; file permissions correct |
| 6.3.3 | Test on Windows (11 + WSL2) | CI / manual | — | All features work; Unix socket fallback to named pipe; path handling |
| 6.3.4 | Fix platform-specific path handling | `crates/awakened-config/src/loader.rs` | — | Uses `std::path::PathBuf`; no hardcoded `/` or `\` |
| 6.3.5 | Fix Windows terminal compatibility | `crates/awakened-tui/src/tui.rs` | — | Enables VT100 processing; handles Windows console API |
| 6.3.6 | Add CI matrix for all platforms | `.github/workflows/ci.yml` | — | Runs `cargo test --workspace` on ubuntu, macos, windows |

**Acceptance Criteria (Phase 6.3):**
- `cargo test --workspace` passes on Linux, macOS, Windows
- TUI renders correctly on all platforms
- File paths work correctly (no hardcoded separators)
- Unix socket works on Unix; named pipe fallback on Windows

### 6.4 Terminal Capability Detection

**Effort:** 1 day | **Risk:** Low

| # | Task | File | Depends | Acceptance Criteria |
|---|------|------|---------|---------------------|
| 6.4.1 | Implement true-color detection | `crates/awakened-tui/src/theme/detect.rs` | — | Checks `COLORTERM=truecolor`, `TERM` capabilities |
| 6.4.2 | Implement Unicode support detection | `crates/awakened-tui/src/symbols.rs` | — | Checks locale, font; falls back to ASCII |
| 6.4.3 | Implement mouse support detection | `crates/awakened-tui/src/tui.rs` | — | Enables mouse only if terminal supports it |
| 6.4.4 | Add terminal info to `doctor` command | `crates/awakened/src/main.rs` | 6.4.1-6.4.3 | Reports: colors, unicode, mouse, terminal emulator |

**Acceptance Criteria (Phase 6.4):**
- Correct color mode detected on all tested terminals
- Unicode symbols fall back to ASCII on unsupported terminals
- Mouse support enabled/disabled based on capability
- `awakened doctor` reports full terminal capability matrix

### 6.5 Documentation

**Effort:** 3 days | **Risk:** Low

| # | Task | File | Depends | Acceptance Criteria |
|---|------|------|---------|---------------------|
| 6.5.1 | Write comprehensive README | `README.md` | — | Features, quick start, architecture diagram, development guide |
| 6.5.2 | Write contributing guide | `CONTRIBUTING.md` | — | How to add skills, plugins, tools; code style; PR process |
| 6.5.3 | Write skill authoring guide | `docs/skills.md` | 3.1.1 | SKILL.md format, triggers, workflows, examples |
| 6.5.4 | Write plugin development guide | `docs/plugins.md` | 3.2.1 | Plugin manifest, capabilities, dynamic loading, examples |
| 6.5.5 | Write tool development guide | `docs/tools.md` | 4.3.1 | Tool trait, permissions, built-in tools, examples |
| 6.5.6 | Add rustdoc to all public APIs | All crates | — | `cargo doc --no-deps` produces complete documentation |
| 6.5.7 | Add architecture decision records | `docs/adr/` | — | ADR-001: SQLite over JSON, ADR-002: ONNX embeddings, etc. |

**Acceptance Criteria (Phase 6.5):**
- README covers all user-facing features with examples
- Contributing guide enables new contributors to start immediately
- Skill/plugin/tool guides have working examples
- `cargo doc --no-deps` has zero warnings
- All public types and functions have doc comments

### 6.6 Release Preparation

**Effort:** 2 days | **Risk:** Low

| # | Task | File | Depends | Acceptance Criteria |
|---|------|------|---------|---------------------|
| 6.6.1 | Set version to 1.0.0 | `Cargo.toml` (workspace) | — | All crates bumped to 1.0.0 |
| 6.6.2 | Generate changelog | `CHANGELOG.md` | — | All features, breaking changes, migration guide |
| 6.6.3 | Create release builds | CI workflow | 6.2.1 | Linux (x86_64, aarch64), macOS (universal), Windows (x86_64) |
| 6.6.4 | Add installation instructions | `README.md` | 6.6.3 | cargo install, homebrew, scoop, direct download |
| 6.6.5 | Run final test suite | CI workflow | 6.3.6 | All tests pass, clippy clean, fmt clean |
| 6.6.6 | Tag release on GitHub | Git | 6.6.1-6.6.5 | `v1.0.0` tag with release notes and binaries |

**Acceptance Criteria (Phase 6.6):**
- `cargo install awakened` works
- Pre-built binaries available for all platforms
- CHANGELOG.md documents all changes
- GitHub release with binaries and notes
- All CI checks green

**Phase 6 Dependencies Graph:**
```
6.1.1 ──→ 6.1.2
  │         │
  ├──→ 6.1.3
  │         │
  ├──→ 6.1.4
  │
  └──→ 6.1.5

6.2.1 ──→ 6.2.2
  │         │
  ├──→ 6.2.3
  │         │
  └──→ 6.2.4
  │
  └──→ 6.2.5

6.3.1 ──→ 6.3.6
6.3.2 ──→ 6.3.6
6.3.3 ──→ 6.3.6
6.3.4 ──→ 6.3.3
6.3.5 ──→ 6.3.3

6.4.1 ──→ 6.4.4
6.4.2 ──→ 6.4.4
6.4.3 ──→ 6.4.4

6.5.1 ──→ 6.6.4
6.5.2
6.5.3
6.5.4
6.5.5
6.5.6
6.5.7

6.6.1 ──→ 6.6.2 ──→ 6.6.6
  │         │
  └──→ 6.6.3 ──→ 6.6.6
  │
  └──→ 6.6.5 ──→ 6.6.6
```

**Phase 6 Performance Targets:**
- Startup: < 100ms cold
- Binary size: < 15MB (Linux), < 18MB (macOS), < 20MB (Windows)
- Memory: < 100MB RSS (100 turns)
- TUI: 60fps sustained
- All CI checks pass in < 10 minutes

---

## Project Timeline (Gantt)

```
Week:    1    2    3    4    5    6    7    8    9   10   11   12
        ════ ════ ════ ════ ════ ════ ════ ════ ════ ════ ════ ════
Phase 1 ████████████
  1.1   ████████
  1.2        ██████
  1.3            ████
  1.4        ████████
Phase 2              ████████████
  2.1   ████████
  2.2        ████
  2.3        ██
  2.4            ████
  2.5                ██████
  2.6                     ████
Phase 3                          ████████████
  3.1   ████████
  3.2        ██████
  3.3            ████
  3.4                ████
Phase 4                                   ████████████
  4.1   ████████
  4.2        ████
  4.3            ████████
  4.4                    ████
Phase 5                                            ████████████
  5.1   ██████
  5.2        ████████
  5.3            ████
  5.4                ██████
Phase 6                                                     ████████████
  6.1   ████
  6.2        ████
  6.3            ██████
  6.4                ██
  6.5                    ██████
  6.6                         ████
```

> Note: The Gantt above shows logical dependencies, not strict sequential ordering.
> Many tasks within a phase can run in parallel. Critical path runs top-to-bottom.

---

## Key Milestones

| Milestone | Week | Deliverable | Success Metric |
|-----------|------|-------------|----------------|
| **M1: Hello Turn** | 2 | `awakened run "hello"` returns LLM response | Response in < 3s, typed errors |
| **M2: Config Hot-Reload** | 2 | Config changes apply without restart | < 1s propagation |
| **M3: TUI v1** | 4 | Two-column TUI with input, history, streaming | 60fps, no flicker |
| **M4: Theming** | 4 | 5 themes, true-color, responsive layouts | Works at all 4 breakpoints |
| **M5: Skills Live** | 6 | SKILL.md parsed, auto-activated, hot-reloaded | 10 skills load in < 200ms |
| **M6: Plugins Live** | 6 | Dynamic plugin loading, marketplace install | Plugin doesn't crash runtime |
| **M7: Sub-Agents** | 8 | Spawn, chain, parallel sub-agents | 3 agents run concurrently |
| **M8: Tool Suite** | 8 | 8 built-in tools with permissions | All tools pass sandbox checks |
| **M9: Memory** | 10 | SQLite persistence, embeddings, RAG | Search returns relevant results |
| **M10: v1.0 Release** | 12 | Production binary, docs, CI | All checks green, binaries published |

---

## Testing Strategy

### Unit Tests (All Phases)
- **Coverage target:** 80% line coverage per crate
- **Location:** `#[cfg(test)]` modules in each source file
- **Framework:** Standard `#[test]` with `tokio::test` for async
- **Run:** `cargo test --workspace`

### Integration Tests
- **Location:** `crates/*/tests/` directory per crate
- **Scope:** Multi-component interactions (runtime + tools, TUI + runtime)
- **Run:** `cargo test --workspace --test '*'`

### End-to-End Tests
- **Location:** `tests/e2e/`
- **Scenarios:**
  - `e2e_basic_turn`: `awakened run "hello"` → response
  - `e2e_tool_call`: Turn triggers read/write tool
  - `e2e_sub_agent`: Turn spawns sub-agent
  - `e2e_skill_activation`: Input triggers skill auto-activation
  - `e2e_session_persistence`: Session survives restart
  - `e2e_config_reload`: Config change propagates
  - `e2e_server_ws`: WebSocket client connects and streams

### Performance Tests
- **Location:** `crates/*/benches/`
- **Framework:** `criterion`
- **Benchmarks:**
  - Config load time
  - SKILL.md parse time
  - Turn loop overhead (no LLM)
  - TUI frame render time
  - Embedding generation time
  - Vector search time
- **Run:** `cargo bench --workspace`

### Platform Tests
- **CI Matrix:** Ubuntu 22.04, macOS 13, Windows 11
- **Checks:** Build, test, clippy, fmt, binary size
- **Manual:** TUI rendering on each platform's default terminal

### Test Execution Order
```
1. cargo fmt --all -- --check
2. cargo clippy --workspace -- -D warnings
3. cargo test --workspace           # unit + integration
4. cargo test --workspace --test '*'  # integration only
5. cargo bench --workspace           # performance (optional in CI)
6. tests/e2e/run.sh                  # end-to-end
```

---

## Risk Register

| Risk | Phase | Impact | Probability | Mitigation |
|------|-------|--------|-------------|------------|
| LLM API changes break provider abstraction | 1 | High | Medium | Abstract provider trait; test against mock |
| ratatui performance issues on large buffers | 2 | Medium | Low | Benchmark early; use virtual scrolling |
| ONNX Runtime compilation fails on platform | 5 | High | Medium | Pre-build binaries; fallback to API embeddings |
| Dynamic plugin loading unstable on Windows | 3 | High | Medium | Gate behind `dynamic` feature; test early |
| SQLite concurrent access issues | 5 | Medium | Low | Use WAL mode; connection pooling |
| Binary size exceeds target | 6 | Low | Medium | Feature flags; tree-shake dependencies |
| Scope creep from feature requests | All | High | High | Strict milestone gates; defer to v1.1 |

---

## Dependency Summary

### External Crates to Add

| Crate | Phase | Purpose |
|-------|-------|---------|
| `reqwest` | 1.1 | HTTP client for LLM providers |
| `notify` | 1.2, 3.3 | File system watcher for hot-reload |
| `axum-extra` | 1.4 | Additional axum extractors |
| `tokio-tungstenite` | 1.4 | WebSocket support |
| `spinners` or custom | 2.1 | Loading spinner animation |
| `unicode-width` | 2.5 | Accurate text width calculation |
| `syntect` | 2.5 | Syntax highlighting for code blocks |
| `rusqlite` or `sqlx` | 5.1 | SQLite storage backend |
| `ort` | 5.2 | ONNX Runtime for embeddings |
| `ndarray` | 5.2 | Vector math for cosine similarity |
| `mimalloc` | 6.2 | Fast allocator |
| `criterion` | 6.1 | Benchmarking framework |
| `tempfile` | tests | Temporary directories for tests |
| `assert_cmd` | tests | CLI integration testing |

### Crate Dependency Graph (Final)

```
awakened (binary)
├── awakened-core
│   ├── awakened-config
│   ├── awakened-memory
│   ├── awakened-tools
│   ├── awakened-skills
│   └── awakened-agents
├── awakened-server
│   ├── awakened-core
│   ├── awakened-config
│   └── awakened-memory
├── awakened-tui
│   ├── awakened-core
│   ├── awakened-config
│   ├── awakened-skills
│   └── awakened-tools
├── awakened-config
└── awakened-memory

awakened-skills
├── awakened-core
└── awakened-tools

awakened-agents
├── awakened-core
├── awakened-tools
└── awakened-skills

awakened-tools
(no internal deps)

awakened-plugins
└── awakened-core

awakened-memory
(no internal deps)
```

---

## File Creation Checklist

### Phase 1 New Files
- `crates/awakened-core/src/provider.rs`
- `crates/awakened-core/src/config.rs`
- `crates/awakened-config/src/watcher.rs`
- `crates/awakened-config/src/validate.rs`
- `crates/awakened-server/src/protocol.rs`
- `crates/awakened-server/src/auth.rs`

### Phase 2 New Files
- `crates/awakened-tui/src/layout.rs`
- `crates/awakened-tui/src/input.rs`
- `crates/awakened-tui/src/keymap.rs`
- `crates/awakened-tui/src/symbols.rs`
- `crates/awakened-tui/src/theme/mod.rs`
- `crates/awakened-tui/src/theme/colors.rs`
- `crates/awakened-tui/src/theme/detect.rs`
- `crates/awakened-tui/src/widgets/prompt.rs`
- `crates/awakened-tui/src/widgets/context_bar.rs`
- `crates/awakened-tui/src/widgets/badge.rs`
- `crates/awakened-tui/src/widgets/status_bar.rs`
- `crates/awakened-tui/src/widgets/message.rs`
- `crates/awakened-tui/src/widgets/tool_result.rs`
- `crates/awakened-tui/src/widgets/streaming.rs`
- `crates/awakened-tui/src/widgets/error.rs`
- `crates/awakened-tui/src/widgets/code.rs`
- `crates/awakened-tui/src/widgets/history.rs`
- `crates/awakened-tui/src/widgets/spinner.rs`

### Phase 3 New Files
- `crates/awakened-skills/src/parser.rs`
- `crates/awakened-skills/src/scanner.rs`
- `crates/awakened-skills/src/trigger.rs`
- `crates/awakened-skills/src/workflow.rs`
- `crates/awakened-skills/src/context.rs`
- `crates/awakened-skills/src/watcher.rs`
- `crates/awakened-plugins/src/manifest.rs`
- `crates/awakened-plugins/src/discovery.rs`
- `crates/awakened-plugins/src/loader.rs`
- `crates/awakened-plugins/src/sandbox.rs`
- `crates/awakened-plugins/src/marketplace.rs`
- `crates/awakened-plugins/src/watcher.rs`

### Phase 4 New Files
- `crates/awakened-agents/src/sub_agent.rs`
- `crates/awakened-agents/src/orchestrator.rs`
- `crates/awakened-tools/src/bus.rs`
- `crates/awakened-tools/src/cache.rs`
- `crates/awakened-tools/src/permissions.rs`
- `crates/awakened-tools/src/sandbox.rs`
- `crates/awakened-tools/src/tools/read.rs`
- `crates/awakened-tools/src/tools/write.rs`
- `crates/awakened-tools/src/tools/edit.rs`
- `crates/awakened-tools/src/tools/shell.rs`
- `crates/awakened-tools/src/tools/grep.rs`
- `crates/awakened-tools/src/tools/glob.rs`
- `crates/awakened-tools/src/tools/web_fetch.rs`
- `crates/awakened-tools/src/tools/todo.rs`

### Phase 5 New Files
- `crates/awakened-memory/src/consolidate.rs`
- `crates/awakened-memory/src/decay.rs`
- `crates/awakened-memory/src/search.rs`
- `crates/awakened-memory/src/side_agent.rs`
- `crates/awakened-memory/src/rag.rs`
- `crates/awakened-memory/src/embeddings/mod.rs`
- `crates/awakened-memory/src/embeddings/model.rs`
- `crates/awakened-memory/src/embeddings/engine.rs`
- `crates/awakened-memory/src/embeddings/chunk.rs`
- `crates/awakened-memory/src/embeddings/cache.rs`

### Phase 6 New Files
- `CONTRIBUTING.md`
- `docs/skills.md`
- `docs/plugins.md`
- `docs/tools.md`
- `docs/adr/001-sqlite-storage.md`
- `docs/adr/002-onnx-embeddings.md`
- `docs/adr/003-ndjson-protocol.md`
- `CHANGELOG.md`
- `.github/workflows/ci.yml`
- `.github/workflows/release.yml`

---

## Definition of Done (Per Phase)

A phase is **done** when:
1. All tasks marked complete
2. `cargo test --workspace` passes (80%+ coverage)
3. `cargo clippy --workspace -- -D warnings` passes
4. `cargo fmt --all -- --check` passes
5. Milestone acceptance criteria met
6. No `unwrap()`, `todo!()`, or `unimplemented!()` in production code
7. All public APIs have doc comments
8. Performance targets met (measured, not estimated)
