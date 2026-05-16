# AWAKENED CLI — Honest Review & Improvement Plan

> Reviewed by Claude · Repo: `Tlkh201313/awakening-cli-beta`  
> Date: 2026-05-15  
> Goal: Combine jcode's speed with Claude Code's feature depth

---

## 🧑‍⚖️ Honest Judgment: Where You Stand

Let me be real with you before the plan.

**The good news:** Your *vision* is excellent. Combining jcode's hardware-aware, sub-100ms Rust speed with Claude Code-style MCPs/plugins/skills/agents is genuinely the right thing to build. Your architecture doc (`ARCHITECTURE.md`) is impressive — it shows you understand the domain deeply. The crate boundaries are clean, the release profile is properly tuned (LTO, opt-level z, strip), and you already have the right crate lineup.

**The hard truth:** Right now, **Awakened is a design document, not a product.** The repo has:
- Zero tests across all 10 crates
- Zero actual LLM integration (the turn loop doesn't call any API)
- A critical write-lock bug that would freeze the server on every request
- `Cargo.lock` gitignored (unreproducible builds)
- The plugins crate doesn't compile with `--all-features`
- `shutdown()` is never called — all session data is lost on exit

You've done the hardest intellectual work (architecture, design, research). But the gap between "well-designed skeleton" and "usable CLI" is where most ambitious Rust projects die. The plan below is specifically structured to close that gap without losing your performance ambitions.

---

## 🔥 Phase 0: Make It Not Broken (Week 1)

These are blockers. Nothing else matters until these are fixed.

### 0.1 — Commit `Cargo.lock`

Remove `Cargo.lock` from `.gitignore`. Commit it. Binary crates must lock their dependencies. Every machine resolving differently against MSRV 1.75 vs toolchain 1.95 is a hidden time bomb.

```bash
# Fix immediately
echo "!Cargo.lock" >> awakened/.gitignore
cd awakened && git add Cargo.lock && git commit -m "fix: commit Cargo.lock for reproducible builds"
```

### 0.2 — Fix the Write Lock Bug (C1)

**File:** `awakened-server/src/handlers.rs`

The `RwLock<ServerInner>` write lock is held for the entire duration of `run_turn()`, which makes an LLM API call that takes 1–10+ seconds. Every request serializes. One user = total server freeze for all other users.

**Fix pattern:**
```rust
// WRONG — holds write lock across LLM call
let mut inner = state.write().await;
let response = inner.runtime.run_turn(&req.prompt).await; // seconds pass here

// RIGHT — clone what you need, release lock, re-acquire only to commit
let runtime = {
    let inner = state.read().await;
    inner.runtime.clone() // Arc<Runtime>, cheap clone
};
let response = runtime.run_turn(&req.prompt).await; // lock released
{
    let mut inner = state.write().await;
    inner.sessions.update(session_id, &response); // fast, short lock
}
```

### 0.3 — Fix Plugin Compilation (C2)

**File:** `awakened-plugins/src/registry.rs` line 157–158

Add `use anyhow::Context;` at the top of the file. One line. Not doing this means `cargo build --all-features` fails, which will confuse every contributor.

### 0.4 — Wire `shutdown()` (C3)

**File:** `awakened-core/src/runtime.rs`

`shutdown()` saves sessions and memory to disk. Nothing calls it. Ctrl+C = all data lost.

```rust
// In TUI main loop + server graceful shutdown:
let ctrl_c = tokio::signal::ctrl_c();
tokio::select! {
    _ = ctrl_c => {
        tracing::info!("Shutting down...");
        runtime.shutdown().await.expect("Failed to save state");
    }
    result = run_tui() => result?,
}
```

### 0.5 — Fix Agent ID Stability (M1)

**File:** `awakened-agents/src/agent.rs`

`info()` returns `Uuid::nil()` by default. Store the UUID on construction, return it consistently.

---

## ⚡ Phase 1: Make It Actually Work (Weeks 1–2)

You can't benchmark or demo something that doesn't connect to an LLM. This is the most important phase.

### 1.1 — Real LLM Integration (Highest Priority)

Your turn loop is a shell with no network call. Everything else is moot until this works.

Start with **one provider** (Anthropic is the obvious choice given your context), get end-to-end working, then expand.

```toml
# awakened-provider/Cargo.toml — start simple
[dependencies]
reqwest = { version = "0.12", features = ["json", "stream"] }
serde_json = "1"
tokio = { version = "1", features = ["full"] }
futures = "0.3"   # for streaming
```

```rust
// awakened-provider/src/anthropic.rs — minimal working version
pub struct AnthropicProvider {
    client: reqwest::Client,
    api_key: String,
    model: String,
}

impl AnthropicProvider {
    pub async fn chat_stream(
        &self,
        messages: &[Message],
        tools: &[ToolDefinition],
    ) -> Result<impl Stream<Item = Result<String>>> {
        let response = self.client
            .post("https://api.anthropic.com/v1/messages")
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", "2023-06-01")
            .json(&serde_json::json!({
                "model": self.model,
                "max_tokens": 8096,
                "stream": true,
                "messages": messages,
                "tools": tools,
            }))
            .send()
            .await?;

        Ok(stream_sse(response))
    }
}
```

Do **not** try to register all 75 providers at once. Get Anthropic working end-to-end first. Then OpenAI (same wire format, different URL). Then the rest.

### 1.2 — Tool-Call Loop

Right now `_tool_calls` is ignored in `execute_turn`. The agentic loop doesn't exist. This is what separates a chatbot from a coding agent.

```rust
pub async fn run_turn(&mut self, input: UserInput) -> Result<TurnResult> {
    let mut messages = self.session.messages.clone();
    messages.push(Message::user(input.text.clone()));

    loop {
        let response = self.provider.chat_stream(&messages, &self.tool_definitions()).await?;
        let (text, tool_calls) = self.collect_streaming_response(response).await?;

        if tool_calls.is_empty() {
            // Final response — done
            messages.push(Message::assistant(text.clone()));
            self.session.messages = messages;
            return Ok(TurnResult { response: text, tool_results: vec![] });
        }

        // Execute tools in parallel
        let results = self.execute_tools_parallel(tool_calls).await?;

        // Feed results back to LLM
        messages.push(Message::assistant_with_tool_calls(text, tool_calls));
        messages.push(Message::tool_results(results));

        // Loop — LLM will either call more tools or give final answer
    }
}
```

### 1.3 — MessageRole Enum (M3)

**File:** `awakened-core/src/turn.rs`

Replace `String` with a proper enum. This prevents silent bugs where a typo in the role string causes the LLM provider to return a 400 error with a confusing message.

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MessageRole {
    User,
    Assistant,
    System,
    Tool,
}
```

### 1.4 — First Working Demo

Before Phase 2, you should be able to:
1. `awakened` — starts TUI
2. Type a message → it hits the Anthropic API → response streams back
3. Type "list the files in the current directory" → it calls `bash(ls)` → shows output

That's your v0.1.0. Ship it.

---

## 🏗️ Phase 2: Architecture Upgrades (Weeks 2–3)

Now that it works, make it fast and extensible.

### 2.1 — Shared Server + Thin Client (jcode Pattern)

This is jcode's secret for low memory. Your current design has every client loading the full runtime.

```
BEFORE: 3 sessions = 3 × ~50MB = 150MB
AFTER:  3 sessions = 1 server (30MB) + 3 thin TUIs (15MB each) = 75MB
```

The key change: the server holds all heavy state (provider pool, memory store, tool registry, MCP connections). The TUI is just a renderer that sends keypresses and receives display updates over a Unix socket.

Architecture:
```
awakened serve        ← background daemon (~30MB)
awakened              ← thin TUI client (~15MB), auto-starts server if not running
awakened attach <id>  ← attach to existing session
```

### 2.2 — Decouple Core from Config/Memory (M6)

Right now `awakened-core` directly depends on `awakened-config` and `awakened-memory`. This makes unit testing impossible without a full config file and memory store.

```rust
// Define traits in core:
pub trait ConfigProvider: Send + Sync {
    fn llm_config(&self) -> &LlmConfig;
    fn tool_config(&self) -> &ToolsConfig;
}

pub trait MemoryBackend: Send + Sync {
    async fn store(&self, entry: MemoryEntry) -> Result<()>;
    async fn search(&self, query: &str, limit: usize) -> Result<Vec<MemoryEntry>>;
}

// In tests:
struct MockConfig { ... }
impl ConfigProvider for MockConfig { ... }

struct InMemoryBackend { entries: Vec<MemoryEntry> }
impl MemoryBackend for InMemoryBackend { ... }
```

### 2.3 — Fix Atomic Memory Append (M5)

**File:** `awakened-memory/src/store.rs`

The read-modify-write without a mutex will corrupt memory entries under concurrent turns. Use a `Mutex<Vec<MemoryEntry>>` or move to append-only file-per-entry design.

### 2.4 — Fix TUI Input Handler (M7)

**File:** `awakened-tui/src/tui.rs`

Spawning a new blocking task every 50ms floods tokio's blocking thread pool. Switch to:

```rust
// Use crossterm's async EventStream instead
use crossterm::event::EventStream;
use futures::StreamExt;

let mut event_stream = EventStream::new();
loop {
    tokio::select! {
        Some(Ok(event)) = event_stream.next() => {
            self.handle_event(event)?;
        }
        // ... other branches
    }
}
```

### 2.5 — Add MCP Support (New Crate)

MCP is what Claude Code's plugin ecosystem runs on. Without it you can't connect GitHub, Slack, databases, etc. Use the official `rmcp` crate.

```toml
# awakened-mcp/Cargo.toml
[dependencies]
rmcp = "0.16"
serde_json = "1"
tokio = { version = "1", features = ["full"] }
```

MCP config should be compatible with `.claude/mcp.json` format so users can reuse their existing Claude Code server configs.

---

## 🚀 Phase 3: Performance Targets (Week 3)

Now that architecture is solid, hit your benchmarks.

### 3.1 — jemalloc

```toml
# awakened-cli/Cargo.toml
[target.'cfg(not(target_env = "msvc"))'.dependencies]
tikv-jemallocator = { version = "0.6", features = ["unprefixed_malloc_on_supported_platforms"] }
```

```rust
// awakened-cli/src/main.rs
#[cfg(not(target_env = "msvc"))]
#[global_allocator]
static GLOBAL: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;
```

Expected impact: 10–20% reduction in idle RSS and significantly less fragmentation in long-running server process.

### 3.2 — Dirty-Rect Rendering

Only redraw TUI regions that changed. ratatui's `Frame::render_widget` already supports this — you need to track which panels have new data.

```rust
pub struct TuiState {
    messages_dirty: bool,
    sidebar_dirty: bool,
    input_dirty: bool,
    status_dirty: bool,
}

impl App {
    pub fn render(&mut self, frame: &mut Frame) {
        // Only render dirty panels
        if self.state.messages_dirty {
            frame.render_widget(self.messages_widget(), self.layout.messages);
            self.state.messages_dirty = false;
        }
        // ... etc
    }
}
```

Target: skip 80%+ of frames at idle → <0.5ms render time.

### 3.3 — Hardware Monitor Widget

Add an overlay panel (toggle with `M`) showing:
- CPU usage gauge (green/yellow/red)
- RAM usage: process vs system
- GPU usage + VRAM if available
- Awakened process memory
- Active sessions count

Use `sysinfo` crate, cache reads every 2 seconds to stay below 0.2% CPU at idle.

### 3.4 — Startup Benchmarks

After each optimization, measure with:
```bash
hyperfine --warmup 5 'awakened --version'       # cold start
hyperfine --warmup 5 'awakened --json --help'    # fast path
```

Target: < 100ms cold start. If you're over, profile with `cargo flamegraph`.

---

## 🤖 Phase 4: Agentic Features (Weeks 3–4)

This is where you surpass jcode.

### 4.1 — Skill System (Full Implementation)

Your ARCHITECTURE.md has the design. Make it real. Skills let users extend the agent without writing Rust.

Priority order:
1. SKILL.md parser (extract trigger, workflow, tools)
2. Keyword-based activation (simplest trigger type)
3. Skill injection into system prompt
4. Hot-reload via `notify` crate
5. `/skill list` and `/skill load <path>` TUI commands

### 4.2 — Sub-Agent Orchestration

Make it so the agent can spawn sub-agents for parallel work. Key principles:
- Sub-agents get isolated sessions (no shared mutable state)
- They communicate results via `oneshot::channel`
- The parent agent sees their results as tool outputs
- Limit concurrency to prevent OOM (default: 3 concurrent)

### 4.3 — Swarm Mode

Allows multiple `awakened` instances to collaborate on the same repo:
- File-access registry: track which agent touched which file
- Conflict detection: notify agents when a file they read gets modified
- Inter-agent messaging: DM and broadcast over Unix socket

This is your killer differentiator vs Claude Code. Claude Code is single-agent. Awakened can be multi-agent swarm by default.

### 4.4 — Plugin System (WASM)

The `wasmtime` sandbox is already in your design. Make it real:
1. Plugin manifest (TOML/JSON): name, version, hooks, permissions
2. Plugin registry: load from `~/.awakened/plugins/`
3. Execute hooks: `on_message`, `on_tool_call`, `on_response`
4. Policy engine: what can each plugin access?
5. `/plugin install <name>` command

This gives you the "install plugins easily" feature that Claude Code has.

---

## 🧪 Phase 5: Testing (Weeks 4–5)

Zero tests is the biggest structural risk to this project. Don't ship Phase 4 features without tests for Phase 1.

### Test Strategy

**Unit tests** — per crate, mock everything:
```rust
// awakened-core/src/tests/agent_test.rs
#[tokio::test]
async fn test_run_turn_no_tool_calls() {
    let mut runtime = AgentRuntime::new(
        MockProvider::responding("Hello!"),
        MockMemory::empty(),
        MockConfig::default(),
    );

    let result = runtime.run_turn(UserInput::text("Hi")).await.unwrap();
    assert_eq!(result.response, "Hello!");
    assert!(result.tool_results.is_empty());
}
```

**Integration tests** — full request cycle with recorded API responses:
```rust
// tests/integration/full_turn.rs
#[tokio::test]
async fn test_bash_tool_execution() {
    // Uses real bash tool, mock LLM that always calls bash("ls")
    let runtime = test_runtime_with_tools();
    let result = runtime.run_turn("list files").await.unwrap();
    assert!(result.tool_results.iter().any(|r| r.tool_name == "bash"));
}
```

**CLI tests** — test arg parsing and output:
```rust
// Use assert_cmd crate
#[test]
fn test_version_flag() {
    Command::cargo_bin("awakened")
        .unwrap()
        .arg("--version")
        .assert()
        .success()
        .stdout(predicate::str::contains("0.1.0"));
}
```

Target: 80%+ coverage on `awakened-core` and `awakened-tools`. Less critical for TUI rendering.

---

## 📋 Critical Architecture Decisions (Answer These)

Your `BUGS_AND_PLAN.md` already lists the right questions. Here are my recommendations:

| Question | Recommendation | Rationale |
|---|---|---|
| Local GGUF backend | `blazen-llm-llamacpp` with feature flags | Better hardware acceleration (CUDA/Metal) than Candle for now |
| Windows AMD GPU | Fall back to CPU; add DirectML later | ROCm on Windows is too immature to block on |
| Unix socket abstraction | `tokio-util`'s `LocalSocket` | Cross-platform without platform-specific code duplication |
| MCP SDK | `rmcp` (official) | It's maintained by Anthropic; prefer official over third-party |
| Self-dev on Windows | Spawn-new-kill-old, document WSL2 for hot-reload | `exec()` absence on Windows is a real constraint |
| jemalloc | Feature flag in `Cargo.toml`, enabled by default in release | Non-msvc targets only; some environments can't use it |

---

## 🗺️ Implementation Order (Revised)

Your original 8-phase plan is good but defers LLM integration too long. Users need to see something working.

```
Week 1: Phase 0 (bug fixes) + basic LLM integration (Anthropic only)
         → Demo: TUI works, messages stream back, bash tool works

Week 2: Phase 1 completion + MCP support
         → Demo: Can use .claude/mcp.json servers, tool ecosystem works

Week 3: Shared server architecture + performance benchmarks
         → Demo: 5 sessions under 90MB, < 100ms startup

Week 4: Swarm mode + sub-agents
         → Demo: Two agents collaborating on same repo, conflict detection working

Week 5: Plugin system (WASM)
         → Demo: Install a plugin with one command, hook fires on messages

Weeks 6–8: Testing coverage + polish
         → Target: 80% coverage, CI passing, README with quick-start guide
```

---

## 🏆 What Would Make This Legitimately Great

If you execute the above, here's what Awakened uniquely offers vs the competition:

| Feature | jcode | Claude Code | **Awakened** |
|---|---|---|---|
| Startup latency | ✅ Fast | ❌ Slow | ✅ Fast (Rust) |
| Hardware acceleration | ✅ Yes | ❌ No | ✅ Yes (ONNX/CUDA) |
| Multi-provider | ✅ Yes | ❌ Anthropic only | ✅ 75+ providers |
| MCP support | ✅ Yes | ✅ Yes | ✅ Yes |
| Plugin system | ❌ No | ✅ Yes | ✅ WASM sandboxed |
| Swarm mode | ✅ Yes | ❌ No | ✅ Yes + conflict detection |
| Skill system | ❌ No | ✅ Yes (SKILL.md) | ✅ Yes + hot-reload |
| Self-dev mode | ✅ Yes | ❌ No | ✅ Yes + auto-rollback |
| Memory | ❌ No | ✅ Yes | ✅ ONNX semantic search |
| Open source | ✅ Yes | ❌ No | ✅ Yes |

---

## Final Verdict

**You have a great architecture and zero working software.** That's a dangerous position because it's easy to keep designing and never ship. The cure is forcing yourself to have a working demo at the end of Week 1, even if it's embarrassingly minimal. 

The architectural decisions you've made are mostly correct. The performance ambitions are realistic. The feature vision is coherent. Now you need to build it, not design it.

Stop adding new crates until the core loop works end-to-end. Ship something ugly that runs. Then make it fast. Then make it beautiful.

---

*Plan Version: 1.0 · Generated: 2026-05-15 · Based on repo state: 1 commit, 0 tests, 100% Rust*
