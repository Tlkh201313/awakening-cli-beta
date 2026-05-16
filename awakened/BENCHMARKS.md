# AWAKENED Performance Benchmarks

> **Target:** Sub-100ms cold start, sub-28MB idle RAM, sub-1ms TUI frame render.
> **Last updated:** 2026-05-15
> **Status:** Baseline pending — all targets are aspirational until first run.

---

## Table of Contents

1. [Benchmark Infrastructure](#benchmark-infrastructure)
2. [Startup Time Benchmarks](#1-startup-time-benchmarks)
3. [Memory Usage Benchmarks](#2-memory-usage-benchmarks)
4. [Tool Call Latency Benchmarks](#3-tool-call-latency-benchmarks)
5. [Agent Spawn Time Benchmarks](#4-agent-spawn-time-benchmarks)
6. [TUI Performance Benchmarks](#5-tui-performance-benchmarks)
7. [Serialization Benchmarks](#6-serialization-benchmarks)
8. [Skill Activation Benchmarks](#7-skill-activation-benchmarks)
9. [Performance Budget](#performance-budget)
10. [CI Integration](#ci-integration)
11. [Regression Detection](#performance-regression-detection)
12. [Profiling Tools](#profiling-tools-and-techniques)
13. [Running All Benchmarks](#running-all-benchmarks)

---

## Benchmark Infrastructure

### Primary: criterion.rs

All micro-benchmarks use [criterion](https://github.com/bheisler/criterion.rs) for statistical rigor (confidence intervals, outlier detection, trend analysis).

**Workspace dev-dependency** (add to root `Cargo.toml`):

```toml
[workspace.dependencies]
criterion = { version = "0.5", features = ["html_reports", "async_tokio"] }

[[bench]]
name = "all"
harness = false
```

**Per-crate benchmark setup** (example for `awakened-core`):

```toml
# crates/awakened-core/Cargo.toml
[[bench]]
name = "core_benchmarks"
harness = false

[dev-dependencies]
criterion = { workspace = true }
```

### Custom Timer Macro

For integration-level benchmarks where criterion's sampling interferes (startup, TUI), use a custom high-resolution timer:

```rust
// crates/awakened-core/src/bench/timer.rs
use std::time::Instant;

pub struct BenchTimer {
    label: &'static str,
    start: Instant,
}

impl BenchTimer {
    pub fn start(label: &'static str) -> Self {
        Self { label, start: Instant::now() }
    }

    pub fn elapsed(&self) -> std::time::Duration {
        self.start.elapsed()
    }

    pub fn end(self) -> std::time::Duration {
        let d = self.elapsed();
        eprintln!("[BENCH] {} = {:?}", self.label, d);
        d
    }
}

#[macro_export]
macro_rules! bench_time {
    ($label:expr, $body:expr) => {{
        let t = $crate::bench::timer::BenchTimer::start($label);
        let result = $body;
        let _ = t.end();
        result
    }};
}
```

### NDJSON Output Mode

All benchmarks support `--output-format json` for CI pipeline ingestion:

```json
{
  "benchmark": "cold_start",
  "median_ns": 42000000,
  "mean_ns": 43500000,
  "std_dev_ns": 1200000,
  "target_ns": 100000000,
  "pass": true,
  "timestamp": "2026-05-15T10:30:00Z"
}
```

### Benchmark Fixtures

Shared test data lives in `benches/fixtures/`:

| Fixture | Purpose |
|---------|---------|
| `config-minimal.toml` | Empty config, default values |
| `config-full.toml` | All options set, 10 plugins, 20 skills |
| `messages-1kb.ndjson` | Small message payload |
| `messages-100kb.ndjson` | Large message payload |
| `messages-1mb.ndjson` | Stress-test payload |
| `file-100lines.txt` | Small file read test |
| `file-10000lines.txt` | Large file read test |
| `search-dir/` | 100 files for grep benchmark |

---

## 1. Startup Time Benchmarks

**Crate:** `awakened` (binary)
**Method:** Custom timer + `std::process::Command` spawn measurement

### 1.1 Cold Start

| Field | Value |
|-------|-------|
| **Name** | `startup_cold` |
| **Description** | Time from binary launch to first prompt rendered. OS page cache cleared before each run. |
| **Measurement** | Spawn `awakened --version` via `std::process::Command`, measure wall-clock. Run 50 iterations with `echo 3 > /proc/sys/vm/drop_caches` (Linux) or equivalent cache flush on Windows/macOS. |
| **Prerequisites** | Release binary built with `cargo build --release`. Page cache cleared between runs. |
| **Baseline** | 150-300ms (typical Rust CLI with tokio runtime) |
| **Target** | <100ms |
| **Pass/Fail** | Median < 100ms over 50 runs |
| **Run** | `cargo bench --bench all -- startup_cold` |

### 1.2 Warm Start

| Field | Value |
|-------|-------|
| **Name** | `startup_warm` |
| **Description** | Time from binary launch to first prompt with OS page cache hot. |
| **Measurement** | Same as cold start but without cache flush. Run 50 iterations back-to-back. |
| **Prerequisites** | Binary already loaded in memory from prior run. |
| **Baseline** | 50-100ms |
| **Target** | <50ms |
| **Pass/Fail** | Median < 50ms over 50 runs |
| **Run** | `cargo bench --bench all -- startup_warm` |

### 1.3 Startup With Config

| Field | Value |
|-------|-------|
| **Name** | `startup_with_config` |
| **Description** | Cold start time when loading a full configuration file (all sections populated). |
| **Measurement** | Place `config-full.toml` in `$AWAKENED_CONFIG_DIR`, measure cold start. |
| **Prerequisites** | Config file with 50+ settings, 10 plugin entries, 20 skill entries. |
| **Baseline** | 160-350ms |
| **Target** | <120ms |
| **Pass/Fail** | Median < 120ms over 50 runs |
| **Run** | `cargo bench --bench all -- startup_with_config` |

### 1.4 Startup With N Plugins

| Field | Value |
|-------|-------|
| **Name** | `startup_with_plugins` |
| **Description** | Cold start time with N dynamic plugins loaded via `libloading`. |
| **Measurement** | Parameterized benchmark: N = [1, 5, 10, 20]. Each plugin is a minimal `.so`/`.dll` that exports a no-op init function. |
| **Prerequisites** | N compiled plugin shared libraries in plugins directory. |
| **Baseline** | 150ms + (N * 5ms) |
| **Target** | 100ms + (N * 3ms) |
| **Pass/Fail** | Median < target for each N |
| **Run** | `cargo bench --bench all -- startup_with_plugins` |

### 1.5 Startup With N Skills

| Field | Value |
|-------|-------|
| **Name** | `startup_with_skills` |
| **Description** | Cold start time with N skills registered and indexed. |
| **Measurement** | Parameterized: N = [1, 5, 10, 20, 50]. Skills are minimal `SKILL.md` files with trigger patterns. |
| **Prerequisites** | N skill directories under `.awakened/skills/`. |
| **Baseline** | 150ms + (N * 2ms) |
| **Target** | 100ms + (N * 1ms) |
| **Pass/Fail** | Median < target for each N |
| **Run** | `cargo bench --bench all -- startup_with_skills` |

---

## 2. Memory Usage Benchmarks

**Crate:** `awakened-core`, `awakened`
**Method:** `jemalloc_ctl` (Linux/macOS) or `windows-memory` crate + custom snapshots

### 2.1 Idle Memory

| Field | Value |
|-------|-------|
| **Name** | `memory_idle` |
| **Description** | Baseline RSS after binary starts, runtime initialized, no session active. |
| **Measurement** | Launch binary, wait for ready state, read RSS via `/proc/self/status` (Linux), `mach_task_basic_info` (macOS), or `GetProcessMemoryInfo` (Windows). Take 10 samples over 5 seconds, report median. |
| **Prerequisites** | Release build, no config file, no plugins, no skills. |
| **Baseline** | 35-50MB (tokio runtime + binary) |
| **Target** | ~28MB |
| **Pass/Fail** | Median RSS < 35MB |
| **Run** | `cargo bench --bench all -- memory_idle` |

### 2.2 Single Session Memory

| Field | Value |
|-------|-------|
| **Name** | `memory_single_session` |
| **Description** | RSS with 1 active session, 50 messages in history. |
| **Measurement** | Start binary, create session, send 50 synthetic messages, measure RSS delta from idle. |
| **Prerequisites** | Session with 50 NDJSON messages loaded. |
| **Baseline** | Idle + 5-10MB |
| **Target** | Idle + 3MB |
| **Pass/Fail** | Delta < 5MB |
| **Run** | `cargo bench --bench all -- memory_single_session` |

### 2.3 Multi-Session Memory

| Field | Value |
|-------|-------|
| **Name** | `memory_multi_session` |
| **Description** | RSS with N concurrent sessions, each with 50 messages. |
| **Measurement** | Parameterized: N = [2, 5, 10]. Create sessions, measure total RSS. |
| **Prerequisites** | N sessions with 50 messages each. |
| **Baseline** | Idle + (N * 8MB) |
| **Target** | Idle + (N * 5MB) |
| **Pass/Fail** | Total < 100MB at N=10 |
| **Run** | `cargo bench --bench all -- memory_multi_session` |

### 2.4 Memory Growth Over Time

| Field | Value |
|-------|-------|
| **Name** | `memory_growth` |
| **Description** | RSS measured at intervals during sustained activity to detect leaks. |
| **Measurement** | Run 1000 turn cycles (message in → tool call → response). Snapshot RSS every 100 turns. Fit linear regression; slope must be < 1KB/turn. |
| **Prerequisites** | Active session with automated turn loop. |
| **Baseline** | 0.5-2KB/turn growth (acceptable GC pressure) |
| **Target** | < 1KB/turn growth, plateau after 500 turns |
| **Pass/Fail** | Slope < 1KB/turn AND RSS at turn 1000 < RSS at turn 100 + 5MB |
| **Run** | `cargo bench --bench all -- memory_growth` |

---

## 3. Tool Call Latency Benchmarks

**Crate:** `awakened-tools`
**Method:** criterion.rs with `async_tokio` executor

### 3.1 File Read

| Field | Value |
|-------|-------|
| **Name** | `tool_file_read` |
| **Description** | Latency for reading files of varying sizes. |
| **Measurement** | criterion group with inputs: 100 lines, 1000 lines, 10000 lines, 100000 lines. Measure `tokio::fs::read_to_string` through tool abstraction layer. |
| **Prerequisites** | Fixture files in `benches/fixtures/`. |
| **Baseline** | 100 lines: <1ms, 10K lines: <5ms, 100K lines: <20ms |
| **Target** | 100 lines: <0.5ms, 10K lines: <2ms, 100K lines: <10ms |
| **Pass/Fail** | All sizes under target |
| **Run** | `cargo bench -p awakened-tools -- tool_file_read` |

### 3.2 File Write

| Field | Value |
|-------|-------|
| **Name** | `tool_file_write` |
| **Description** | Latency for writing files of varying sizes. |
| **Measurement** | criterion group with inputs: 100 lines, 1000 lines, 10000 lines. Write to temp dir, cleanup after. |
| **Prerequisites** | Temp directory with write permissions. |
| **Baseline** | 100 lines: <1ms, 10K lines: <5ms |
| **Target** | 100 lines: <0.5ms, 10K lines: <3ms |
| **Pass/Fail** | All sizes under target |
| **Run** | `cargo bench -p awakened-tools -- tool_file_write` |

### 3.3 Shell Execution

| Field | Value |
|-------|-------|
| **Name** | `tool_shell_exec` |
| **Description** | Latency for executing shell commands through the tool layer. |
| **Measurement** | criterion group with commands: `echo hello` (trivial), `ls -la` (light), `find . -type f` (moderate), `sleep 0.1` (baseline overhead). Measure tool layer overhead only (subtract command execution time measured natively). |
| **Prerequisites** | Shell available on PATH. |
| **Baseline** | Trivial: <5ms overhead, Moderate: <20ms overhead |
| **Target** | Trivial: <2ms overhead, Moderate: <10ms overhead |
| **Pass/Fail** | Overhead under target for all commands |
| **Run** | `cargo bench -p awakened-tools -- tool_shell_exec` |

### 3.4 Grep/Search

| Field | Value |
|-------|-------|
| **Name** | `tool_grep` |
| **Description** | Latency for searching across N files with a regex pattern. |
| **Measurement** | Parameterized: N = [10, 100, 1000] files. Each file is 100 lines. Pattern: `fn\s+\w+`. Measure through tool abstraction. |
| **Prerequisites** | `search-dir/` fixture with generated files. |
| **Baseline** | 10 files: <5ms, 100 files: <20ms, 1000 files: <100ms |
| **Target** | 10 files: <2ms, 100 files: <10ms, 1000 files: <50ms |
| **Pass/Fail** | All sizes under target |
| **Run** | `cargo bench -p awakened-tools -- tool_grep` |

### 3.5 Web Fetch

| Field | Value |
|-------|-------|
| **Name** | `tool_web_fetch` |
| **Description** | Latency for HTTP GET requests through the tool layer. |
| **Measurement** | criterion benchmark against local mock server (wiremock) and real endpoint. Measure tool layer overhead + network. Run against mock for consistent results. |
| **Prerequisites** | wiremock server running locally, or use `mockito`. |
| **Baseline** | Mock: <10ms, Real: 50-500ms |
| **Target** | Mock: <5ms, Real: <500ms (p95) |
| **Pass/Fail** | Mock < 5ms, real p95 < 500ms |
| **Run** | `cargo bench -p awakened-tools -- tool_web_fetch` |

---

## 4. Agent Spawn Time Benchmarks

**Crate:** `awakened-agents`
**Method:** criterion.rs with async_tokio

### 4.1 Sub-Agent Spawn

| Field | Value |
|-------|-------|
| **Name** | `agent_spawn` |
| **Description** | Time to create and initialize a new sub-agent task. |
| **Measurement** | criterion benchmark: spawn agent task, wait for ready signal, measure wall-clock. Types: `general`, `coder`, `explore`, `reviewer`. |
| **Prerequisites** | Agent registry initialized. |
| **Baseline** | 50-150ms (task creation + channel setup + init) |
| **Target** | <50ms |
| **Pass/Fail** | Median < 50ms for all agent types |
| **Run** | `cargo bench -p awakened-agents -- agent_spawn` |

### 4.2 Agent Communication

| Field | Value |
|-------|-------|
| **Name** | `agent_message` |
| **Description** | Round-trip latency for sending a message to a sub-agent and receiving response. |
| **Measurement** | Spawn agent, send 1KB message, receive echo response. Measure round-trip via `async-channel`. |
| **Prerequisites** | Active agent with echo handler. |
| **Baseline** | 1-5ms (channel + serialization) |
| **Target** | <10ms |
| **Pass/Fail** | Median < 10ms |
| **Run** | `cargo bench -p awakened-agents -- agent_message` |

### 4.3 Agent Chain

| Field | Value |
|-------|-------|
| **Name** | `agent_chain` |
| **Description** | Total latency for sequential agent calls: A → B → C → result. |
| **Measurement** | Parameterized: chain length = [2, 3, 5, 10]. Each agent passes message to next. Measure total wall-clock. |
| **Prerequisites** | N agents spawned and linked. |
| **Baseline** | N=2: 20ms, N=5: 50ms, N=10: 100ms |
| **Target** | N=2: 10ms, N=5: 25ms, N=10: 50ms |
| **Pass/Fail** | All chain lengths under target |
| **Run** | `cargo bench -p awakened-agents -- agent_chain` |

### 4.4 Agent Switch

| Field | Value |
|-------|-------|
| **Name** | `agent_switch` |
| **Description** | Latency for switching the active agent context (save state, load new agent). |
| **Measurement** | Create 5 agents, switch between them 100 times, measure per-switch latency. |
| **Prerequisites** | Multiple active agents with state. |
| **Baseline** | 5-15ms |
| **Target** | <10ms |
| **Pass/Fail** | Median < 10ms |
| **Run** | `cargo bench -p awakened-agents -- agent_switch` |

---

## 5. TUI Performance Benchmarks

**Crate:** `awakened-tui`
**Method:** Custom timer (criterion cannot drive TUI rendering directly)

### 5.1 Frame Render

| Field | Value |
|-------|-------|
| **Name** | `tui_frame_render` |
| **Description** | Time to render a single TUI frame to a `TestBackend` buffer. |
| **Measurement** | Use ratatui's `TestBackend`. Populate terminal state with typical content (sidebar, message list, input bar, status bar). Call `terminal.draw()` 1000 times, measure median. |
| **Prerequisites** | TestBackend with 80x24 terminal size. |
| **Baseline** | 2-5ms (ratatui + crossterm overhead) |
| **Target** | <1ms |
| **Pass/Fail** | Median < 1ms |
| **Run** | `cargo bench -p awakened-tui -- tui_frame_render` |

### 5.2 Layout Calculation

| Field | Value |
|-------|-------|
| **Name** | `tui_layout` |
| **Description** | Time to compute layout for the main TUI view (split panes, sidebar, message area). |
| **Measurement** | Call layout computation function directly 10000 times with varying terminal sizes (80x24, 120x40, 200x60). |
| **Prerequisites** | Layout function exposed for testing. |
| **Baseline** | 0.5-1ms |
| **Target** | <0.2ms |
| **Pass/Fail** | Median < 0.2ms at all sizes |
| **Run** | `cargo bench -p awakened-tui -- tui_layout` |

### 5.3 Scroll Handling

| Field | Value |
|-------|-------|
| **Name** | `tui_scroll` |
| **Description** | Time to process scroll events and re-render affected regions. |
| **Measurement** | Parameterized: scroll N lines where N = [1, 10, 100]. Message buffer contains 1000 lines. Measure scroll + partial re-render. |
| **Prerequisites** | Message buffer with 1000 lines. |
| **Baseline** | N=1: <0.5ms, N=100: <2ms |
| **Target** | N=1: <0.2ms, N=100: <1ms |
| **Pass/Fail** | All scroll depths under target |
| **Run** | `cargo bench -p awakened-tui -- tui_scroll` |

### 5.4 Block Composition

| Field | Value |
|-------|-------|
| **Name** | `tui_block_compose` |
| **Description** | Time to create a styled output block (borders, title, content, padding). |
| **Measurement** | criterion benchmark: compose block widget 10000 times with varying content lengths. |
| **Prerequisites** | Block widget with typical styling. |
| **Baseline** | 0.1-0.5ms |
| **Target** | <0.1ms |
| **Pass/Fail** | Median < 0.1ms |
| **Run** | `cargo bench -p awakened-tui -- tui_block_compose` |

---

## 6. Serialization Benchmarks

**Crate:** `awakened-core`
**Method:** criterion.rs

### 6.1 JSON Encode

| Field | Value |
|-------|-------|
| **Name** | `json_encode` |
| **Description** | Time to serialize a typical NDJSON message to string. |
| **Measurement** | criterion group with message sizes: 100 bytes, 1KB, 10KB, 100KB. Use `serde_json::to_string`. |
| **Prerequisites** | Message structs with realistic field distribution. |
| **Baseline** | 100B: <10us, 1KB: <50us, 10KB: <200us, 100KB: <2ms |
| **Target** | 100B: <5us, 1KB: <20us, 10KB: <100us, 100KB: <1ms |
| **Pass/Fail** | All sizes under target |
| **Run** | `cargo bench -p awakened-core -- json_encode` |

### 6.2 JSON Decode

| Field | Value |
|-------|-------|
| **Name** | `json_decode` |
| **Description** | Time to parse NDJSON message from string to struct. |
| **Measurement** | Same sizes as encode. Use `serde_json::from_str`. |
| **Prerequisites** | Pre-serialized JSON strings at each size. |
| **Baseline** | 100B: <10us, 1KB: <50us, 10KB: <200us, 100KB: <2ms |
| **Target** | 100B: <5us, 1KB: <20us, 10KB: <100us, 100KB: <1ms |
| **Pass/Fail** | All sizes under target |
| **Run** | `cargo bench -p awakened-core -- json_decode` |

### 6.3 Large Payload

| Field | Value |
|-------|-------|
| **Name** | `json_large_payload` |
| **Description** | Time to serialize and deserialize a large message (N KB) representing a full agent response with tool results. |
| **Measurement** | Parameterized: N = [10, 50, 100, 500] KB. Measure encode + decode round-trip. |
| **Prerequisites** | Generated payloads with realistic structure (nested objects, arrays). |
| **Baseline** | 10KB: <1ms, 100KB: <5ms, 500KB: <25ms |
| **Target** | 10KB: <0.5ms, 100KB: <2ms, 500KB: <10ms |
| **Pass/Fail** | All sizes under target |
| **Run** | `cargo bench -p awakened-core -- json_large_payload` |

---

## 7. Skill Activation Benchmarks

**Crate:** `awakened-skills`
**Method:** criterion.rs

### 7.1 Skill Match

| Field | Value |
|-------|-------|
| **Name** | `skill_match` |
| **Description** | Time to find the matching skill for a given user input. |
| **Measurement** | Parameterized: N = [5, 20, 50, 100] registered skills. Input is a natural language query. Measure trigger pattern matching across all skills. |
| **Prerequisites** | Skill registry with N skills, each with keyword/regex triggers. |
| **Baseline** | N=5: <1ms, N=50: <5ms, N=100: <10ms |
| **Target** | N=5: <0.5ms, N=50: <2ms, N=100: <5ms |
| **Pass/Fail** | All skill counts under target |
| **Run** | `cargo bench -p awakened-skills -- skill_match` |

### 7.2 Skill Load

| Field | Value |
|-------|-------|
| **Name** | `skill_load` |
| **Description** | Time to load a skill from disk (parse SKILL.md, extract metadata, register triggers). |
| **Measurement** | criterion benchmark: load skills of varying complexity (minimal, medium, full workflow). |
| **Prerequisites** | Skill directories with SKILL.md files at each complexity level. |
| **Baseline** | Minimal: <5ms, Medium: <20ms, Full: <50ms |
| **Target** | Minimal: <2ms, Medium: <10ms, Full: <30ms |
| **Pass/Fail** | All complexity levels under target |
| **Run** | `cargo bench -p awakened-skills -- skill_load` |

### 7.3 Skill Execute

| Field | Value |
|-------|-------|
| **Name** | `skill_execute` |
| **Description** | Time to run a skill's workflow from trigger to completion (excluding external tool latency). |
| **Measurement** | Execute skills with mock tool responses. Measure only skill logic overhead (pattern matching, step selection, context building). |
| **Prerequisites** | Skills with mock tool implementations. |
| **Baseline** | 5-20ms (workflow logic) |
| **Target** | <10ms |
| **Pass/Fail** | Median < 10ms |
| **Run** | `cargo bench -p awakened-skills -- skill_execute` |

---

## Performance Budget

Total cold start budget: **100ms**. Allocated per component:

| Component | Budget | % of Total | Notes |
|-----------|--------|------------|-------|
| Binary load + dynlink | 15ms | 15% | OS-dependent, LTO helps |
| Runtime init (tokio) | 20ms | 20% | Lazy init where possible |
| Config parse | 5ms | 5% | Keep config small, use fast parser |
| Plugin scan | 10ms | 10% | 3ms per plugin target |
| Skill index | 10ms | 10% | 1ms per 10 skills target |
| Memory init | 5ms | 5% | Lazy allocation |
| TUI init | 10ms | 10% | Terminal detection + setup |
| First render | 10ms | 10% | Single frame to screen |
| Buffer / margin | 15ms | 15% | Unaccounted overhead |

Total idle memory budget: **28MB**. Allocated per component:

| Component | Budget | % of Total | Notes |
|-----------|--------|------------|-------|
| Binary (text + data) | 5MB | 18% | Release build, stripped |
| Tokio runtime | 3MB | 11% | Minimal thread pool |
| Config cache | 1MB | 4% | Parsed config in memory |
| Skill index | 2MB | 7% | Trigger patterns + metadata |
| Plugin handles | 2MB | 7% | Loaded .so/.dll handles |
| Message buffer | 3MB | 11% | Pre-allocated ring buffer |
| TUI state | 1MB | 4% | Terminal buffer + widgets |
| Allocator overhead | 4MB | 14% | jemalloc fragmentation |
| OS / stack / misc | 7MB | 25% | Unavoidable |

Per-session memory budget: **5MB** (target: <100MB with 10 sessions + 28MB base):

| Component | Budget | Notes |
|-----------|--------|-------|
| Session metadata | 0.5MB | UUID, timestamps, state |
| Message history | 2MB | 50 messages, avg 40KB each |
| Agent state | 1MB | Task handles, channels |
| Tool context | 0.5MB | Working dir, env vars |
| Buffer / margin | 1MB | Growth headroom |

Per-operation latency budget:

| Operation | Budget | Category |
|-----------|--------|----------|
| Local file I/O | <10ms | Tool call |
| Shell command | <20ms overhead | Tool call |
| Search/grep | <50ms (1000 files) | Tool call |
| Network request | <500ms p95 | Tool call |
| Agent spawn | <50ms | Agent |
| Agent message | <10ms | Agent |
| Skill match | <5ms | Skill |
| Skill load | <50ms | Skill |
| JSON encode/decode | <1ms (typical) | Serialization |
| TUI frame render | <1ms | TUI |
| TUI layout | <0.2ms | TUI |

---

## CI Integration

### GitHub Actions Workflow

Create `.github/workflows/benchmarks.yml`:

```yaml
name: Benchmarks

on:
  push:
    branches: [main]
  schedule:
    - cron: '0 6 * * 1'  # Weekly, Monday 6AM UTC
  workflow_dispatch:      # Manual trigger

permissions:
  contents: read
  issues: write

jobs:
  benchmark:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4

      - name: Install Rust
        uses: dtolnay/rust-toolchain@stable

      - name: Cache dependencies
        uses: Swatinem/rust-cache@v2

      - name: Install criterion-codspeed
        run: cargo install cargo-codspeed || true

      - name: Build benchmarks
        run: cargo bench --no-run --workspace

      - name: Run benchmarks
        run: |
          cargo bench --workspace -- --output-format json \
            --output-file benchmark-results.json

      - name: Compare against baseline
        uses: benchmark-action/github-action-benchmark@v1
        with:
          name: AWAKENED Benchmarks
          tool: 'customBiggerIsBetter'
          output-file-path: benchmark-results.json
          external-data-json-path: ./benchmark-data.json
          fail-on-alert: true
          alert-threshold: '120%'
          comment-on-alert: true
          github-token: ${{ secrets.GITHUB_TOKEN }}

      - name: Upload results
        uses: actions/upload-artifact@v4
        with:
          name: benchmark-results
          path: benchmark-results.json
        if: always()

      - name: Create issue on regression
        if: failure()
        uses: JasonEtco/create-an-issue@v2
        env:
          GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}
        with:
          filename: .github/REGRESSION_TEMPLATE.md
```

### Benchmark Data Persistence

Store baseline data in `benches/baseline/` as JSON:

```
benches/
  baseline/
    linux-x86_64.json
    macos-aarch64.json
    windows-x86_64.json
  fixtures/
    ...
```

Baseline files are updated only when a performance improvement is merged (never on regression).

### Local Baseline Management

```bash
# Capture current results as baseline
cargo bench --workspace -- --save-baseline main

# Compare against stored baseline
cargo bench --workspace -- --baseline main

# Show detailed comparison
cargo bench --workspace -- --baseline main --compare
```

---

## Performance Regression Detection

### Automated Alerts

1. **Threshold-based:** Any benchmark exceeding 120% of baseline triggers CI failure.
2. **Trend-based:** 3 consecutive runs showing degradation (>2% each) triggers warning.
3. **Outlier detection:** Single run >150% of baseline triggers immediate investigation.

### Regression Response Protocol

| Severity | Trigger | Response |
|----------|---------|----------|
| P0 | >50% regression on startup or memory | Block merge, immediate fix required |
| P1 | 20-50% regression on any benchmark | Block merge, fix within 48h |
| P2 | 10-20% regression on non-critical path | Warning, fix within 1 week |
| P3 | <10% regression, within noise margin | Log, monitor for trend |

### Noise Reduction

- Run each benchmark 50+ iterations
- Use criterion's statistical analysis (95% confidence interval)
- Pin CPU frequency governor to `performance` on CI runners
- Disable hyper-threading if possible
- Use dedicated CI runners (no noisy neighbors)
- Warm up the system before benchmarking (5 dummy runs)

---

## Profiling Tools and Techniques

### Flame Graphs

Generate CPU flame graphs for hot-path analysis:

```bash
# Install tools
cargo install flamegraph

# Profile the binary (requires root on Linux)
sudo flamegraph -- target/release/awakened --version

# Profile specific benchmark
sudo flamegraph --bench all -- --bench

# Output: flamegraph.svg
```

### perf (Linux)

```bash
# Record profile
perf record -F 99 -g -- target/release/awakened --version

# Generate report
perf report --sort comm,dso,symbol

# Generate flame graph from perf data
perf script | stackcollapse-perf.pl | flamegraph.pl > perf.svg
```

### Instruments (macOS)

```bash
# Time Profiler
xcrun xctrace record --template "Time Profiler" \
  --launch -- target/release/awakened --version

# Leaks (memory)
xcrun xctrace record --template "Leaks" \
  --launch -- target/release/awakened
```

### Windows Performance Analyzer

```powershell
# Record trace
wpr -start CPU -filemode
.\target\release\awakened.exe --version
wpr -stop awakened_trace.etl

# Analyze in WPA
wpa awakened_trace.etl
```

### Tracing Integration

AWAKENED uses `tracing` for instrumentation. Enable perf tracing:

```bash
# Enable tracing with perf output
RUST_LOG=awakened=trace \
RUST_LOG_FORMAT=json \
  awakened --version 2> trace.ndjson

# Analyze with tracing-console
cargo install tracing-console
tracing-console trace.ndjson
```

Add `tracing` spans to hot paths:

```rust
use tracing::instrument;

#[instrument(name = "config.parse", skip_all)]
fn parse_config(path: &Path) -> Result<Config> {
    // ...
}

#[instrument(name = "skill.match", skip_all)]
fn match_skill(input: &str, registry: &SkillRegistry) -> Option<&Skill> {
    // ...
}
```

### Memory Profiling

```bash
# valgrind massif (Linux)
valgrind --tool=massif --stacks=yes target/release/awakened --version
ms_print massif.out.<PID> > memory_profile.txt

# heaptrack (Linux)
heaptrack target/release/awakened --version
heaptrack_print heaptrack.awakened.*.gz

# dhat (Rust heap profiler)
# Add to Cargo.toml: dhat = "0.3"
# Run with: DHAT_PROFILE=1 target/release/awakened --version
```

### Benchmark-Specific Profiling

```bash
# Profile individual criterion benchmark with perf
perf record -F 99 -g cargo bench -p awakened-core -- json_encode
perf report

# Use criterion's built-in profiling
cargo bench -- --profile-time 10  # Profile each benchmark for 10 seconds
```

---

## Running All Benchmarks

### Quick Check (Development)

```bash
# Run all benchmarks with default iterations (fast)
cargo bench --workspace

# Run specific crate benchmarks
cargo bench -p awakened-core
cargo bench -p awakened-tui
cargo bench -p awakened-agents
cargo bench -p awakened-tools
cargo bench -p awakened-skills

# Run specific benchmark group
cargo bench -- startup
cargo bench -- memory
cargo bench -- tool_
cargo bench -- agent_
cargo bench -- tui_
cargo bench -- json_
cargo bench -- skill_
```

### Full Suite (Release)

```bash
# Build release binary first
cargo build --release

# Run full benchmark suite (5-15 minutes)
cargo bench --workspace -- --save-baseline main

# Compare against stored baseline
cargo bench --workspace -- --baseline main
```

### CI-Mode (JSON Output)

```bash
cargo bench --workspace -- \
  --output-format json \
  --output-file benchmark-results.json \
  --noplot
```

### Single Benchmark (Debug)

```bash
# Run one benchmark with verbose output
cargo bench -p awakened-core -- json_encode --verbose

# Run with custom sample size
cargo bench -p awakened-core -- json_encode --sample-size 200

# Run with specific time budget
cargo bench -p awakened-core -- json_encode --measurement-time 30
```

### Cross-Platform Comparison

```bash
# On each platform, capture baseline
cargo bench --workspace -- --save-baseline $(uname -s)-$(uname -m)

# Compare platforms (copy baseline files between machines)
cargo bench --workspace -- --baseline linux-x86_64
```

---

## Appendix: Benchmark Checklist

Before merging any performance-sensitive change:

- [ ] Run `cargo bench --workspace` locally
- [ ] Verify no regression >5% on any benchmark
- [ ] If regression detected, profile with flamegraph
- [ ] Update baseline if improvement >5%
- [ ] Add tracing spans to new hot paths
- [ ] Update this document if targets change
- [ ] CI benchmark job passes on PR
