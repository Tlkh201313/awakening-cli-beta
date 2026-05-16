# RESEARCH_SOURCE — awakened-cli

> Curated references for building a Rust-based AI agent CLI. Each entry maps to a specific crate, feature, or architectural decision in this project.
> Generated: 2026-05-15

## 1. CORE RUST CRATES

### tokio — Async Runtime
**Purpose:** Event loop, async I/O, task spawning
**Why:** Industry standard. Used by all major Rust agent frameworks.
**Docs:** https://docs.rs/tokio
**Key Features:**
- `#[tokio::main]` — async entry point
- `tokio::spawn` — concurrent task execution
- `tokio::time::timeout` — operation timeouts
- `tokio::sync::mpsc` — async channels for agent loops
- `tokio::sync::Mutex` — async-safe state sharing
**Used in:** `awakened-core` (agent loop), `awakened-server` (HTTP), `awakened-tools` (concurrent tool execution)

### serde / serde_json — Serialization
**Purpose:** JSON parsing for LLM API requests/responses, config files, tool schemas
**Why:** De facto standard. Derive macros reduce boilerplate.
**Docs:** https://serde.rs/
**Key Features:**
- `#[derive(Serialize, Deserialize)]` — auto serialization
- `serde_json::Value` — dynamic JSON for arbitrary LLM responses
- `#[serde(rename_all = "snake_case")]` — API field naming
**Used in:** All crates — LLM messages, tool schemas, config, memory

### reqwest — HTTP Client
**Purpose:** LLM API calls (OpenAI, Anthropic, Ollama, etc.)
**Why:** Built on tokio, supports streaming, multipart, compression
**Docs:** https://docs.rs/reqwest
**Key Features:**
- `reqwest::Client` — connection pooling
- `.stream()` — SSE streaming for token-by-token responses
- `.timeout()` — request timeouts
- `.json()` — automatic JSON serialization
**Used in:** `awakened-llm` (provider implementations)

### clap — CLI Argument Parsing
**Purpose:** Command-line interface definition
**Why:** Declarative, supports subcommands, completions, man pages
**Docs:** https://docs.rs/clap
**Key Features:**
- `#[derive(Parser)]` — declarative CLI from structs
- `#[command(subcommand)]` — nested subcommands
- `clap_complete` — shell completion generation
**Used in:** `awakened-core` (main CLI definition)

### ratatui — Terminal UI Framework
**Purpose:** Rich terminal interface (TUI)
**Why:** Modern fork of tui-rs. Active development. Widget system.
**Docs:** https://ratatui.rs/
**Key Features:**
- `Terminal` — rendering abstraction
- `Frame` — per-frame rendering
- `Layout`, `Block`, `Paragraph`, `List` — core widgets
- `Crossterm` backend — cross-platform terminal control
**Used in:** `awakened-tui` (interactive mode)

### crossterm — Terminal Control
**Purpose:** Raw terminal mode, cursor control, event reading
**Why:** Cross-platform (Windows, macOS, Linux). Used by ratatui.
**Docs:** https://docs.rs/crossterm
**Key Features:**
- `terminal::enable_raw_mode()` — raw input
- `event::read()` — keyboard/mouse events
- `cursor`, `style`, `execute!` — terminal manipulation
**Used in:** `awakened-tui` (backend for ratatui)

### tracing — Structured Logging
**Purpose:** Debug logging, performance tracing, error context
**Why:** Async-aware. Replaces log crate. Integrates with observability.
**Docs:** https://docs.rs/tracing
**Key Features:**
- `#[instrument]` — auto trace spans on functions
- `tracing::info!`, `error!`, `debug!` — structured log macros
- `tracing-subscriber` — fmt, json, env-filter
**Used in:** All crates — debugging agent loops, tool execution, API calls

### thiserror — Error Types
**Purpose:** Derive `std::error::Error` for custom error enums
**Why:** Zero-cost, no runtime overhead, clean error chains
**Docs:** https://docs.rs/thiserror
**Key Features:**
- `#[derive(thiserror::Error)]` — auto Error impl
- `#[error("message")]` — Display impl
- `#[from]` — auto From conversion
**Used in:** All crates — error type definitions

### anyhow — Error Handling
**Purpose:** Convenient error handling in application code
**Why:** `?` operator works everywhere. Good for main() and handlers.
**Docs:** https://docs.rs/anyhow
**Key Features:**
- `anyhow::Result<T>` — alias for `Result<T, anyhow::Error>`
- `.context("message")` — add context to errors
- `.wrap_err("message")` — chain error context
**Used in:** `awakened-core` (main entry), `awakened-server` (handlers)

---

## 2. LLM PROVIDER CRATES

### async-openai — OpenAI API Client
**Purpose:** OpenAI API (Chat, Embeddings, Images, Assistants)
**Why:** Official-feeling async client. Covers all OpenAI endpoints.
**Docs:** https://docs.rs/async-openai
**GitHub:** https://github.com/64bit/async-openai
**Key Features:**
- `Client::new()` — configured with API key
- `chat().create()` — chat completions
- `chat().create_stream()` — streaming responses
- Supports: GPT-4, GPT-4o, o1, o3, DALL-E, Whisper
**Used in:** `awakened-llm` (OpenAI provider)

### async-openai (Anthropic) — Anthropic API Client
**Purpose:** Claude API (Messages, Streaming, Tool Use)
**Why:** Claude is the top model for code agents. Native tool use support.
**Docs:** https://docs.rs/async-openai (supports Anthropic via base_url override)
**Alternative:** `anthropic` crate — https://docs.rs/anthropic
**Key Features:**
- Claude 3.5 Sonnet — best for code generation
- Claude 3.5 Haiku — fast, cheap for simple tasks
- Native tool use — structured function calling
- Extended thinking — reasoning before response
**Used in:** `awakened-llm` (Anthropic provider)

### ollama-rs — Ollama API Client
**Purpose:** Local model inference via Ollama
**Why:** Privacy-first, offline-capable, free. Supports 500+ models.
**Docs:** https://docs.rs/ollama-rs
**GitHub:** https://github.com/pepperoni21/ollama-rs
**Key Features:**
- `Ollama::new()` — connect to local Ollama server
- `generate_chat()` — chat completions
- Streaming support
- Model management (pull, list, delete)
**Used in:** `awakened-llm` (Ollama provider)

### tokenizers — Hugging Face Tokenizer
**Purpose:** Token counting, text encoding
**Why:** Accurate token counts for context window management
**Docs:** https://docs.rs/tokenizers
**GitHub:** https://github.com/huggingface/tokenizers
**Key Features:**
- Supports: BPE, WordPiece, Unigram, ByteLevel
- `encode()` — text to tokens
- `get_vocab_size()` — vocabulary info
**Used in:** `awakened-llm` (token counting for context limits)

---

## 3. TOOL EXECUTION CRATES

### duct — Process Execution
**Purpose:** Run shell commands safely with pipelines
**Why:** Better than std::process::Command. Handles pipes, redirects, timeouts.
**Docs:** https://docs.rs/duct
**GitHub:** https://github.com/oconnor663/duct.rs
**Key Features:**
- `cmd("bash", ["-c", "..."])` — run command
- `.read()` — capture stdout
- `.run()` — wait for completion
- `.timeout()` — execution timeout
- Pipe chaining: `cmd("ls").pipe(cmd("grep", ["foo"]))`
**Used in:** `awakened-tools` (BashExecTool)

### sysinfo — System Information
**Purpose:** Process management, system metrics
**Why:** Kill processes, monitor CPU/memory, list running processes
**Docs:** https://docs.rs/sysinfo
**GitHub:** https://github.com/GuillaumeGomez/sysinfo
**Key Features:**
- `System::new()` — system snapshot
- `Process::kill()` — terminate process
- `Process::cpu_usage()` — monitor resource usage
- `Networks`, `Disks`, `Components` — hardware info
**Used in:** `awakened-tools` (process management, resource limits)

### tempfile — Temporary Files
**Purpose:** Create temp files/directories safely
**Why:** Atomic writes, auto-cleanup, race-condition free
**Docs:** https://docs.rs/tempfile
**GitHub:** https://github.com/Stebalien/tempfile
**Key Features:**
- `NamedTempFile` — named temp file with path
- `tempdir()` — temporary directory
- `persist()` — keep file after scope ends
**Used in:** `awakened-tools` (file operations), `awakened-memory` (atomic writes)

### notify — File System Watching
**Purpose:** Watch files/directories for changes
**Why:** Hot-reload config, detect external file edits
**Docs:** https://docs.rs/notify
**GitHub:** https://github.com/notify-rs/notify
**Key Features:**
- `recommended_watcher()` — platform-optimized watcher
- `watch(path, RecursiveMode)` — watch files/dirs
- Events: Create, Modify, Remove, Rename
**Used in:** `awakened-config` (config hot-reload)

---

## 4. DATA & STORAGE CRATES

### sqlx — Async SQL Database
**Purpose:** SQLite/PostgreSQL database access
**Why:** Compile-time query checking. Async. Connection pooling.
**Docs:** https://docs.rs/sqlx
**GitHub:** https://github.com/launchbadge/sqlx
**Key Features:**
- `sqlx::SqlitePool` — connection pool
- `query!()` — compile-time verified queries
- `migrate!()` — automatic migrations
- WAL mode support for concurrent reads
**Used in:** `awakened-memory` (conversation storage, session persistence)

### serde_yaml — YAML Configuration
**Purpose:** Parse YAML config files
**Why:** Human-readable config. Standard for agent CLIs.
**Docs:** https://docs.rs/serde_yaml
**Key Features:**
- `serde_yaml::from_str()` — parse YAML string
- `serde_yaml::to_string()` — serialize to YAML
- Integrates with serde derive macros
**Used in:** `awakened-config` (awakened.yaml)

### directories — Platform Paths
**Purpose:** Find standard config/data/cache directories
**Why:** Cross-platform. Follows OS conventions.
**Docs:** https://docs.rs/directories
**GitHub:** https://github.com/dirs-dev/directories-rs
**Key Features:**
- `ProjectDirs::from()` — platform-specific paths
- `config_dir()` — ~/.config/awakened (Linux), ~/Library/... (macOS)
- `data_dir()` — ~/.local/share/awakened
**Used in:** `awakened-config` (config file paths)

### uuid — Unique Identifiers
**Purpose:** Generate UUIDs for sessions, conversations, tool calls
**Why:** Standard format. v4 for random, v7 for time-ordered.
**Docs:** https://docs.rs/uuid
**Key Features:**
- `Uuid::new_v4()` — random UUID
- `Uuid::now_v7()` — time-ordered UUID (better for sorting)
- `Uuid::parse_str()` — parse from string
**Used in:** `awakened-memory` (session IDs), `awakened-core` (turn IDs)

### chrono — Date/Time
**Purpose:** Timestamps, duration calculations, formatting
**Why:** Comprehensive date/time library. Timezone support.
**Docs:** https://docs.rs/chrono
**Key Features:**
- `Utc::now()` — current UTC time
- `DateTime` — timezone-aware timestamps
- `Duration` — time arithmetic
**Used in:** `awakened-memory` (message timestamps), `awakened-core` (timing)

---

## 5. MCP (MODEL CONTEXT PROTOCOL) CRATES

### rmcp — Rust MCP SDK
**Purpose:** Build MCP clients and servers in Rust
**Why:** Official-feeling Rust SDK for MCP protocol
**Docs:** https://docs.rs/rmcp
**GitHub:** https://github.com/4t145/rmcp
**Key Features:**
- MCP client — discover and call MCP servers
- MCP server — expose tools to agents
- JSON-RPC transport (stdio, SSE)
- Tool schema generation from Rust types
**Used in:** `awakened-tools` (MCP server/client integration)

### schemars — JSON Schema Generation
**Purpose:** Generate JSON Schema from Rust types
**Why:** MCP requires tool schemas in JSON Schema format
**Docs:** https://docs.rs/schemars
**GitHub:** https://github.com/GREsau/schemars
**Key Features:**
- `#[derive(JsonSchema)]` — auto schema generation
- `schema_for!(Type)` — generate schema at runtime
- Supports: enums, generics, optionals, nested types
**Used in:** `awakened-tools` (tool schema generation for MCP)

---

## 6. AI AGENT FRAMEWORKS (Rust)

### LangChain Rust
**Purpose:** Full agent framework (chains, agents, tools, memory)
**Why:** Most complete Rust agent framework. Port of Python LangChain.
**Docs:** https://docs.rs/langchain-rust
**GitHub:** https://github.com/Abraxas-365/langchain-rust
**Key Features:**
- `LLMChain` — prompt + LLM chain
- `Agent` — ReAct agent with tools
- `Tool` trait — custom tool implementation
- `ConversationBufferMemory` — chat history
- OpenAI, Anthropic, Ollama providers
**Used in:** Reference for `awakened-core` agent loop design

### Rig
**Purpose:** Lightweight Rust AI framework by 15cm
**Why:** Clean API. Good for building custom agent patterns.
**Docs:** https://docs.rs/rig-core
**GitHub:** https://github.com/0xPlaygrounds/rig
**Key Features:**
- `Client` — unified LLM client
- `completion()` — chat completions
- `embed()` — embeddings
- Tool calling support
**Used in:** Reference for provider abstraction

### Cognifold
**Purpose:** Agent framework with workspace management
**Why:** Workspace-centric design. Good for project-based agents.
**Docs:** https://docs.rs/cognifold
**GitHub:** https://github.com/cogent-app/cognifold
**Key Features:**
- Workspace management
- Agent orchestration
- Tool integration
**Used in:** Reference for workspace/project handling

### ADK-Rust
**Purpose:** Google ADK (Agent Development Kit) port to Rust
**Why:** Google's agent framework patterns. Enterprise-grade.
**GitHub:** https://github.com/zavora-ai/adk-rust
**Key Features:**
- Agent lifecycle management
- Tool orchestration
- Multi-agent coordination
**Used in:** Reference for enterprise agent patterns

---

## 7. TUI / TERMINAL UI CRATES

### ratatui — Terminal UI (see #1)
**Additional Resources:**
- **Ratatui Book:** https://ratatui.rs/book/
- **Examples:** https://github.com/ratatui/ratatui/tree/main/examples
- **Awesome Ratatui:** https://github.com/ratatui/awesome-ratatui

### color-eyre — Error Reporting
**Purpose:** Pretty error messages with backtraces
**Why:** Essential for CLI debugging. Shows context chain.
**Docs:** https://docs.rs/color-eyre
**Key Features:**
- `color_eyre::install()` — install panic hook
- `Result<T>` — rich error type
- Automatic backtrace capture
**Used in:** `awakened-core` (error display)

### owo-colors / colored — Terminal Colors
**Purpose:** Colored terminal output
**Why:** Syntax highlighting, status indicators, diffs
**Docs:** https://docs.rs/owo-colors
**Key Features:**
- `.red()`, `.green()`, `.blue()` — color methods
- `.bold()`, `.italic()` — style methods
- Supports 256 colors and true color
**Used in:** `awakened-tui` (syntax highlighting, status colors)

### syntect — Syntax Highlighting
**Purpose:** Syntax highlighting for code in terminal
**Why:** Sublime Text engine. Supports 300+ languages.
**Docs:** https://docs.rs/syntect
**GitHub:** https://github.com/trishume/syntect
**Key Features:**
- `SyntaxSet` — language definitions
- `HighlightLines` — line-by-line highlighting
- ANSI output for terminal
**Used in:** `awakened-tui` (code display)

### indicatif — Progress Bars
**Purpose:** Progress bars and spinners
**Why:** Visual feedback for long operations
**Docs:** https://docs.rs/indicatif
**GitHub:** https://github.com/console-rs/indicatif
**Key Features:**
- `ProgressBar` — customizable progress bar
- `MultiProgress` — multiple concurrent bars
- `ProgressBar::wrap_read()` — wrap I/O with progress
**Used in:** `awakened-core` (model download, file processing)

---

## 8. ARCHITECTURAL PATTERNS FROM EXISTING AGENTS

### Agent Loop Pattern (ReAct)
**Source:** LangChain Rust, OpenAI Codex CLI, Goose
**Pattern:**
```
loop {
  1. Build prompt (system + history + tools)
  2. Call LLM
  3. Parse response (text or tool calls)
  4. If tool calls → execute tools → add results to history
  5. If final answer → return
  6. Check max iterations → break if exceeded
}
```
**Reference:** `awakened-core/src/turn.rs`

### Provider Trait Pattern
**Source:** Rig, LangChain Rust, Goose
**Pattern:**
```rust
trait Provider: Send + Sync {
    async fn chat(&self, messages: Vec<Message>) -> Result<Response>;
    async fn chat_stream(&self, messages: Vec<Message>) -> Result<Stream>;
    fn model(&self) -> &str;
}
```
**Reference:** `awakened-llm/src/provider.rs`

### Tool Trait Pattern
**Source:** LangChain Rust, MCP specification
**Pattern:**
```rust
trait Tool: Send + Sync {
    fn name(&self) -> &str;
    fn description(&self) -> &str;
    fn schema(&self) -> JsonSchema;
    async fn execute(&self, input: Value) -> Result<Value>;
}
```
**Reference:** `awakened-tools/src/registry.rs`

### Memory/Session Pattern
**Source:** Goose, OpenCode, Aider
**Pattern:**
```
Session {
  id: Uuid,
  project: PathBuf,
  messages: Vec<Message>,
  created_at: DateTime,
  updated_at: DateTime,
}
```
**Reference:** `awakened-memory/src/session.rs`

---

## 9. SECURITY & SANDBOXING

### seccompiler / landlock — Linux Sandboxing
**Purpose:** System call filtering, filesystem restrictions
**Why:** Safe tool execution on Linux
**Docs:** https://docs.rs/seccompiler
**Used in:** Future — sandboxed tool execution

### Windows Job Objects — Process Isolation
**Purpose:** Resource limits, process trees on Windows
**Why:** Native Windows sandboxing
**Docs:** https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects
**Used in:** Future — Windows tool sandbox

### sandboxfs — Sandboxed Filesystem
**Purpose:** Virtual filesystem with restricted access
**Why:** Limit file tool access to specific directories
**GitHub:** https://github.com/google/sandboxfs
**Used in:** Future — file operation sandboxing

---

## 10. TESTING CRATES

### tokio-test — Async Testing
**Purpose:** Test async code
**Why:** tokio-aware test utilities
**Docs:** https://docs.rs/tokio-test
**Used in:** All crates — async unit tests

### mockito — HTTP Mocking
**Purpose:** Mock HTTP servers for testing
**Why:** Test LLM providers without real API calls
**Docs:** https://docs.rs/mockito
**GitHub:** https://github.com/lipanski/mockito
**Used in:** `awakened-llm` (provider tests)

### assert_fs — Filesystem Testing
**Purpose:** Test file operations
**Why:** Temp directories, file assertions
**Docs:** https://docs.rs/assert_fs
**Used in:** `awakened-tools` (file tool tests)

---

## 11. EXISTING AGENT CLIs TO STUDY

### OpenCode (TypeScript) — Closest to Our Vision
**Repo:** https://github.com/opencode-ai/opencode
**Stars:** 15,000+ | **License:** MIT
**Key files to study:**
- `src/agent/` — Agent loop, tool execution
- `src/llm/` — Provider abstraction
- `src/session/` — Session management
- `src/tools/` — Tool implementations
- `src/ui/` — Terminal UI components
**Lessons:** Multi-session support, local-first, plugin system

### OpenAI Codex CLI (Rust) — Most Production-Ready
**Repo:** https://github.com/openai/codex
**Stars:** 82,900+ | **Language:** 94.9% Rust | **License:** Apache-2.0
**Key files to study:**
- `codex-rs/core/src/` — Core agent logic
- `codex-rs/core/src/sandbox.rs` — Bubblewrap sandbox
- `codex-rs/tui/src/` — Ratatui-based TUI
- `codex-rs/app-server/src/` — JSON-RPC server
**Lessons:** Production sandboxing, permission modes (read-only/auto-edit/full), streaming TUI

### Goose (Rust) — MCP-Native, Enterprise Scale
**Repo:** https://github.com/block/goose
**Stars:** 32,300+ | **Language:** 61.5% Rust | **License:** Apache-2.0
**Key files to study:**
- `crates/goose/src/` — Core agent, provider trait
- `crates/goose-mcp/` — MCP server implementations
- `crates/goose-cli/` — CLI session management
- `crates/goose-server/` — HTTP server (goosed)
**Lessons:** MCP-native architecture, session resume/fork, workspace management

### Aider (Python) — Git-Native, Most Battle-Tested
**Repo:** https://github.com/Aider-AI/aider
**Stars:** 41,200+ | **License:** Apache-2.0
**Installs:** 4.1M+ | **Tokens/week:** 15 billion
**Key files to study:**
- `aider/coders/` — Code editing patterns
- `aider/repo.py` — Repository mapping
- `aider/commands.py` — Command system
- `aider/diff_parsing.py` — Diff/patch handling
**Lessons:** Git integration, diff-based editing, repo mapping for context

### OpenHands (Python) — Enterprise Agent Platform
**Repo:** https://github.com/OpenHands/OpenHands
**Stars:** 68,500+ | **License:** MIT | **Funding:** $18.8M Series A
**Key files to study:**
- `openhands/agenthub/` — Agent implementations
- `openhands/runtime/` — Execution sandbox
- `openhands/server/` — Web server
**Lessons:** Solves 50%+ of real GitHub issues, multi-agent coordination

### Cline/Roo Code (TypeScript) — VS Code Agent
**Repo:** https://github.com/cline/cline (58,600 stars)
**Fork:** https://github.com/RooCodeInc/Roo-Code (22,500 stars)
**Key files to study:**
- `src/core/Cline.ts` — Agent core
- `src/services/` — Browser, file, command services
- `src/api/providers/` — LLM provider implementations
**Lessons:** Step-by-step approval flow, browser automation, file editing

### Other Notable Agent CLIs:
| Name | Language | Stars | Key Feature |
|------|----------|-------|-------------|
| Codexu | Rust | 8,600 | Open-source Codex variant |
| Claude Code | Go | — | Anthropic's official CLI |
| Gemini CLI | TypeScript | 30,000 | Google's agent CLI |
| Qwen Code | TypeScript | 22,000 | Alibaba's agent CLI |
| Amp | Go | 17,000 | Full-stack agent (code + browser + terminal) |
| Factory Droid | Python | 12,000 | Self-evolving agent |
| jules | Python | 12,000 | Google's cloud-based agent |
| UltraAgent | Python | 11,000 | Multi-agent framework |
| OpenClaw | TypeScript | 13,000 | 24/7 AI agent for platforms |
| Graphiti | Python | 12,000 | Knowledge graph memory |
| LangMem | Python | 11,000 | Memory optimization |
| Graphite Agent | Python | 11,000 | Business-focused agent |
| AgentRun | Python | 10,000 | Sandboxed execution |
| AutoAgent | Python | 9,000 | Fully automatic agent |
| Devopser | Go | 8,000 | DevOps-focused agent |
| AgentForge | Python | 8,000 | Low-code agent builder |
| Wai | Python | 7,000 | General-purpose agent |
| Minima | Python | 7,000 | Minimalist agent |
| LangGraph | Python | 50,000 | Agent workflow graph |
| LangMem | Python | 11,000 | Memory for agents |
| Droid | Python | 12,000 | Self-improving agent |
| Graphiti | Python | 12,000 | Memory knowledge graph |

### Frameworks & SDKs:
| Name | Language | Stars | Purpose |
|------|----------|-------|---------|
| LangChain | Python | 100,000 | Agent framework |
| LangGraph | Python | 50,000 | Agent workflow graphs |
| CrewAI | Python | 30,000 | Multi-agent orchestration |
| ADK (Google) | Python | 10,000 | Agent Development Kit |
| AG2 | Python | 19,000 | Multi-agent conversation |
| AgentKit (Coinbase) | TypeScript | 12,000 | Onchain agent actions |
| AgentQL | Python | 15,000 | Web data extraction |
| BitAgent | Python | 7,000 | Task automation |
| Dapr Agent | Go | — | Distributed agent runtime |
| Dasein | Rust | — | Agent framework |
| GraphBit | Python | 7,000 | Validated agent workflows |
| Haystack | Python | 18,000 | RAG + agent pipelines |
| LlamaIndex | Python | 37,000 | Data framework for agents |
| Mastra | TypeScript | 19,000 | TypeScript agent framework |
| OpenAI Agents SDK | Python | 15,000 | OpenAI's agent SDK |
| PydanticAI | Python | 11,000 | Python agent framework |
| Vapi | TypeScript | 16,000 | Voice agent platform |
| Zeroscope | Python | 8,000 | Agent observability |
| AxonFlow | Python | 6,000 | Agent workflow engine |
| AxonerAI | — | — | Agent performance analysis |

### TUI / Terminal Libraries:
| Name | Language | Stars | Purpose |
|------|----------|-------|---------|
| Ratatui | Rust | 10,000 | Terminal UI framework |
| Bubble Tea | Go | 20,000 | Elm-inspired TUI |
| Ink | TypeScript | 9,000 | React for CLI |
| Textual | Python | 17,000 | TUI framework |
| Charmbracelet | Go | — | Terminal tool ecosystem |
| Lip Gloss | Go | — | Style terminal output |
| Huh | Go | — | Interactive prompts |

---

## 12. FORKABLE SOURCE CODE — Specific Files to Study & Improve

### Goose (Block/AAIF) — Rust Workspace, MCP-Native
**Repo:** https://github.com/aaif-goose/goose (moved from block/goose)
**Stars:** 32,300+ | **Language:** 61.5% Rust | **License:** Apache-2.0
**Architecture:** Cargo workspace with 5 crates + Electron desktop

| File Path | What It Does | Fork & Improve For |
|-----------|-------------|-------------------|
| `crates/goose/src/lib.rs` | Core library — Provider trait, message types, session model | Our `awakened-llm` Provider trait design |
| `crates/goose/src/provider.rs` | Unified Provider trait wrapping all LLM backends | Replace our basic provider.rs with their battle-tested pattern |
| `crates/goose/src/session.rs` | Session management with history, resumption, forking | Our `awakened-memory` session model — they have resume/fork |
| `crates/goose/src/agent.rs` | Agent loop — ReAct pattern, tool execution, error recovery | Our `awakened-core` turn loop — theirs handles tool call retries |
| `crates/goose-cli/src/session/mod.rs` | CLI session — interactive + headless modes | Our `awakened-core` run_loop() — they have proper output channels |
| `crates/goose-cli/src/session/output.rs` | Output formatting — themes, truncation, priority filtering | Our `awakened-tui` widgets — they handle large output gracefully |
| `crates/goose-cli/src/cli.rs` | CLI entry point — clap args, session management | Our `main.rs` — they have `--resume`, `--fork`, `-t` for headless |
| `crates/goose-mcp/src/lib.rs` | Built-in MCP server implementations | Our `awakened-tools` — implement MCP server to expose our tools |
| `crates/goose-server/src/lib.rs` | HTTP server (goosed) — serves agent via API | Our `awakened-server` — they use ACP (Agent Client Protocol) |
| `crates/goose-acp/src/lib.rs` | Agent Client Protocol — standardized agent API | NEW: We should implement ACP compatibility layer |

**Key insight:** Goose routes ALL tools through MCP. Every tool is an MCP server. This is the cleanest architecture — we should adopt it.

### OpenAI Codex CLI (Rust) — Most Production-Ready
**Repo:** https://github.com/openai/codex
**Stars:** 82,900+ | **Language:** 94.9% Rust | **License:** Apache-2.0

| File Path | What It Does | Fork & Improve For |
|-----------|-------------|-------------------|
| `codex-rs/core/src/codex.rs` | Core orchestration — turn loop, tool calls, model interaction | Our `awakened-core/runtime.rs` — theirs is production-tested |
| `codex-rs/core/src/config.rs` | Configuration — model selection, approval modes, sandbox settings | Our `awakened-config` — they have granular permission modes |
| `codex-rs/core/src/sandbox.rs` | Bubblewrap sandbox — process isolation, filesystem restrictions | Our tool security — CRITICAL for bash_exec safety |
| `codex-rs/core/src/exec.rs` | Command execution — approval policy, timeout, output capture | Our `BashExecTool` — they have rule-based exec policy |
| `codex-rs/core/src/rollout.rs` | Rollout management — conversation items, token counting | Our turn response tracking |
| `codex-rs/core/src/mcp_client.rs` | MCP client — server discovery, tool invocation, parallel calls | Our `awakened-tools` MCP integration |
| `codex-rs/core/src/protocol.rs` | JSON-RPC protocol — app-server communication | Our `awakened-server` API design |
| `codex-rs/tui/src/chatwidget.rs` | TUI chat widget — streaming, tool display, message rendering | Our `awakened-tui` — exact use case match |
| `codex-rs/tui/src/render.rs` | Rendering — diff display, syntax highlighting, status bars | Our TUI rendering layer |
| `codex-rs/app-server/src/lib.rs` | App server — JSON-RPC over stdio for IDE integration | Our server could support this for VS Code extension |
| `codex-rs/core/src/agents.md` | AGENTS.md loader — per-repo instructions | Our `awakened-config` — add AGENTS.md support |

**Key insight:** Codex has THREE permission modes (read-only, auto-edit, full-access). We should add this to our tool execution.

### Aider (Python) — Git-Native, Most Battle-Tested
**Repo:** https://github.com/Aider-AI/aider
**Stars:** 41,200+ | **Language:** Python | **License:** Apache-2.0
**Installs:** 4.1M+ | **Tokens/week:** 15 billion

| File Path | What It Does | Fork & Improve For |
|-----------|-------------|-------------------|
| `aider/repo.py` | Repository mapping — codebase structure extraction | Our memory system — they map entire repo for context |
| `aider/coders/base_coder.py` | Base coder — edit patterns, diff parsing, retry logic | Our turn loop — their edit retry is battle-tested |
| `aider/diff_parsing.py` | Diff parsing — SEARCH/REPLACE block extraction | Our file_write tool — use their diff format for precise edits |
| `aider/commands.py` | Command system — slash commands, session management | Our TUI commands — they have `/add`, `/drop`, `/undo`, `/git` |
| `aider/history.py` | Chat history — message persistence, summarization | Our memory crate — they summarize long conversations |
| `aider/watch.py` | File watcher — detect external edits, sync changes | Our config hot-reload — watch for file changes |
| `aider/repomap.py` | Repo map — tags, function signatures, dependency graph | Our memory indexing — they use tree-sitter for code analysis |
| `aider/io.py` | I/O layer — input handling, output formatting, confirmation | Our TUI input — they have rich confirmation dialogs |

**Key insight:** Aider's repo map (repomap.py) uses tree-sitter to extract function signatures. This gives the LLM context about the ENTIRE codebase without sending all source code. We should implement this.

### OpenHands (Python) — Enterprise Agent Platform
**Repo:** https://github.com/OpenHands/OpenHands
**Stars:** 68,500+ | **License:** MIT | **Funding:** $18.8M Series A

| File Path | What It Does | Fork & Improve For |
|-----------|-------------|-------------------|
| `openhands/agenthub/main/agent.py` | Main agent loop — planning, execution, observation | Our agent manager — they solve 50%+ of real GitHub issues |
| `openhands/runtime/impl/local/local_runtime.py` | Local runtime — sandbox, file ops, command execution | Our tool sandbox — they have production-grade isolation |
| `openhands/server/session.py` | Server session — WebSocket, event streaming | Our server — they use WebSocket for real-time updates |
| `openhands/memory/conversation.py` | Conversation memory — context window management | Our memory crate — they handle context overflow gracefully |

### Cline/Roo Code (TypeScript) — VS Code Agent
**Repo:** https://github.com/cline/cline (58,600 stars)
**Fork:** https://github.com/RooCodeInc/Roo-Code (22,500 stars)

| File Path | What It Does | Fork & Improve For |
|-----------|-------------|-------------------|
| `src/core/Cline.ts` | Core agent — tool execution, file editing, approval flow | Our turn loop — they have step-by-step approval |
| `src/services/browser/BrowserSession.ts` | Browser automation — Playwright integration | Our future web interaction tools |
| `src/api/providers/` | Provider implementations — OpenAI, Anthropic, Ollama | Our LLM providers — reference implementations |
| `src/core/assistant-message/` | Message parsing — tool call extraction, diff application | Our turn response parsing |

---

## 13. FORUM ISSUES & COMMON PITFALLS (Avoid These)

### Issue: Context Window Overflow (ALL agents)
**Where reported:** Reddit r/ChatGPTCoding, GitHub issues across all repos
**Problem:** Loading all tool schemas + full codebase into context → 47k+ tokens just for tools
**Solution:** Dynamic discovery (mcp-cli pattern) — load only needed tool schemas. Goose uses this.
**Our action:** Implement lazy tool loading in `awakened-tools/registry.rs`

### Issue: Token Explosion with Agent Mode
**Where reported:** Reddit — "aider-ce uses SIGNIFICANTLY less tokens compared to RooCode"
**Problem:** Agent mode loops consume 50K+ tokens for simple tasks
**Solution:** aider-ce's agent mode works within 50K context. Key: limit max iterations, summarize history.
**Our action:** Add `max_turn_iterations` config, auto-summarize after N turns

### Issue: Bloated PRs from AI Agents
**Where reported:** Reddit — "each PR is worth 5K-10K lines. Half my day wasted reviewing"
**Problem:** AI agents make too many changes in one turn, reviewers can't understand the diff
**Solution:** Surgical edits (Aider's SEARCH/REPLACE blocks), not full file rewrites
**Our action:** Use diff-based file editing, not full file replacement

### Issue: TUI State Management Without Framework
**Where reported:** "Building AI Agents in Rust" book, Chapter 9
**Problem:** "No React. No virtual DOM. No automatic re-rendering. Immediate-mode is fundamentally different."
**Solution:** Redraw entire screen every frame. Manage all state manually. Use AppState struct.
**Our action:** Follow the book's AppState pattern for `awakened-tui`

### Issue: Session Persistence After Crash
**Where reported:** Codex CLI issues, OpenCode issues
**Problem:** In-memory sessions lost on crash. JSON files corrupted during write.
**Solution:** SQLite with WAL mode (Codex), atomic writes via temp file + rename
**Our action:** Phase 4 SQLite migration handles this

### Issue: Tool Execution Hangs Forever
**Where reported:** Multiple agent CLIs
**Problem:** Shell commands that never return (interactive prompts, infinite loops)
**Solution:** Strict timeout enforcement, process group killing, non-interactive flags
**Our action:** `BashExecTool` must use `timeout`, `--no-interact`, process group kill

### Issue: API Key Management
**Where reported:** All agent CLI forums
**Problem:** Hardcoded keys, keys in config files, no key rotation
**Solution:** Environment variables, keychain integration, per-provider key files
**Our action:** Add keychain support in `awakened-config`

### Issue: Mouse Events Enabled But Not Handled
**Where reported:** Our own code review (L6)
**Problem:** `EnableMouseCapture` called but mouse events ignored in event loop
**Solution:** Either handle `Event::Mouse` or remove the call
**Our action:** Fix in Phase 6

### Issue: Development Dead on Original Repos
**Where reported:** Reddit — "Development has been pretty much dead on Aider"
**Problem:** Original Aider repo stalled. Fork `aider-ce` (https://github.com/dwash96/aider-ce) adding agent mode, MCP, skills
**Lesson:** Watch for repo activity before depending on a project. Forks can become the real project.
**Our action:** Monitor activity of repos we reference

### Issue: Goose Terminal Integration Confusion
**Where reported:** nickyt.co blog — "I expected it to drop me into a conversational session"
**Problem:** `@goose` one-off command vs interactive session — users confused about the difference
**Lesson:** Clear UX distinction between one-shot and interactive modes
**Our action:** Make `awakened run` (one-shot) vs `awakened tui` (interactive) clearly different

### Issue: Python GIL Contention for High-Concurrency
**Where reported:** AxonerAI article, multiple Rust AI framework discussions
**Problem:** Python agent frameworks freeze under load due to GIL
**Solution:** Rust + tokio — no GIL, true parallelism
**Our action:** This validates our Rust choice. Emphasize in marketing.

### Issue: LangChain Spaghetti
**Where reported:** Reddit — "turns into spaghetti fast once you start chaining multiple agents"
**Problem:** LangChain's flexibility leads to unmaintainable code for complex workflows
**Solution:** GraphBit's validated DAGs, or Rust's type-safe trait system
**Our action:** Our trait-based architecture (Tool, Provider, Skill) avoids this

---

## 14. PEOPLE & COMMUNITIES TO FOLLOW

| Person/Org | Role | Why Follow | Link |
|------------|------|------------|------|
| Kujtim Hoxha (@kujtimiihoxha) | OpenCode creator | Now at Charmbracelet, building next-gen terminal tools | https://github.com/kujtimiihoxha |
| Paul Gauthier | Aider creator | Most battle-tested git-native agent | https://github.com/paul-gauthier |
| Block/AAIF | Goose maintainers | Production-grade MCP-native agent at scale | https://github.com/aaif-goose |
| OpenAI Codex team | Codex maintainers | Most active Rust agent (700+ releases) | https://github.com/openai/codex |
| Zylos Research | CLI agent analysis | Deep architectural comparisons | https://zylos.ai/research |
| bradAGI | CLI agent directory | Curated landscape of all terminal agents | https://github.com/bradAGI/awesome-cli-coding-agents |
| Charmbracelet | Terminal tools | Bubble Tea, Lip Gloss, Huh — TUI ecosystem | https://github.com/charmbracelet |
| Agentic AI Foundation | Linux Foundation | Stewards AGENTS.md, Goose, open agent standards | https://aaif.io |
| Ratatui community | TUI framework | Active Rust TUI development | https://github.com/ratatui/ratatui |
| Phil Schmid | mcp-cli creator | Dynamic MCP discovery patterns | https://github.com/philschdim |

---

## 15. SPECIFIC CODE PATTERNS TO STEAL (Not Copy — Learn From)

### Pattern 1: Goose's Provider Trait
```rust
// From: crates/goose/src/provider.rs
// Why: Battle-tested, handles all edge cases
// Improve: Add our streaming + timeout support
```

### Pattern 2: Codex's Permission Modes
```rust
// From: codex-rs/core/src/exec.rs
// Why: Three-tier security (read-only, auto-edit, full-access)
// Improve: Add per-tool permission overrides
```

### Pattern 3: Aider's Repo Map
```python
# From: aider/repomap.py
# Why: Tree-sitter based code extraction, works with 100+ languages
# Improve: Port to Rust using tree-sitter Rust bindings
```

### Pattern 4: Goose's Session Resume/Fork
```rust
// From: crates/goose-cli/src/session/mod.rs
// Why: SQLite-backed sessions with resume and fork
// Improve: Add session diff/merge capabilities
```

### Pattern 5: Codex's Bubblewrap Sandbox
```rust
// From: codex-rs/core/src/sandbox.rs
// Why: Production-grade process isolation
# Improve: Add WASM sandboxing as alternative
```

### Pattern 6: OpenCode's Multi-Session Parallel
```typescript
// From: OpenCode session management
// Why: Multiple AI agents on same project without conflict
// Improve: Add conflict resolution for concurrent edits
```
