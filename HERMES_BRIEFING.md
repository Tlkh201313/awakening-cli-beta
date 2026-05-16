# HERMES BRIEFING — AWAKENED Project

> Generated: 2026-05-16
> Audience: hermes agent (contributing AI developer)
> Purpose: Full project scope, architecture, current state, bugs, and execution strategy
> Read this completely before touching any code

---

## 1. WHAT WE'RE BUILDING

**AWAKENED** is a Rust-powered CLI framework — a "Terminal Intelligence Layer." It combines the raw speed of **jcode** (a high-performance terminal AI agent achieving ~28MB idle RAM, sub-ms TUI render, 48.7ms time-to-input) with the extensibility of **Claude Code** (skills, sub-agents, plugins, MCP servers).

Think of it as: an AI coding assistant that runs in your terminal, built in Rust, designed to be faster than anything else in the space while supporting a rich ecosystem of extensions.

**Design lineage:** jcode (performance DNA) → AWAKENED (jcode speed + Claude Code extensibility)

**Tagline:** "Terminal Intelligence Layer"

**Brand:** ASCII logo, orange accent (#FF8C42), geometric ◆ mark, monospace-only Unicode symbols, zero emoji.

---

## 2. ARCHITECTURE

### 2.1 Workspace Structure

27 crates in a Cargo workspace at `awakened/`. Root workspace `Cargo.toml` defines shared dependencies and build profiles.

```
awakened-cli/
├── awakened/                    # Workspace root
│   ├── Cargo.toml               # Workspace definition (27 members)
│   └── crates/
│       ├── awakened/            # Binary entrypoint (clap CLI)
│       ├── awakened-core/       # Agent runtime, turn loop, session state
│       ├── awakened-config/     # TOML config, ArcSwap hot-reload
│       ├── awakened-server/     # Axum HTTP + WebSocket + Unix socket
│       ├── awakened-tui/        # ratatui terminal UI
│       ├── awakened-skills/     # SKILL.md parsing, auto-activation
│       ├── awakened-agents/     # Sub-agent orchestration
│       ├── awakened-tools/      # Tool registry (read/write/edit/shell/grep/glob/web)
│       ├── awakened-memory/     # SQLite persistence, ONNX embeddings, RAG
│       ├── awakened-plugins/    # Plugin system (libloading)
│       ├── awakened-llm/        # LLM abstraction layer
│       ├── awakened-provider/   # 75+ LLM provider registry
│       ├── awakened-mcp/        # Model Context Protocol (rmcp SDK)
│       ├── awakened-monitor/    # Hardware detection, resource monitoring, safety
│       ├── awakened-swarm/      # Multi-agent collaboration
│       ├── awakened-web/        # Web fetch/search tools
│       ├── awakened-git/        # Git integration
│       ├── awakened-perms/      # Permission system
│       ├── awakened-tasks/      # Task management
│       ├── awakened-subagents/  # Subagent definitions
│       ├── awakened-hooks/      # Event hooks
│       ├── awakened-lsp/        # Language Server Protocol
│       ├── awakened-plan/       # Plan protocol
│       ├── awakened-review/     # Code review
│       ├── awakened-checkpoints/# Session checkpoints
│       ├── awakened-automem/    # Automatic memory management
│       └── awakened-cron/       # Scheduled tasks
├── ARCHITECTURE.md              # Technical architecture document
├── BUGS_AND_PLAN.md             # Original bug report (superseded)
├── docs/                        # Documentation
├── src/                         # Top-level source (legacy)
└── tests/                       # Test directory (empty)
```

### 2.2 Crate Layer Breakdown

**Core Layer:**
| Crate | Responsibility | Key Types |
|-------|---------------|-----------|
| `awakened-core` | Agent turn loop, session state, tool orchestration | `AgentRuntime`, `Session`, `TurnResult`, `ToolExecutor` |
| `awakened-config` | TOML config loading, env override, hot-reload via ArcSwap | `Config`, `SharedConfig`, `ConfigLoader` |
| `awakened-server` | HTTP/WebSocket/Unix socket server, session multiplexing | `Server`, `SessionManager`, handlers |

**UI Layer:**
| Crate | Responsibility | Key Types |
|-------|---------------|-----------|
| `awakened-tui` | ratatui terminal UI, two-column layout, 4 breakpoints | `App`, `Tui`, `AppState`, widgets |

**Intelligence Layer:**
| Crate | Responsibility | Key Types |
|-------|---------------|-----------|
| `awakened-skills` | SKILL.md parsing, trigger matching, hot-reload | `Skill`, `SkillEngine`, `TriggerPattern` |
| `awakened-agents` | Sub-agent spawn, chain, parallel execution | `AgentHandle`, `AgentOrchestrator`, `AgentType` |
| `awakened-tools` | Tool registry, permission checks, execution | `Tool` trait, `ToolRegistry`, `ToolResult` |
| `awakened-memory` | SQLite storage, ONNX embeddings, cosine similarity, RAG | `MemoryStore`, `EmbeddingEngine`, `VectorDatabase` |
| `awakened-provider` | 75+ LLM provider registry, OpenAI-compatible adapter | `ProviderRegistry`, `OpenAiCompatibleProvider` |
| `awakened-llm` | LLM abstraction layer | — |
| `awakened-mcp` | MCP client via rmcp SDK, tool proxy | `McpManager`, `McpProxyTool` |

**Advanced Layer:**
| Crate | Responsibility | Key Types |
|-------|---------------|-----------|
| `awakened-swarm` | Multi-agent collaboration, conflict detection, messaging | `SwarmManager`, `FileRegistry`, `MessageBus` |
| `awakened-monitor` | Hardware detection, resource monitoring, safety limits, leak guard | `HardwareProfile`, `ResourceMonitor`, `SafetyLimits`, `LeakGuard` |
| `awakened-plugins` | Plugin registry, dynamic library loading, policy | `PluginRegistry`, `PluginManifest`, `PolicyEngine` |
| `awakened-web` | Web fetch/search tools | — |
| `awakened-git` | Git integration | — |
| `awakened-perms` | Permission system | — |
| `awakened-tasks` | Task management | — |
| `awakened-subagents` | Subagent definitions | — |
| `awakened-hooks` | Event hooks | — |
| `awakened-lsp` | Language Server Protocol | — |
| `awakened-plan` | Plan protocol | — |
| `awakened-review` | Code review | — |
| `awakened-checkpoints` | Session checkpoints | — |
| `awakened-automem` | Automatic memory management | — |
| `awakened-cron` | Scheduled tasks | — |

### 2.3 Dependency Graph (Conceptual)

```
                    awakened (binary)
                          │
          ┌───────────────┼───────────────┐
          ▼               ▼               ▼
    awakened-tui    awakened-core    awakened-server
          │               │               │
          │      ┌────────┼────────┐      │
          │      ▼        ▼        ▼      │
          │  skills   agents   tools      │
          │      │        │        │      │
          └──────┼────────┼────────┼──────┘
                 ▼        ▼        ▼
              memory   provider   mcp
                 │        │
                 └───┬────┘
                     ▼
                  config
```

### 2.4 Server + Client Architecture (jcode Pattern)

```
┌─────────────────────────────────────────────────────────────┐
│ SERVER (daemon) — ~30 MB                                    │
│ awakened serve                                              │
│ ├── Unix socket: $TMPDIR/awakened.sock                      │
│ ├── Provider pool (shared across sessions)                  │
│ ├── MCP pool (shared across sessions)                       │
│ ├── Memory store (shared, deduplicated)                     │
│ ├── Swarm coordinator (multi-agent conflict detection)      │
│ └── Sessions: fox, bear, owl                                │
└─────────────────────────────────────────────────────────────┘
          ▲                    ▲                    ▲
          │ Unix socket        │ Unix socket        │ Unix socket
          ▼                    ▼                    ▼
   ┌──────────────┐    ┌──────────────┐    ┌──────────────┐
   │ Client 1 TUI │    │ Client 2 TUI │    │ Client 3 TUI │
   │ ~15 MB each  │    │ ~15 MB each  │    │ ~15 MB each  │
   └──────────────┘    └──────────────┘    └──────────────┘
```

Key insight: Memory efficiency comes from **shared server state**. Each client is a thin TUI renderer. The server holds all heavy state (provider connections, memory graph, tool registry).

---

## 3. KEY DESIGN PRINCIPLES

| Principle | Meaning |
|-----------|---------|
| **Speed-first** | Sub-100ms cold start, sub-ms TUI render, <20MB idle memory. Performance is a visual feature. |
| **Zero-cost abstractions** | No runtime overhead for unused features. Traits, generics, compile-time dispatch. |
| **Composable** | Skills, agents, and tools compose without coupling. Clean boundaries. |
| **Safe by default** | Memory-safe, permission-gated tool execution. No path traversal, no unbounded shell. |
| **Unix philosophy** | Small focused crates with clean boundaries. Single responsibility per crate. |
| **Terminal-first** | All symbols: Unicode box-drawing (no emoji). All colors: ANSI with true-color fallback. Keyboard-driven, mouse optional. |
| **State is visible** | User always knows: what's running, what's waiting, what failed. No hidden state. |

### 3.1 Performance Targets (Surpass jcode)

| Metric | jcode | AWAKENED Target | Strategy |
|--------|-------|-----------------|----------|
| Idle client memory | ~28 MB | **<20 MB** | jemalloc, lazy init, zero dead code |
| Server memory | ~40 MB | **<30 MB** | Shared state, no per-session duplication |
| Active session | ~50-65 MB | **<40 MB** | Lightweight client, server-managed state |
| Frame render time | 0.67 ms (1,400 FPS) | **<0.5 ms (2,000+ FPS)** | Dirty-rect rendering, skip unchanged widgets |
| Time to first frame | 14.0 ms | **<10 ms** | Parallel init, defer non-critical setup |
| Time to first input | 48.7 ms | **<35 ms** | Pre-warm event loop, async provider connect |
| Extra memory per session | ~9.9 MB | **<7 MB** | Shared server, thin client protocol |
| CPU at idle | ~0.3% | **<0.2%** | Event-driven, no polling loops |
| 10 sessions total | ~117 MB | **<90 MB** | Shared memory graph, deduplicated state |

### 3.2 TUI Layout Breakpoints

| Breakpoint | Min Width | Sidebar | Main | Status Bar |
|---|---|---|---|---|
| Wide | ≥120 cols | 24 cols (full) | remaining | Full segments |
| Medium | 80-119 cols | 24 cols (full) | remaining | Truncated segments |
| Narrow | 50-79 cols | 4 cols (icons) | remaining | Minimal (agent + mode) |
| Micro | <50 cols | hidden | full | Hidden |

---

## 4. CURRENT STATE

**Honest assessment:** All 27 crates exist as scaffolds with trait definitions and placeholder implementations. The code compiles (mostly) but does nothing real.

| Metric | Value |
|--------|-------|
| Crates | 27 (all scaffolded) |
| Source files | ~32+ .rs files |
| Tests | **ZERO** |
| LLM integration | **ZERO** |
| Business logic | **ZERO** |
| Tools implemented | **ZERO** (trait definitions only) |
| Memory backend | JSON file stubs (needs SQLite migration) |
| Compilation | Passes with warnings; `--all-features` fails |

**What exists:**
- Struct definitions and trait signatures in all crates
- Placeholder `run_turn()` that returns hardcoded strings
- Basic TUI event loop with simple message list
- Config types with TOML parsing
- Server stubs with Axum routes
- SKILL.md parser skeleton
- Agent manager with no orchestration logic

**What does NOT exist:**
- No actual LLM API calls
- No tool implementations (read/write/edit/shell/etc.)
- No embedding generation or vector search
- No MCP server connections
- No plugin loading
- No swarm coordination
- No hardware detection
- No tests of any kind

---

## 5. KNOWN BUGS

### Critical (Will Sink Your Boat)

| ID | Issue | Location | Impact | Fix |
|----|-------|----------|--------|-----|
| **C1** | Server write lock blocks ALL requests during LLM call | `crates/awakened-server/src/handlers.rs:92-115` | One slow LLM call = total server freeze | Extract `Runtime` as `Arc<Runtime>`, clone before turn, release lock, re-acquire only for session update |
| **C2** | `awakened-plugins` doesn't compile with `--all-features` | `crates/awakened-plugins/src/registry.rs:157-158` | Broken feature gate | Add `use anyhow::Context;` |
| **C3** | `Runtime::shutdown()` never called — sessions lost on exit | `crates/awakened-core/src/runtime.rs:299-315` | Ctrl+C = all data lost | Wire into TUI cleanup + server graceful shutdown via `tokio::signal::ctrl_c()` |
| **C4** | `Cargo.lock` is gitignored — unreproducible builds | `awakened/.gitignore` | Different dependency resolution per machine | Remove from `.gitignore`, commit it |
| **C5** | Runtime ownership model — session always None | `crates/awakened-core/src/runtime.rs` | `new_session()` can NEVER be called after Runtime moves into Arc | Split session management; use `Arc<RwLock<Session>>` |

### Major (Correctness & Quality)

| ID | Issue | Location | Fix |
|----|-------|----------|-----|
| **M1** | `Agent::info()` returns `Uuid::nil()` | `crates/awakened-agents/src/agent.rs:53-61` | Store `id: Uuid` field, set at registration |
| **M2** | Redundant session lookup in `run_turn` handler | `crates/awakened-server/src/handlers.rs:97, 108` | Keep mutable reference from first lookup |
| **M3** | `TurnMessage::role` is `String` — no type safety | `crates/awakened-core/src/turn.rs:23-25` | Use `enum MessageRole { User, Assistant, System }` |
| **M4** | TUI input doesn't handle paste or IME | `crates/awakened-tui/src/tui.rs:217-220` | Handle `Event::Paste(String)`, enhanced keyboard mode |
| **M5** | `MemoryStore::append_memory` not atomic | `crates/awakened-memory/src/store.rs:100-104` | Migrate to SQLite (Phase 4) |
| **M6** | `awakened_core` tight coupling to config + memory | `crates/awakened-core/Cargo.toml` | Define traits for `ConfigProvider` and `MemoryStore`, inject |
| **M7** | `poll_crossterm_event` spawns new blocking task every 50ms | `crates/awakened-tui/src/tui.rs:22-30` | Dedicated input task with `tokio::select!` |
| **M8** | `SharedConfig` with `ArcSwap` defined but never used | `crates/awakened-config/src/lib.rs:49-67` | Wire into `Runtime` or remove |

### Minor (Maintainability)

| ID | Issue | Fix |
|----|-------|-----|
| **m1** | Zero tests across all crates | Add `#[cfg(test)]` modules, target 80%+ coverage |
| **m2** | Theme constants in `widgets.rs` never used | Use design spec colors or remove |
| **m3** | `awakened_plugins` crate has no consumers | Wire into runtime |
| **m4** | `async_trait` macro used — native async traits available in Rust 1.75+ | Migrate to native `async fn` in traits |
| **m5** | `thiserror` 1.0 — version 2.0 exists | Upgrade |
| **m6** | `execute_turn` ignores `tool_calls` parameter | Implement tool-call → execute → replay loop |
| **m7** | `SkillContext` is not `Send` | Make `Send` for async thread boundaries |
| **m8** | Clippy: `sort_by` → `sort_by_key` | Use `sort_by_key` |

### Positive Observations

- Clean crate boundaries with single responsibility per crate
- Panic-safe TUI terminal restore (panic hook correctly restores raw mode)
- Good error type design using `thiserror` enums
- Builder pattern on data types (`TurnRequest::with_context()`, etc.)
- Comprehensive design documentation (DESIGN_SPEC.md, IMPLEMENTATION_PLAN.md, ARCHITECTURE.md, BENCHMARKS.md)
- Release profile optimization (LTO fat, opt-level z, strip, panic=abort)

---

## 6. HOW WE'RE GOING TO SUCCEED

### 6.1 Implementation Phases (8 Phases)

**Phase 1: Critical Fixes + New Crates Scaffold (Week 1)**
- Fix C1-C5 critical bugs
- Fix M2, M7, M8 major issues
- Scaffold new crates: `awakened-monitor`, `awakened-provider`, `awakened-swarm`, `awakened-mcp`
- Add `reqwest` and `rusqlite` dependencies

**Phase 2: All 75+ Providers Registered + Localhost Security (Week 2)**
- Register ALL 49 provider definitions (45 OpenAI-compatible + 4 native)
- Implement `OpenAiCompatibleProvider` (serves 40+ via base URLs)
- Implement native adapters: Anthropic, Bedrock, Vertex, Local GGUF
- Unix socket 0600 permissions, cookie-based auth, rate limiting, origin validation

**Phase 3: Hardware Detection + Safety + Benchmarks (Week 2-3)**
- `HardwareProfile::detect()` — CPU, RAM, GPU cascade (<5ms)
- `ResourceMonitor` — cached snapshots (<0.2% CPU idle)
- `SafetyLimits` — auto-throttle, backoff
- `LeakGuard` — memory growth tracking
- jemalloc integration (release, feature-gated)
- TUI monitor panel (press M to toggle)

**Phase 4: Server/Client Architecture (Week 3)**
- Shared server daemon (Unix socket / named pipes)
- Lightweight TUI clients (~15 MB each)
- Client reconnect with exponential backoff
- Hot reload via `exec()` (Unix) / spawn-kill (Windows)
- Migrate memory store to SQLite
- Decouple `awakened_core` from config/memory via traits

**Phase 5: Swarm + MCP + Subagents (Week 3-4)**
- `SwarmManager` — multi-agent coordination, conflict detection
- `FileRegistry` — who read/edited which file
- `MessageBus` — DM, repo broadcast, global broadcast
- `McpManager` — load MCP servers, proxy tools
- `SubAgentSpawner` — specialized roles (Planner, Reader, Reasoner, Executor, Reviewer)

**Phase 6: TUI Polish + Self-Dev (Week 4)**
- `tui-textarea` for cursor navigation, paste, IME
- `MessageRole` enum (fix M3)
- Command history, Ctrl+R search, Shift+Enter multi-line
- Dirty-rect rendering (2,000+ FPS target)
- Streaming output display
- `SelfDevManager` — build, test, hot-reload, canary deploy

**Phase 7: Core Runtime Fixes + Server Hardening (Week 4-5)**
- Fix `Agent::info()` (M1)
- Implement tool-call → execute → replay loop (m6)
- Make `SkillContext` `Send` (m7)
- ErrorResponse struct, input validation, API key auth
- Graceful shutdown, streaming SSE, WebSocket
- Integration tests for all server endpoints

**Phase 8: Testing + CI + Release (Week 5-8)**
- Unit tests: 80%+ coverage per crate
- Integration tests: server endpoints, tool execution, memory ops
- Mock LLM provider for tests
- CI pipeline: check, clippy, test, fmt
- Cross-platform binaries, `cargo publish`

### 6.2 Checkpoint Strategy

Git tags at each phase completion for rollback capability:
- `checkpoint-phase-0` — Current state (scaffold)
- `checkpoint-phase-1` — Critical fixes + new crates scaffolded
- `checkpoint-phase-2` — 75+ providers registered + localhost security
- `checkpoint-phase-3` — Hardware detection + safety limits + benchmarks
- `checkpoint-phase-4` — Server/client architecture + SQLite memory
- `checkpoint-phase-5` — Swarm + MCP + subagents functional
- `checkpoint-phase-6` — TUI polished + self-dev mode
- `checkpoint-phase-7` — Core fixes + server hardened
- `checkpoint-phase-8` — Tests + CI + release ready

Rollback: `git checkout checkpoint-phase-N`

---

## 7. TECH STACK

| Category | Technology | Version | Purpose |
|----------|-----------|---------|---------|
| Language | Rust | 2021 edition, MSRV 1.75 | Core language |
| Async runtime | tokio | 1.36 | Async execution, channels, signals |
| TUI framework | ratatui | 0.26 | Terminal rendering |
| Terminal backend | crossterm | 0.27 | Terminal control, events |
| HTTP server | axum | 0.7 | REST API, WebSocket |
| HTTP middleware | tower + tower-http | 0.4 + 0.5 | Tracing, rate limiting |
| HTTP client | reqwest | 0.12 | LLM API calls, web fetch |
| CLI parsing | clap | 4.5 | Argument parsing, shell completion |
| Serialization | serde + serde_json | 1.0 | JSON encoding/decoding |
| Config | toml | 0.8 | TOML config files |
| Database | rusqlite | 0.31 (bundled) | Session/memory persistence |
| Embeddings | ort (ONNX Runtime) | — | Local embedding generation |
| Vectors | ndarray | — | Cosine similarity math |
| UUID | uuid | 1.7 | Session/agent IDs |
| Time | chrono | 0.4 | Timestamps |
| Error handling | thiserror + anyhow | 1.0 | Typed errors + context |
| Logging | tracing + tracing-subscriber | 0.1 + 0.3 | Observability |
| Channels | async-channel | 2.2 | Inter-agent communication |
| MCP SDK | rmcp | 0.3 | Model Context Protocol |
| Plugins | libloading | 0.8 | Dynamic library loading |
| Config hot-reload | arc-swap | 1.7 | Lock-free config updates |
| Scheduling | cron | 0.12 | Cron job parsing |
| HTML processing | html2md, html-escape, urlencoding | — | Web content extraction |

### Build Profiles

```toml
[profile.release]
lto = "fat"
codegen-units = 1
opt-level = "z"
strip = "debuginfo"
panic = "abort"

[profile.release-fast]
inherits = "release"
lto = "thin"
opt-level = 3
strip = "none"

[profile.dev]
split-debuginfo = "unpacked"
```

---

## 8. 75+ LLM PROVIDER REGISTRY

### OpenAI-Compatible (45 providers via single adapter)

One `OpenAiCompatibleProvider` implementation serves all of these by varying `base_url` and headers:

openai, google, groq, openrouter, deepseek, xai, mistral, together, fireworks, cerebras, deepinfra, baseten, huggingface, moonshot, minimax, zai, venice, 302ai, nebius, ionet, cortecs, scaleway, ovhcloud, stackit, nvidia, azure, azure_cognitive, sap, github_copilot, gitlab_duo, cloudflare, cloudflare_workers, helicone, vercel, llmgateway, zenmux, digitalocean, frogbot, atomic_chat, opencode_zen, opencode_go, ollama, ollama_cloud, lmstudio, llamacpp

### Native Adapters (4 providers)

| Provider | Protocol | Notes |
|----------|----------|-------|
| anthropic | Native `/v1/messages` | Different API format from OpenAI |
| bedrock | AWS SDK `invoke_model` | IAM authentication |
| vertexai | Google SDK | IAM authentication |
| local_gguf | In-process (llama.cpp/candle) | No network, runs locally |

### Config Pattern

```toml
# awakened.toml
[agent]
provider = "nvidia"
model = "meta/llama-3.1-70b-instruct"

# API keys from environment (never stored in config)
# OPENAI_API_KEY, ANTHROPIC_API_KEY, NVIDIA_API_KEY, etc.
```

---

## 9. TUI DESIGN SYSTEM

### Color Palette

| Token | Dark Color | Usage |
|-------|-----------|-------|
| `bg-primary` | `#0E0E12` | Main background |
| `bg-surface` | `#16161C` | Panels, cards |
| `fg-primary` | `#E8E8EC` | Primary text |
| `accent-primary` | `#FF8C42` | Primary actions, active agent |
| `accent-secondary` | `#6CB4EE` | Secondary actions |
| `accent-tertiary` | `#C9A0DC` | Tertiary accents |
| `accent-success` | `#7EC699` | Success states |
| `accent-warning` | `#F0A050` | Warnings |
| `accent-error` | `#FF6B6B` | Errors |
| `accent-info` | `#89D4E3` | Info, tooltips |

### Key Symbols (Unicode, monospace-safe)

| State | Symbol | Meaning |
|-------|--------|---------|
| Agent active | `▶` | Processing |
| Agent idle | `◌` | Waiting |
| Agent spawning | `◉` | Initializing |
| Agent error | `✗` | Failed |
| Agent complete | `✓` | Finished |
| Skill loaded | `⬡` | Ready |
| Skill active | `◆` | Engaged |
| Tool file | `▤` | File read/write |
| Tool shell | `›` | Command execution |
| Progress | `▹` | In progress |
| Prompt | `❯` | User input |

### Output Block Template

```
┌─ [symbol] [title] ──[fill to width]─┐
│ [content]                            │
│ [footer: status · metadata]          │
└──────────────────────────────────────┘
```

All output elements follow this composable block pattern. Blocks nest, stack, and indent consistently.

---

## 10. WORKING STYLE

### Sub-Agent Orchestration

We use investigator → builder → reviewer chains for all work:
1. **Investigator**: Research, locate code, understand patterns
2. **Builder**: Implement changes (1-2 files at a time)
3. **Reviewer**: Validate diff, check for regressions

### Communication

- **Caveman mode**: Ultra-compressed communication for token efficiency. Technical accuracy preserved, fluff eliminated.
- **Parallel execution**: All independent operations run simultaneously. Never sequential when parallel is possible.
- **Zero-fluff output**: No preamble, no summary, no "here's what I did." Just results.
- **Production-grade enforcement**: No failing tests, no lint warnings, no clippy errors. Code must pass `cargo test`, `cargo clippy -- -D warnings`, `cargo fmt --check`.

### Quality Gates

Before any code is considered done:
1. `cargo fmt --all -- --check` — formatting clean
2. `cargo clippy --workspace -- -D warnings` — no lint warnings
3. `cargo test --workspace` — all tests pass
4. `cargo check --workspace --all-features` — compiles with all features

### Scope Management

- Strict milestone gates. Each phase must pass acceptance criteria before moving to next.
- Defer scope creep to v1.1. If it's not in the phase plan, it waits.
- Risk register tracked. High-risk items (ONNX compilation, Windows plugin loading, dynamic loading) get early attention.

---

## 11. KEY FILES TO KNOW

| File | Purpose |
|------|---------|
| `awakened/Cargo.toml` | Workspace root — all 27 crate members, shared dependencies, build profiles |
| `awakened/REVIEW_AND_PLAN.md` | Single source of truth for bugs, phases, architectural decisions |
| `awakened/DESIGN_SPEC.md` | Complete TUI design system — colors, symbols, layouts, block templates |
| `awakened/IMPLEMENTATION_PLAN.md` | Detailed 6-phase plan with task breakdowns, dependencies, acceptance criteria |
| `awakened/BENCHMARKS.md` | Performance benchmark specifications, CI integration, profiling guide |
| `ARCHITECTURE.md` | Technical architecture document with code examples for all major components |
| `BUGS_AND_PLAN.md` | Original bug report (superseded by REVIEW_AND_PLAN.md but still useful context) |

---

## 12. OPEN QUESTIONS (Decisions Needed)

1. **Local GGUF backend:** `blazen-llm-llamacpp` (Rust bindings to llama.cpp, feature-gated GPU backends) or `candle` (pure Rust, limited models)?
2. **Windows AMD GPU:** ROCm on Windows is limited. Fall back to DirectML/Vulkan via sysfs, or CPU only?
3. **Server/Client transport:** Unix sockets on Linux/macOS, named pipes on Windows. Use `tokio-util`'s `LocalSocket` abstraction or platform-specific?
4. **MCP SDK:** Official `rmcp` (newer) or `codive-mcp` (more mature)? Currently using `rmcp` 0.3.
5. **Self-dev on Windows:** `exec()` doesn't exist. Use spawn-new-kill-old pattern, or require WSL2?
6. **jemalloc:** Enable by default in release builds, or feature flag?

---

## 13. QUICK REFERENCE

### Build Commands

```bash
# Check all crates compile
cargo check --workspace --all-features

# Build release
cargo build --release

# Run TUI
cargo run --release --bin awakened -- tui

# Run server
cargo run --release --bin awakened -- server

# Run single turn
cargo run --release --bin awakened -- run "hello"

# Tests (currently zero)
cargo test --workspace

# Lint
cargo clippy --workspace -- -D warnings

# Format
cargo fmt --all -- --check
```

### Directory Layout

```
C:\Users\USER\Downloads\awakened-cli\
├── awakened/                    # Workspace root
│   └── crates/                  # All 27 crates
├── ARCHITECTURE.md
├── BUGS_AND_PLAN.md
├── docs/
├── src/
├── tests/
├── opencode.json
└── HERMES_BRIEFING.md           # This file
```

### Crate Naming Convention

All crates follow `awakened-*` prefix. Short, descriptive suffix. No abbreviations except well-known ones (LLM, MCP, TUI, CLI).

### Error Handling Convention

- Library crates: `thiserror` for typed error enums
- Binary crate: `anyhow` for context and chaining
- No `unwrap()` in library code
- No `panic!` except in tests and unreachable invariants

---

## 14. WHAT TO DO FIRST

If you're starting fresh:

1. **Read** `awakened/REVIEW_AND_PLAN.md` — it's the single source of truth
2. **Run** `cargo check --workspace --all-features` — see current compilation state
3. **Fix C2 first** — `awakened-plugins` compilation with `--all-features` (one-line fix)
4. **Fix C4** — remove `Cargo.lock` from `.gitignore`, commit it
5. **Then tackle C1** — the server write lock issue (architectural fix, highest impact)

Work through phases in order. Don't skip ahead. Each phase builds on the previous one.

---

*End of briefing. Questions? Read the source files listed in Section 11 before asking.*
