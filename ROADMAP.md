# AWAKENED CLI — Unified Roadmap & Execution Plan

> **Version:** 1.0  
> **Status:** Strategic overlay replacing all prior fragmented plans  
> **Replaces:** `IMPLEMENTATION_PLAN.md`, `REVIEW_AND_PLAN.md`, `AWAKENED_IMPROVEMENT_PLAN.md`, `BUGS_AND_PLAN.md`, `docs/plan.md`

---

## Executive Summary

AWAKENED is building **the fastest open agentic coding runtime**. The goal is to combine sub-100ms cold-start performance with Claude Code-level workflows, extensibility via MCP, and native multi-agent execution — all in a local-first, hardware-aware Rust architecture.

The project currently has **excellent architecture** (modular crates, good crate boundaries, extensive test coverage) but **immature runtime integration**. The core agent loop (prompt → stream → tool call → result → next turn → persist) is the single most important system to stabilize before any advanced feature (swarm, plugins, cron, notebook) becomes meaningful.

> **Strategic Rule:** Build the loop first. Then the tools. Then the UX. Then the ecosystem. Then the swarm.

---

## 1. What Actually Matters First

The project contains many advanced concepts already implemented as crates:

- `awakened-swarm` — Multi-agent coordination
- `awakened-notebook` — Jupyter-compatible notebook tools
- `awakened-cron` — Background job scheduling
- `awakened-plugins` — Plugin registry
- `awakened-review` — Security & style review tools
- `awakened-subagents` — Sub-agent spawning
- `awakened-mcp` — MCP server configuration
- `awakened-monitor` — Hardware & leak detection
- `awakened-plan` — Task planning with approval gates

But the **critical runtime systems** are still immature or missing:

| System | Status | Risk Level |
|---|---|---|
| Deterministic tool execution | Partial | Medium |
| Stable streaming from providers | Missing | **Critical** |
| Cancellation propagation | Missing | **Critical** |
| Token budgeting / prompt compaction | Missing | **Critical** |
| Context pruning | Partial (`awakened-compact`) | Medium |
| Retry semantics | Missing | High |
| Sandbox guarantees | Partial (`awakened-perms`) | Medium |
| Tool reconciliation / idempotency | Missing | High |
| Persistent session recovery | Missing | **Critical** |
| Provider failover | Missing | Medium |
| Async lock safety | Partial (C1 bug) | **Critical** |

Until these work reliably, adding more architectural surface area increases instability.

### Known Critical Bugs

1. **C1 — Server Lock Contention:** `RwLock<ServerInner>` is held during LLM calls, freezing the entire server.
2. **C2 — Plugin Compilation:** `awakened-plugins` fails to compile with `--all-features`.
3. **C3 — Data Loss:** `Runtime::shutdown()` is never called; sessions are lost on exit.
4. **C4 — Missing Cargo.lock:** `Cargo.lock` is in `.gitignore`, preventing reproducible builds.
5. **C5 — Session Ownership:** `SharedConfig` logic is unused / incorrect runtime session ownership.
6. **C6 — Atomicity:** `MemoryStore::append_memory` is not atomic under concurrent turns.

> **Note:** `cargo test` currently passes **498 tests** across all crates (one known flaky failure in `awakened-tasks::manager::tests::output_file_written`).

---

## 2. Core Product Identity

AWAKENED should **not** position itself as an "open-source Claude Code clone." That is too weak.

**The real positioning:**

> **"The fastest open agentic coding runtime."**

This gives the project a clear, defensible identity:

- Fast startup (<100ms cold start)
- Low memory (<28MB idle)
- Hardware acceleration awareness
- Local-first capability
- Multi-provider support
- Extensible runtime via MCP
- Multi-agent orchestration (swarm)
- Recoverable sessions
- Advanced tooling with safety metadata

---

## 3. Architecture Boundaries

The current crate direction is mostly correct. The next step is enforcing **strict responsibility boundaries**.

### 3.1 `awakened-core` — The Brain

**Owns:**
- Turn loop
- Tool-call loop
- Context assembly
- Retry logic
- Cancellation logic
- Token budgeting
- Message state
- Provider coordination
- Prompt compaction
- Session orchestration

**Must NOT own:**
- TUI rendering
- IPC / socket details
- Provider HTTP implementation
- Persistence implementation

### 3.2 `awakened-provider` — The Wire Layer

**Owns:**
- Anthropic integration
- OpenAI-compatible APIs
- Local inference adapters
- Streaming parsers
- Auth handling
- Rate limiting
- Provider registry
- Request normalization

**Design Principle:** This crate should stay thin and boring. The provider layer should never contain runtime intelligence.

### 3.3 `awakened-tools` — The Hands

**Owns:**
- Shell execution
- File editing
- File reading
- Search
- Patching
- Git integration
- Review helpers
- MCP bridge

**Critical Requirement:** Every tool must clearly define:
- Retry safety
- Cancellation behavior
- Side effects
- Permission level
- Timeout policy

### 3.4 `awakened-runtime` — The House

**Owns:**
- Sessions
- Checkpoints
- Persistence
- Background workers
- Memory
- Event bus
- Cancellation registry
- Task scheduling

**Design Goal:** This layer should survive crashes cleanly.

### 3.5 `awakened-tui` — The Face

**Owns:**
- TUI (`ratatui` + `crossterm`)
- Panels
- Rendering
- Input
- Status bars
- Diff viewers
- Session browser
- Notifications

**Performance Goal:** UI responsiveness must remain independent from provider latency. See `awakened/DESIGN_SPEC.md` for the full design system.

### 3.6 `awakened-daemon` — The Process Manager

**Owns:**
- Background server
- IPC (Unix sockets / named pipes)
- Socket management
- Client attachment
- Startup lifecycle
- Graceful shutdown
- Runtime sharing

**Strategic Importance:** This is where jcode-style memory efficiency comes from. A shared daemon + lightweight client attachment model.

---

## 4. What To Cut Temporarily

These are **not** bad ideas. They are simply **too early**.

### Defer These Features

| Feature | Crate | Rationale |
|---|---|---|
| Swarm mode | `awakened-swarm` | Multi-agent orchestration before single-agent loop works |
| Cron | `awakened-cron` | Background jobs before foreground loop works |
| Notebook | `awakened-notebook` | Jupyter integration before core editing works |
| Self-dev mode | `awakened-selfdev` | Not yet scaffolded; too meta |
| Plugin marketplace | `awakened-plugins` | Ecosystem before product exists |
| Large provider matrix | — | Focus on Anthropic + one local provider first |
| Advanced autonomous memory | `awakened-automem` | Semantic search before session persistence works |
| Nested skill hierarchies | `awakened-skills` | Complex skill loading before basic tools work |
| Auto-compaction everywhere | `awakened-compact` | Context compaction before streaming works |

### Keep These Features

| Feature | Crate | Why |
|---|---|---|
| One strong cloud provider | `awakened-provider` | Core requirement |
| One local model backend | `awakened-provider` | Local-first promise |
| MCP support | `awakened-mcp` | Ecosystem compatibility |
| Shell tools | `awakened-tools` | Core coding workflow |
| File tools | `awakened-tools` | Core coding workflow |
| Git tools | `awakened-git` | Core coding workflow |
| Session restore | `awakened-memory` | Recoverability promise |
| Checkpoints | `awakened-checkpoints` | Safety for destructive ops |
| Prompt compaction | `awakened-compact` | Token budget management |
| Stable TUI | `awakened-tui` | Primary interface |
| Permission system | `awakened-perms` | Safety gate |
| Task execution | `awakened-tasks` | Async tool execution |

---

## 5. Development Roadmap

### Phase 0 — Stabilization

**Goal:** Make the project trustworthy.

**Required Outcomes:**
- [x] Reproducible builds (fix C4: commit `Cargo.lock`)
- [x] Tests exist (498 tests currently passing)
- [ ] Shutdown persistence works (fix C3: wire `shutdown()`)
- [ ] Session restore works
- [ ] Async lock safety fixed (fix C1: never hold locks across LLM calls)
- [ ] Startup path stable
- [ ] CI builds pass consistently

**Definition of Done:** A clean clone builds and runs successfully on Linux, macOS, and Windows without undocumented steps.

**Known Issues to Fix:**
- `awakened-tasks::manager::tests::output_file_written` flaky failure
- `awakened-plugins` compilation with `--all-features`
- `Agent::info()` returns nil UUID
- `MemoryStore::append_memory` atomicity

### Phase 1 — Minimal Agent Loop

**Goal:** Make the core loop real.

**Required Systems:**
- Provider integration (Anthropic first, one local fallback)
- Streaming output
- Tool-call loop
- Message persistence
- Retry logic
- Cancellation

**Definition of Done:**

The following interaction works end-to-end:
1. User sends prompt
2. Model responds (streamed)
3. Tool executes
4. Tool result returns
5. Agent continues
6. Session persists

### Phase 2 — Developer Workflow

**Goal:** Become useful for coding.

**Required Features:**
- File tree scanning
- File reading
- Diff generation
- Patch application
- Git status / diff / log
- Search across repository
- Destructive action approval gates (`awakened-perms`)

**Definition of Done:** AWAKENED can:
- Inspect a repository
- Locate a bug
- Generate a patch
- Show the diff
- Apply changes safely

### Phase 3 — Extensibility

**Goal:** Match Claude Code ecosystem capabilities.

**Required Features:**
- MCP server loading
- `.claude/mcp.json` compatibility
- MCP lifecycle management
- Permission system integration
- Grouped tool registry
- Dynamic tool discovery

**Definition of Done:** Users can:
- Attach external tools
- Reuse Claude Code MCP configs
- Manage tools interactively
- Inspect permissions clearly

### Phase 4 — Performance Engineering

**Goal:** Become genuinely fast.

**Focus Areas:**
- Daemonized runtime (`awakened-daemon`)
- Lazy startup
- Incremental rendering
- Provider streaming optimization
- Shared provider pools
- Compact state snapshots
- Memory reduction

**Required Benchmarks:**

| Metric | Target | Measured By |
|---|---|---|
| Cold start | <100ms | `cargo bench -- startup` |
| Idle memory | <28MB | `cargo bench -- memory` |
| Per-session memory | <10MB | `cargo bench -- memory` |
| TUI frame render | <1ms | `cargo bench -- tui` |
| First-token latency | <2s | Integration test |
| Tool latency | <500ms | Integration test |
| Turn completion | <5s | Integration test |

See `BENCHMARKS.md` for full benchmark infrastructure details.

### Phase 5 — Advanced Agent Systems

**Goal:** Surpass existing coding agents.

**Required Features:**
- Sub-agents (`awakened-subagents`)
- Task delegation
- Parallel tool execution
- Conflict detection (`awakened-swarm`)
- Review agents (`awakened-review`)
- Memory-assisted retrieval (`awakened-automem`)
- Repository planning (`awakened-plan`)

**Important Constraint:** All advanced orchestration must remain optional. The lightweight runtime should still exist.

---

## 6. Engineering Rules

These are non-negotiable. Every PR must satisfy all applicable rules.

### Rule 1 — Never Hold Locks Across Network Calls

All provider calls must happen outside write-critical sections. Blocking the runtime during network operations destroys concurrency.

### Rule 2 — Every Tool Needs Safety Metadata

Every tool should define:
- Timeout policy
- Retry safety
- Side effects
- Rollback possibility
- Approval requirements

### Rule 3 — Every Operation Needs Cancellation

Users must always be able to:
- Abort streaming
- Stop tools
- Cancel tasks
- Interrupt sub-agents

Without corrupting runtime state.

### Rule 4 — Sessions Must Be Recoverable

Crashes should not destroy work. The runtime should restore:
- Messages
- Checkpoints
- Pending tasks
- Tool history
- Session metadata

### Rule 5 — Expensive Features Must Be Optional

Users should be able to run:
- Minimal runtime
- Local-only mode
- Cloud-only mode
- No-memory mode
- No-subagent mode

Without carrying unnecessary overhead.

---

## 7. Performance Stack

| Layer | Technology | Notes |
|---|---|---|
| Runtime | Tokio | async streaming, bounded channels, cancellation tokens |
| Allocator | jemalloc | On supported targets; profile with `heaptrack` / `dhat` |
| Rendering | ratatui + crossterm | Dirty-rect rendering, incremental updates |
| Persistence | SQLite + append-only logs | Atomic writes, compact snapshots |
| Monitoring | sysinfo | Lightweight polling, cached metrics |
| Benchmarking | Criterion.rs | Statistical micro-benchmarks, regression CI |

See `BENCHMARKS.md` for detailed benchmark categories, execution commands, and profiling techniques.

---

## 8. How to Win Against Claude Code

Claude Code wins because of:
- UX polish
- Workflows
- MCP ecosystem
- Reliability

AWAKENED can win through:
- Lower latency
- Lower memory
- Open architecture
- Local-first execution
- Hardware acceleration
- Multi-provider support
- Modular runtime
- Multi-agent orchestration

**Do NOT compete by copying. Compete by specializing.**

---

## 9. Recommended Milestones

| Milestone | Description | Phase |
|---|---|---|
| **A** | One shell task executes successfully | Phase 1 |
| **B** | Inspect files → create patch → show diff → apply safely | Phase 2 |
| **C** | Sessions survive restart | Phase 1–2 |
| **D** | MCP servers load successfully | Phase 3 |
| **E** | Sub-agents execute isolated tasks | Phase 5 |
| **F** | Runtime feels instant and stable | Phase 4 |

### What a Strong v0.1 Release Looks Like

A user should be able to say:

> "Open this repo. Find the bug. Patch it. Show me the diff. Apply it. Save the session. Continue tomorrow."

If AWAKENED does that smoothly, the rest of the roadmap becomes worth building.

---

## 10. Research & References

See `RESEARCH_SOURCE.md` for:
- Curated crate recommendations per subsystem
- Competitive analysis (Goose, Codex, Aider, OpenHands)
- Lessons & pitfalls from existing agent frameworks
- Code patterns to adopt (Provider Trait, Permission Modes, Repo Map)

---

## 11. Document Map

| Document | Purpose | Status |
|---|---|---|
| `ROADMAP.md` | This file — master strategic plan | **Active** |
| `ARCHITECTURE.md` | Technical blueprint, crate responsibilities | Active |
| `awakened/DESIGN_SPEC.md` | TUI design system, colors, symbols, layout | Active |
| `awakened/BENCHMARKS.md` | Performance targets, benchmark infrastructure | Active |
| `awakened/RESEARCH_SOURCE.md` | Crate references, competitive analysis | Active |
| `SETUP.md` | Development environment setup | See below |
| `INSTALL.md` | Binary installation instructions | See below |
| `GUIDE.md` | User guide for CLI operation | See below |

---

*End of Roadmap. For execution details per phase, see linked subsystem docs and crate READMEs.*
