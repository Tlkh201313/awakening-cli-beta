# REVIEW_AND_PLAN — awakened-cli

> Generated: 2026-05-16 | Status: Phase 0 → Phase 8 | Risk Level: HIGH → MANAGED
> Single source of truth — replaces BUGS_AND_PLAN.md and all prior reviews

---

## 0. BENCHMARK TARGETS (Surpass jcode)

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

---

## 1. CRITICAL BUGS — Will Sink Your Boat

### C1: Server Write Lock Blocks ALL Requests During LLM Call
**File:** `crates/awakened-server/src/handlers.rs:92-115`

```rust
let mut inner = state.write().await;  // ← WRITE LOCK ACQUIRED
let response = inner.runtime.run_turn(&req.prompt).await  // ← LLM CALL (seconds)
```

The `RwLock<ServerInner>` write lock is held for the **entire duration** of `run_turn()`. Every other request blocks until the LLM responds. One slow request = total server freeze.

**Fix:** Extract `Runtime` as `Arc<Runtime>` in `ServerInner`, clone before turn, release lock, re-acquire only to update session.

---

### C2: `awakened-plugins` Doesn't Compile with `--all-features`
**File:** `crates/awakened-plugins/src/registry.rs:157-158`

`anyhow::Context` trait not in scope. `error[E0599]`. The `dynamic` feature gate is a broken promise.

**Fix:** Add `use anyhow::Context;` at top of `registry.rs`.

---

### C3: `Runtime::shutdown()` Is Never Called — Sessions Lost on Exit
**File:** `crates/awakened-core/src/runtime.rs:299-315`

`shutdown()` saves session/memory to disk. **Nothing calls it.** `Drop` impl only logs — can't do async I/O. Ctrl+C = all data lost.

**Fix:** Wire `shutdown()` into TUI cleanup + server graceful shutdown via `tokio::signal::ctrl_c()`.

---

### C4: `Cargo.lock` Is Gitignored — Unreproducible Builds
**File:** `awakened/.gitignore`

Binary crate MUST commit `Cargo.lock`. MSRV 1.75 vs toolchain 1.95 = different resolution per machine.

**Fix:** Remove `Cargo.lock` from `.gitignore`, commit it.

---

### C5: Runtime Ownership Model — Session Always None
**File:** `crates/awakened-core/src/runtime.rs`

`run_turn(&self)` takes immutable ref but `new_session(&mut self)` needs mutable. After `Runtime::new()`, runtime moves into Arc for Server/Tui. `new_session()` can NEVER be called. `current_session` stays `None` forever → `run_turn()` stores nothing to memory.

**Fix:** Split session management from runtime. Use `Arc<RwLock<Option<Uuid>>>` for session state, or redesign with session-first initialization.

---

## 2. MAJOR ISSUES — Correctness & Quality

### M1: `Agent::info()` Returns `Uuid::nil()` by Default
**File:** `crates/awakened-agents/src/agent.rs:53-61`

Every call returns `00000000-0000-0000-0000-000000000000`. Agent identity unstable.

**Fix:** Store `id: Uuid` field on agent, set once at registration.

---

### M2: `run_turn` Handler Does Redundant Session Lookup
**File:** `crates/awakened-server/src/handlers.rs:97, 108`

Finds sessions at line 97, searches again at line 108. Dead code masking real errors.

**Fix:** Keep mutable reference from first lookup.

---

### M3: `TurnMessage::role` Is `String` — No Type Safety
**File:** `crates/awakened-core/src/turn.rs:23-25`

Nothing prevents `"usr"`, `"assistnt"`, `"hacker"`. LLM providers expect exactly `"user"`, `"assistant"`, `"system"`.

**Fix:** `pub enum MessageRole { User, Assistant, System }`.

---

### M4: TUI Input Doesn't Handle Paste or IME
**File:** `crates/awakened-tui/src/tui.rs:217-220`

Only single char key events. Paste (Ctrl+V), IME (CJK), multi-byte dropped/garbled.

**Fix:** Handle `Event::Paste(String)` from crossterm. Enhanced keyboard mode for IME.

---

### M5: `MemoryStore::append_memory` Is Not Atomic
**File:** `crates/awakened-memory/src/store.rs:100-104`

Read-modify-write without atomicity. Concurrent turns = one write overwrites other.

**Fix:** File-per-entry append strategy, or mutex at higher level. Migrate to SQLite (Phase 4).

---

### M6: `awakened_core` Tight Coupling to Config + Memory
**File:** `crates/awakened-core/Cargo.toml`

Core depends on config + memory crates. Can't test turn loop in isolation.

**Fix:** Define traits for `ConfigProvider` and `MemoryStore` in core, inject implementations.

---

### M7: `poll_crossterm_event` Spawns New Blocking Task Every 50ms
**File:** `crates/awakened-tui/src/tui.rs:22-30`

Every frame spawns `spawn_blocking`. Floods blocking thread pool (limit 512).

**Fix:** Dedicated input task with `tokio::select!`, or `crossterm::event::EventStream`.

---

### M8: `SharedConfig` with `ArcSwap` Defined but Never Used
**File:** `crates/awakened-config/src/lib.rs:49-67`

Hot-reload infrastructure built but `Runtime` takes `Arc<Config>` directly. Dead code.

**Fix:** Wire into `Runtime` or remove until needed.

---

## 3. MINOR ISSUES — Maintainability

| ID | Issue | File | Fix |
|----|-------|------|-----|
| m1 | Zero tests across all 10 crates | All | Add `#[cfg(test)]` modules, target 80%+ coverage |
| m2 | Theme constants in `widgets.rs` never used | `crates/awakened-tui/src/widgets.rs:12-20` | Use design spec colors or remove |
| m3 | `awakened_plugins` crate has no consumers | Workspace | Wire into runtime or remove |
| m4 | `async_trait` macro used — native async traits available | All crates | Migrate to Rust 1.75+ native `async fn` in traits |
| m5 | `thiserror` 1.0 — version 2.0 exists | Cargo.toml | Upgrade to 2.0 |
| m6 | `execute_turn` ignores `tool_calls` parameter | `crates/awakened-core/src/runtime.rs:261-273` | Implement tool-call → execute → replay loop |
| m7 | `SkillContext` is not `Send` | `crates/awakened-skills/src/skill.rs:17-21` | Make `Send` for async thread boundaries |
| m8 | Clippy: `sort_by` → `sort_by_key` | `crates/awakened-memory/src/store.rs:73` | Use `sort_by_key` |

---

## 4. POSITIVE OBSERVATIONS

- **Clean crate boundaries.** Single responsibility per crate. Dependency graph mostly acyclic.
- **Panic-safe TUI terminal restore.** Panic hook correctly restores raw mode — often forgotten.
- **Good error type design.** `thiserror` enums with descriptive variants across all crates.
- **Builder pattern on data types.** `TurnRequest::with_context()`, `MemoryEntry::with_importance()` — ergonomic API.
- **Comprehensive design documentation.** `DESIGN_SPEC.md`, `IMPLEMENTATION_PLAN.md`, `ARCHITECTURE.md`, `BENCHMARKS.md`.
- **Release profile optimization.** `lto = "fat"`, `opt-level = "z"`, `strip = "debuginfo"`, `panic = "abort"`.

---

## 5. ARCHITECTURAL DECISIONS (Locked)

| Decision | Choice | Rationale |
|----------|--------|-----------|
| Architecture | Shared server daemon + lightweight TUI clients | jcode pattern — one daemon, many thin clients via Unix socket |
| LLM Providers | 75+ registered at once, debug individually later | OpenCode pattern — single `OpenAiCompatibleProvider` serves 40+ via base URLs |
| Native Adapters | Anthropic, Bedrock, Vertex, Local GGUF | Different API formats need native implementations |
| Tool Execution | Subprocess isolation | Security over raw speed. Tools run as child processes. |
| Memory Backend | SQLite (Phase 4) | Atomic writes, indexed queries, ACID guarantees. |
| MCP SDK | Official `rmcp` | Model Context Protocol Rust SDK, v0.16+ |
| Hardware Detection | `sysinfo` + `nvml-wrapper` cascade | Fast, cross-platform, graceful fallback |
| Memory Allocator | jemalloc (release, optional) | Reduces fragmentation for long-running server |
| Security | Unix socket `0600` + cookie auth + rate limiting | Prevent localhost hijacking |
| Swarm | File registry + message bus + plan management | Multi-agent collaboration with conflict detection |
| Self-Dev | Hot reload via `exec()` (Unix) / spawn-kill (Windows) | Agent modifies, builds, reloads itself |
| UI Rendering | Dirty-rect, 2,000+ FPS target | Surpass jcode's 1,400 FPS |
| Subagents | Specialized roles (Planner, Reader, Reasoner, Executor, Reviewer) | Context injection, completion reports, resource budgets |
| Error Model | `thiserror` for library, `anyhow` for binary | Standard Rust pattern |
| Config Hot-Reload | `ArcSwap` (already in place) | Lock-free reads, atomic swaps |
| Target Platforms | Windows + Linux + macOS | Cross-platform from start |

---

## 6. COMPLETE PROVIDER REGISTRY (75+)

### OpenAI-Compatible (40+ providers via single adapter)

| # | Provider ID | Display Name | Default Base URL |
|---|------------|-------------|-----------------|
| 1 | `openai` | OpenAI | `https://api.openai.com/v1` |
| 2 | `google` | Google (Gemini) | `https://generativelanguage.googleapis.com/v1beta/openai` |
| 3 | `groq` | Groq | `https://api.groq.com/openai/v1` |
| 4 | `openrouter` | OpenRouter | `https://openrouter.ai/api/v1` |
| 5 | `deepseek` | DeepSeek | `https://api.deepseek.com/v1` |
| 6 | `xai` | xAI (Grok) | `https://api.x.ai/v1` |
| 7 | `mistral` | Mistral | `https://api.mistral.ai/v1` |
| 8 | `together` | Together AI | `https://api.together.xyz/v1` |
| 9 | `fireworks` | Fireworks AI | `https://api.fireworks.ai/inference/v1` |
| 10 | `cerebras` | Cerebras | `https://api.cerebras.ai/v1` |
| 11 | `deepinfra` | Deep Infra | `https://api.deepinfra.com/v1/openai` |
| 12 | `baseten` | Baseten | `https://app.baseten.co` |
| 13 | `huggingface` | Hugging Face | `https://api-inference.huggingface.co` |
| 14 | `moonshot` | Moonshot AI | `https://api.moonshot.cn/v1` |
| 15 | `minimax` | MiniMax | `https://api.minimax.chat/v1` |
| 16 | `zai` | Z.AI (GLM) | `https://open.bigmodel.cn/api/paas/v4` |
| 17 | `venice` | Venice AI | `https://api.venice.ai/api/v1` |
| 18 | `302ai` | 302.AI | `https://api.302.ai/v1` |
| 19 | `nebius` | Nebius | `https://api.studio.nebius.ai/v1` |
| 20 | `ionet` | IO.NET | `https://cloud.ionet.com/v1` |
| 21 | `cortecs` | Cortecs | `https://api.cortecs.ai/v1` |
| 22 | `scaleway` | Scaleway | `https://api.scaleway.ai/v1` |
| 23 | `ovhcloud` | OVHcloud AI | `https://api.ovhcloud.ai/v1` |
| 24 | `stackit` | STACKIT | `https://api.stackit.cloud/v1` |
| 25 | `nvidia` | NVIDIA NIM | `https://integrate.api.nvidia.com/v1` |
| 26 | `azure` | Azure OpenAI | User-defined |
| 27 | `azure_cognitive` | Azure Cognitive | User-defined |
| 28 | `sap` | SAP AI Core | User-defined |
| 29 | `github_copilot` | GitHub Copilot | `https://api.githubcopilot.com` |
| 30 | `gitlab_duo` | GitLab Duo | `https://api.duo.gitlab.com` |
| 31 | `cloudflare` | Cloudflare AI Gateway | User-defined |
| 32 | `cloudflare_workers` | Cloudflare Workers AI | `https://api.cloudflare.com/client/v4/accounts` |
| 33 | `helicone` | Helicone | `https://oai.helicone.ai/v1` |
| 34 | `vercel` | Vercel AI Gateway | User-defined |
| 35 | `llmgateway` | LLM Gateway | User-defined |
| 36 | `zenmux` | ZenMux | User-defined |
| 37 | `digitalocean` | DigitalOcean | `https://api.digitalocean.com/v1/ai` |
| 38 | `frogbot` | FrogBot | User-defined |
| 39 | `atomic_chat` | Atomic Chat | User-defined |
| 40 | `opencode_zen` | OpenCode Zen | `https://zen.opencode.ai/v1` |
| 41 | `opencode_go` | OpenCode Go | `https://go.opencode.ai/v1` |
| 42 | `ollama` | Ollama (local) | `http://localhost:11434/v1` |
| 43 | `ollama_cloud` | Ollama Cloud | `https://ollama.com/api` |
| 44 | `lmstudio` | LM Studio (local) | `http://localhost:1234/v1` |
| 45 | `llamacpp` | llama.cpp (local) | `http://localhost:8080/v1` |

### Native Adapters

| # | Provider ID | Display Name | SDK/Protocol |
|---|------------|-------------|-------------|
| 46 | `anthropic` | Anthropic | Native (`/v1/messages`) |
| 47 | `bedrock` | Amazon Bedrock | AWS SDK (`invoke_model`) |
| 48 | `vertexai` | Google Vertex AI | Google SDK |
| 49 | `local_gguf` | Local GGUF (embedded) | In-process (llama.cpp/candle) |

---

## 7. NEW CRATE DEFINITIONS

| Crate | Purpose | Key Dependencies |
|-------|---------|-----------------|
| `awakened-monitor` | Hardware detection, resource monitoring, safety limits, leak guard, jemalloc | `sysinfo`, `num_cpus`, `nvml-wrapper` (opt), `tikv-jemallocator` (opt) |
| `awakened-provider` | 75+ LLM provider registry, OpenAI-compatible adapter, native adapters | `reqwest`, `serde`, `serde_json`, `async-trait` |
| `awakened-swarm` | Multi-agent coordination, conflict detection, messaging, plan management | `uuid`, `serde`, `tokio` |
| `awakened-mcp` | MCP client via `rmcp`, tool proxy, config loading | `rmcp`, `serde_json` |
| `awakened-selfdev` | Self-dev mode, hot reload, canary deploy, auto-rollback | `tokio`, `serde` |

---

## 8. IMPLEMENTATION PHASES (8 Phases)

### Phase 1: Critical Fixes + New Crates Scaffold (Week 1)
**Priority:** CRITICAL — Do First

- [ ] **C1:** Fix server write lock → per-session locks, clone before turn
- [ ] **C2:** Fix plugins compilation → add `use anyhow::Context;`
- [ ] **C3:** Wire `shutdown()` into TUI cleanup + server graceful shutdown
- [ ] **C4:** Remove `Cargo.lock` from `.gitignore`, commit it
- [ ] **C5:** Fix runtime session ownership → `Arc<RwLock<Session>>`
- [ ] **M2:** Remove redundant session lookup in handlers
- [ ] **M7:** Replace `spawn_blocking` per frame with dedicated input task
- [ ] **M8:** Wire `SharedConfig` into `Runtime` or remove dead code
- [ ] **Scaffold:** `awakened-monitor` crate (hardware + resource + safety + leak guard)
- [ ] **Scaffold:** `awakened-provider` crate (provider registry + OpenAI-compatible adapter)
- [ ] **Scaffold:** `awakened-swarm` crate (swarm manager + file registry + message bus)
- [ ] **Scaffold:** `awakened-mcp` crate (MCP client via `rmcp`)
- [ ] **Scaffold:** `awakened-selfdev` crate (hot reload + canary deploy)
- [ ] Add `reqwest` dependency for HTTP client
- [ ] Add `rusqlite` dependency for SQLite backend (Phase 4 prep)

### Phase 2: All 75+ Providers Registered + Localhost Security (Week 2)
**Priority:** HIGH

- [ ] Register ALL 49 provider definitions in `ProviderRegistry`
- [ ] Implement `OpenAiCompatibleProvider` (serves 40+ providers via base URLs)
- [ ] Implement `AnthropicProvider` (native `/v1/messages` format)
- [ ] Implement `BedrockProvider` (AWS SDK `invoke_model`)
- [ ] Implement `VertexProvider` (Google SDK)
- [ ] Implement `LocalGgufProvider` (embedded llama.cpp or candle)
- [ ] Provider config: API keys from env, base URLs, model selection
- [ ] Streaming support via async streams
- [ ] Error types: `RateLimit`, `InvalidKey`, `ModelNotFound`, `Timeout`
- [ ] **Security:** Unix socket `0600` permissions
- [ ] **Security:** Cookie-based auth (32-byte random hex, written to `$TMPDIR`)
- [ ] **Security:** `SO_EXCLUSIVEADDRUSE` / no `SO_REUSEPORT`
- [ ] **Security:** Origin validation for HTTP endpoints
- [ ] **Security:** Rate limiting middleware (concurrency + body size limits)
- [ ] Wire provider selection into `Runtime`
- [ ] Unit tests with mock HTTP responses

### Phase 3: Hardware Detection + Safety + Benchmark Targets (Week 2-3)
**Priority:** HIGH

- [ ] `HardwareProfile::detect()` — CPU, RAM, GPU cascade, <5ms startup
- [ ] GPU detection: NVML → nvidia-smi → sysfs → Metal → WMI
- [ ] `ResourceMonitor` — cached snapshots, <0.2% CPU at idle
- [ ] `SafetyLimits` — auto-throttle, backoff, critical/warning/safe states
- [ ] `LeakGuard` — memory growth rate tracking, hard limit enforcement
- [ ] jemalloc integration (release builds, feature-gated)
- [ ] TUI monitor panel (press M to toggle)
- [ ] **Benchmark:** Measure idle memory, startup time, frame render time
- [ ] **Target:** Idle <20 MB, CPU idle <0.2%

### Phase 4: Server/Client Architecture (jcode Pattern) (Week 3)
**Priority:** HIGH

- [ ] Shared server daemon (Unix socket on Linux/macOS, named pipes on Windows)
- [ ] Lightweight TUI clients (~15 MB each)
- [ ] Client reconnect loop (exponential backoff: 1s, 2s, 4s... max 30s)
- [ ] Hot reload via `exec()` (Unix) / spawn-kill (Windows)
- [ ] Session persistence on disk
- [ ] **M5:** Migrate memory store to SQLite (atomic writes, FTS5, indexed queries)
- [ ] **M6:** Decouple `awakened_core` from config/memory via traits
- [ ] **Benchmark:** 10 sessions <90 MB total
- [ ] **Target:** Server <30 MB, active session <40 MB, extra per session <7 MB

### Phase 5: Swarm + MCP + Subagents (Week 3-4)
**Priority:** MEDIUM

- [ ] `SwarmManager` — multi-agent coordination, plan management
- [ ] `FileRegistry` — conflict detection (who read/edited which file)
- [ ] `MessageBus` — inter-agent messaging (DM, repo broadcast, global broadcast)
- [ ] `McpManager` — load MCP servers from `~/.awakened/mcp.json` + `.awakened/mcp.json` + `.claude/mcp.json`
- [ ] MCP tool proxy — register MCP tools as awakened `Tool` implementations
- [ ] `SubAgentSpawner` — context injection, completion reports, resource budgets
- [ ] Specialized subagent roles: Planner, Reader, Reasoner, Executor, Reviewer
- [ ] Server tracks subagent state (idle, running, blocked, completed, crashed)
- [ ] **Benchmark:** 5 concurrent agents on 8GB laptop

### Phase 6: TUI Polish + Self-Dev (Week 4)
**Priority:** MEDIUM

- [ ] **M1:** `tui-textarea` for cursor navigation, paste, IME support
- [ ] **M3:** `TurnMessage::role` → `MessageRole` enum
- [ ] **M4:** Handle `Event::Paste(String)`, enhanced keyboard mode
- [ ] Command history (Up/Down arrows), Ctrl+R reverse search, Shift+Enter multi-line
- [ ] Dirty-rect rendering (2,000+ FPS target)
- [ ] Two-column layout + responsive breakpoints (wide >120, medium 80-120, narrow <80)
- [ ] Streaming output display (token-by-token, animated cursor)
- [ ] Monitor overlay (press M): CPU/RAM/GPU gauges
- [ ] Swarm status panel (when in swarm mode)
- [ ] MCP server status indicator
- [ ] Fix status bar colors to design spec (`#FF8C42`)
- [ ] `SelfDevManager` — build, test, hot-reload, canary deploy, auto-rollback
- [ ] **Benchmark:** Time to first frame <10ms, time to first input <35ms

### Phase 7: Core Runtime Fixes + Server Hardening (Week 4-5)
**Priority:** MEDIUM

- [ ] **M1:** Fix `Agent::info()` — store `id: Uuid` at registration
- [ ] **m6:** Implement tool-call → execute → replay loop in `execute_turn`
- [ ] **m7:** Make `SkillContext` `Send`
- [ ] **m8:** Clippy fixes (`sort_by` → `sort_by_key`)
- [ ] ErrorResponse struct with JSON body on all error responses
- [ ] Input validation middleware (reject empty/oversized inputs)
- [ ] API key authentication middleware (Bearer token)
- [ ] Graceful shutdown with `tokio::signal` + axum `with_graceful_shutdown()`
- [ ] Streaming SSE responses for turn output
- [ ] WebSocket support for real-time TUI-server sync
- [ ] CORS configuration
- [ ] Integration tests for all server endpoints

### Phase 8: Testing + CI + Release (Week 5-8)
**Priority:** HIGH

- [ ] Unit tests: 80%+ coverage per crate
- [ ] Integration tests: server endpoints, tool execution, memory ops
- [ ] Mock LLM provider for integration tests
- [ ] In-memory `MemoryStore` for tests
- [ ] CLI tests with `assert_cmd`
- [ ] Swarm integration tests (conflict detection, messaging)
- [ ] CI pipeline: `cargo check`, `clippy`, `test`, `fmt`
- [ ] Security: audit dependencies, validate tool sandbox
- [ ] Performance: benchmark turn latency, memory throughput
- [ ] Documentation: rustdoc for all public APIs
- [ ] Release: cross-platform binaries, `cargo publish`
- [ ] Checkpoint tags for each phase

---

## 9. CHECKPOINT STRATEGY

Git tags at each phase completion:
- `checkpoint-phase-0` — Current state (scaffold)
- `checkpoint-phase-1` — Critical fixes + new crates scaffolded
- `checkpoint-phase-2` — 75+ providers registered + localhost security
- `checkpoint-phase-3` — Hardware detection + safety limits + benchmarks measured
- `checkpoint-phase-4` — Server/client architecture + SQLite memory
- `checkpoint-phase-5` — Swarm + MCP + subagents functional
- `checkpoint-phase-6` — TUI polished + self-dev mode
- `checkpoint-phase-7` — Core fixes + server hardened
- `checkpoint-phase-8` — Tests + CI + release ready

Rollback: `git checkout checkpoint-phase-N`

---

## 10. BENCHMARK TRACKING

| Metric | jcode | AWAKENED Target | Phase to Measure |
|--------|-------|-----------------|------------------|
| Idle client memory | ~28 MB | <20 MB | Phase 3 |
| Server memory | ~40 MB | <30 MB | Phase 4 |
| Active session | ~50-65 MB | <40 MB | Phase 4 |
| Frame render time | 0.67 ms | <0.5 ms | Phase 6 |
| Time to first frame | 14.0 ms | <10 ms | Phase 6 |
| Time to first input | 48.7 ms | <35 ms | Phase 6 |
| Extra memory per session | ~9.9 MB | <7 MB | Phase 4 |
| CPU at idle | ~0.3% | <0.2% | Phase 3 |
| 10 sessions total | ~117 MB | <90 MB | Phase 4 |
| 5 agents on 8GB | Supported | Supported + faster | Phase 5 |

---

## 11. CURRENT STATUS

| Metric | Before | Target |
|--------|--------|--------|
| Crates | 10 | 15 (+monitor, +provider, +swarm, +mcp, +selfdev) |
| Source Files | 32 | ~120 |
| Tests | 0 | 200+ |
| LLM Integration | 0% | 100% (75+ providers) |
| Tools Implemented | 0 | 3+ core + MCP proxy |
| Memory Backend | JSON files | SQLite |
| Test Coverage | 0% | 80%+ |
| Compilation | Passes | Passes + CI |
| Overall Progress | Phase 0 (0%) | Phase 8 (100%) |

---

## 12. OPEN QUESTIONS

1. **Local GGUF backend:** `blazen-llm-llamacpp` (Rust bindings to llama.cpp, feature-gated CUDA/Metal/Vulkan/ROCm) or `candle` (pure Rust, limited models)?
2. **Windows AMD GPU:** ROCm on Windows is limited. Should Windows AMD users fall back to DirectML/Vulkan via sysfs, or CPU only?
3. **Server/Client transport:** jcode uses Unix sockets (Linux/macOS). Windows uses named pipes. Should we use `tokio-util`'s `LocalSocket` abstraction, or platform-specific implementations?
4. **MCP SDK:** Use official `rmcp` (modelcontextprotocol/rust-sdk) or `codive-mcp`? rmcp is official but newer. codive-mcp is more mature.
5. **Self-dev on Windows:** `exec()` doesn't exist on Windows. Should we use spawn-new-kill-old pattern, or require WSL2 for self-dev mode?
6. **jemalloc:** jcode uses it optionally. Should we enable by default in release builds, or make it a feature flag?
