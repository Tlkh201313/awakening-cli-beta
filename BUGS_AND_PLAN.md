# AWAKENED CLI — Bug Report & Improvement Plan

> Generated: 2026-05-15
> Scope: Full codebase review (32 `.rs` files, 10 crates)
> Status: Skeleton compiles, zero tests, zero LLM integration
> Research: jcode (hardware/perf/swarm/MCP/self-dev), OpenCode (75+ providers), rmcp (MCP Rust SDK)

---

## 🎯 Benchmark Targets (Surpass jcode)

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

## 🔴 Critical — Will Sink Your Boat

### C1: Server write lock blocks ALL requests during LLM call
**File:** `awakened-server/src/handlers.rs:92-115`

```rust
let mut inner = state.write().await;  // ← WRITE LOCK ACQUIRED
let response = inner.runtime.run_turn(&req.prompt).await  // ← LLM CALL (seconds)
```

The `RwLock<ServerInner>` write lock is held for the **entire duration** of `run_turn()`. Every other request blocks until the LLM responds. One slow request = total server freeze.

**Fix:** Extract `Runtime` as `Arc<Runtime>` in `ServerInner`, clone before turn, release lock, re-acquire only to update session.

---

### C2: `awakened-plugins` doesn't compile with `--all-features`
**File:** `awakened-plugins/src/registry.rs:157-158`

`anyhow::Context` trait not in scope. `error[E0599]`. The `dynamic` feature gate is a broken promise.

**Fix:** Add `use anyhow::Context;` at top of `registry.rs`.

---

### C3: `Runtime::shutdown()` is never called — sessions lost on exit
**File:** `awakened-core/src/runtime.rs:299-315`

`shutdown()` saves session/memory to disk. **Nothing calls it.** `Drop` impl only logs — can't do async I/O. Ctrl+C = all data lost.

**Fix:** Wire `shutdown()` into TUI cleanup + server graceful shutdown via `tokio::signal::ctrl_c()`.

---

### C4: `Cargo.lock` is gitignored — unreproducible builds
**File:** `awakened/.gitignore`

Binary crate MUST commit `Cargo.lock`. MSRV 1.75 vs toolchain 1.95 = different resolution per machine.

**Fix:** Remove `Cargo.lock` from `.gitignore`, commit it.

---

## 🟠 Major — Correctness & Quality

### M1: `Agent::info()` returns `Uuid::nil()` by default
**File:** `awakened-agents/src/agent.rs:53-61`

Every call returns `00000000-0000-0000-0000-000000000000`. Agent identity unstable.

**Fix:** Store `id: Uuid` field on agent, set once at registration.

---

### M2: `run_turn` handler does redundant session lookup
**File:** `awakened-server/src/handlers.rs:97, 108`

Finds session at line 97, searches again at line 108. Dead code masking real errors.

**Fix:** Keep mutable reference from first lookup.

---

### M3: `TurnMessage::role` is `String` — no type safety
**File:** `awakened-core/src/turn.rs:23-25`

Nothing prevents `"usr"`, `"assistnt"`, `"hacker"`. LLM providers expect exactly `"user"`, `"assistant"`, `"system"`.

**Fix:** `pub enum MessageRole { User, Assistant, System }`.

---

### M4: TUI input doesn't handle paste or IME
**File:** `awakened-tui/src/tui.rs:217-220`

Only single char key events. Paste (Ctrl+V), IME (CJK), multi-byte dropped/garbled.

**Fix:** Handle `Event::Paste(String)` from crossterm. Enhanced keyboard mode for IME.

---

### M5: `MemoryStore::append_memory` is not atomic
**File:** `awakened-memory/src/store.rs:100-104`

Read-modify-write without atomicity. Concurrent turns = one write overwrites other.

**Fix:** File-per-entry append strategy, or mutex at higher level.

---

### M6: `awakened_core` tight coupling to config + memory
**File:** `awakened-core/Cargo.toml`

Core depends on config + memory crates. Can't test turn loop in isolation.

**Fix:** Define traits for `ConfigProvider` and `MemoryStore` in core, inject implementations.

---

### M7: `poll_crossterm_event` spawns new blocking task every 50ms
**File:** `awakened-tui/src/tui.rs:22-30`

Every frame spawns `spawn_blocking`. Floods blocking thread pool (limit 512).

**Fix:** Dedicated input task with `tokio::select!`, or `crossterm::event::EventStream`.

---

### M8: `SharedConfig` with `ArcSwap` defined but never used
**File:** `awakened-config/src/lib.rs:49-67`

Hot-reload infrastructure built but `Runtime` takes `Arc<Config>` directly. Dead code.

**Fix:** Wire into `Runtime` or remove until needed.

---

## 🟡 Minor — Maintainability

### m1: Zero tests across all 10 crates
No `#[cfg(test)]` modules, no `tests/` directory. Single biggest risk.

---

### m2: Theme constants in `widgets.rs` never used
**File:** `awakened-tui/src/widgets.rs:12-20`

8 color constants from `DESIGN_SPEC.md` defined but TUI uses `Color::Cyan`, `Color::White`, etc. Dead code.

---

### m3: `awakened_plugins` crate has no consumers
Island crate. No other crate depends on it.

---

### m4: `async_trait` macro used — native async traits available
Rust 1.75+ supports native `async fn` in traits. `async_trait` adds compile time.

---

### m5: `thiserror` 1.0 — version 2.0 exists
2.0 offers improved error message formatting.

---

### m6: `execute_turn` ignores `tool_calls` parameter
**File:** `awakened-core/src/runtime.rs:261-273`

`_tool_calls` ignored. No tool-call → execute → replay loop support.

---

### m7: `SkillContext` is not `Send`
**File:** `awakened-skills/src/skill.rs:17-21`

Prevents passing across thread boundaries in async code.

---

### m8: Clippy: `sort_by` → `sort_by_key`
**File:** `awakened-memory/src/store.rs:73`

`sessions.sort_by(|a, b| b.updated_at.cmp(&a.updated_at))` → `sort_by_key(|b| std::cmp::Reverse(b.updated_at))`.

---

## 🟢 Positive Observations

- **Clean crate boundaries.** Single responsibility per crate. Dependency graph mostly acyclic.
- **Panic-safe TUI terminal restore.** Panic hook correctly restores raw mode — often forgotten.
- **Good error type design.** `thiserror` enums with descriptive variants across all crates.
- **Builder pattern on data types.** `TurnRequest::with_context()`, `MemoryEntry::with_importance()` — ergonomic API.
- **Comprehensive design documentation.** `DESIGN_SPEC.md`, `IMPLEMENTATION_PLAN.md`, `ARCHITECTURE.md`, `BENCHMARKS.md`.
- **Release profile optimization.** `lto = "fat"`, `opt-level = "z"`, `strip = "debuginfo"`, `panic = "abort"`.

---

## 🆕 R1: 75+ LLM Providers (ALL at Once, Debug Later)

**Research source:** OpenCode uses AI SDK + models.dev catalog for 75+ providers. We replicate in Rust — register ALL providers at once, debug individual ones later.

### Complete Provider Registry

| # | Provider ID | Display Name | API Type | Default Base URL | Auth |
|---|------------|-------------|----------|-----------------|------|
| 1 | `anthropic` | Anthropic | Native | `https://api.anthropic.com` | API Key |
| 2 | `openai` | OpenAI | OpenAI-compatible | `https://api.openai.com/v1` | API Key |
| 3 | `google` | Google (Gemini) | OpenAI-compatible | `https://generativelanguage.googleapis.com/v1beta/openai` | API Key |
| 4 | `groq` | Groq | OpenAI-compatible | `https://api.groq.com/openai/v1` | API Key |
| 5 | `openrouter` | OpenRouter | OpenAI-compatible | `https://openrouter.ai/api/v1` | API Key |
| 6 | `deepseek` | DeepSeek | OpenAI-compatible | `https://api.deepseek.com/v1` | API Key |
| 7 | `xai` | xAI (Grok) | OpenAI-compatible | `https://api.x.ai/v1` | API Key |
| 8 | `mistral` | Mistral | OpenAI-compatible | `https://api.mistral.ai/v1` | API Key |
| 9 | `together` | Together AI | OpenAI-compatible | `https://api.together.xyz/v1` | API Key |
| 10 | `fireworks` | Fireworks AI | OpenAI-compatible | `https://api.fireworks.ai/inference/v1` | API Key |
| 11 | `cerebras` | Cerebras | OpenAI-compatible | `https://api.cerebras.ai/v1` | API Key |
| 12 | `deepinfra` | Deep Infra | OpenAI-compatible | `https://api.deepinfra.com/v1/openai` | API Key |
| 13 | `baseten` | Baseten | OpenAI-compatible | `https://app.baseten.co` | API Key |
| 14 | `huggingface` | Hugging Face | OpenAI-compatible | `https://api-inference.huggingface.co` | API Key |
| 15 | `moonshot` | Moonshot AI | OpenAI-compatible | `https://api.moonshot.cn/v1` | API Key |
| 16 | `minimax` | MiniMax | OpenAI-compatible | `https://api.minimax.chat/v1` | API Key |
| 17 | `zai` | Z.AI (GLM) | OpenAI-compatible | `https://open.bigmodel.cn/api/paas/v4` | API Key |
| 18 | `venice` | Venice AI | OpenAI-compatible | `https://api.venice.ai/api/v1` | API Key |
| 19 | `302ai` | 302.AI | OpenAI-compatible | `https://api.302.ai/v1` | API Key |
| 20 | `nebius` | Nebius | OpenAI-compatible | `https://api.studio.nebius.ai/v1` | API Key |
| 21 | `ionet` | IO.NET | OpenAI-compatible | `https://cloud.ionet.com/v1` | API Key |
| 22 | `cortecs` | Cortecs | OpenAI-compatible | `https://api.cortecs.ai/v1` | API Key |
| 23 | `scaleway` | Scaleway | OpenAI-compatible | `https://api.scaleway.ai/v1` | API Key |
| 24 | `ovhcloud` | OVHcloud AI | OpenAI-compatible | `https://api.ovhcloud.ai/v1` | API Key |
| 25 | `stackit` | STACKIT | OpenAI-compatible | `https://api.stackit.cloud/v1` | API Key |
| 26 | `nvidia` | NVIDIA NIM | OpenAI-compatible | `https://integrate.api.nvidia.com/v1` | API Key |
| 27 | `azure` | Azure OpenAI | OpenAI-compatible | User-defined | API Key |
| 28 | `azure_cognitive` | Azure Cognitive | OpenAI-compatible | User-defined | API Key |
| 29 | `bedrock` | Amazon Bedrock | Native | N/A (AWS SDK) | IAM |
| 30 | `vertexai` | Google Vertex AI | Native | N/A (Google SDK) | IAM |
| 31 | `sap` | SAP AI Core | OpenAI-compatible | User-defined | OAuth |
| 32 | `github_copilot` | GitHub Copilot | OpenAI-compatible | `https://api.githubcopilot.com` | OAuth/Device |
| 33 | `gitlab_duo` | GitLab Duo | OpenAI-compatible | `https://api.duo.gitlab.com` | OAuth |
| 34 | `cloudflare` | Cloudflare AI Gateway | OpenAI-compatible | User-defined | API Key |
| 35 | `cloudflare_workers` | Cloudflare Workers AI | OpenAI-compatible | `https://api.cloudflare.com/client/v4/accounts` | API Key |
| 36 | `helicone` | Helicone | OpenAI-compatible | `https://oai.helicone.ai/v1` | API Key |
| 37 | `vercel` | Vercel AI Gateway | OpenAI-compatible | User-defined | API Key |
| 38 | `llmgateway` | LLM Gateway | OpenAI-compatible | User-defined | API Key |
| 39 | `zenmux` | ZenMux | OpenAI-compatible | User-defined | API Key |
| 40 | `digitalocean` | DigitalOcean | OpenAI-compatible | `https://api.digitalocean.com/v1/ai` | API Key |
| 41 | `frogbot` | FrogBot | OpenAI-compatible | User-defined | API Key |
| 42 | `atomic_chat` | Atomic Chat | OpenAI-compatible | User-defined | API Key |
| 43 | `opencode_zen` | OpenCode Zen | OpenAI-compatible | `https://zen.opencode.ai/v1` | API Key |
| 44 | `opencode_go` | OpenCode Go | OpenAI-compatible | `https://go.opencode.ai/v1` | API Key |
| 45 | `ollama` | Ollama (local) | OpenAI-compatible | `http://localhost:11434/v1` | None |
| 46 | `ollama_cloud` | Ollama Cloud | OpenAI-compatible | `https://ollama.com/api` | API Key |
| 47 | `lmstudio` | LM Studio (local) | OpenAI-compatible | `http://localhost:1234/v1` | None |
| 48 | `llamacpp` | llama.cpp (local) | OpenAI-compatible | `http://localhost:8080/v1` | None |
| 49 | `local_gguf` | Local GGUF (embedded) | Embedded | N/A | None |

### Provider Architecture

```rust
// crates/awakened-provider/src/lib.rs

/// One OpenAI-compatible implementation serves 40+ providers
pub struct OpenAiCompatibleProvider {
    client: reqwest::Client,
    base_url: String,
    api_key: Option<String>,
    headers: HashMap<String, String>,  // Provider-specific (anthropic-version, etc.)
}

/// Anthropic native (different API format: /v1/messages)
pub struct AnthropicProvider { ... }

/// AWS Bedrock native (invoke_model via AWS SDK)
pub struct BedrockProvider { ... }

/// Google Vertex AI native (Google SDK)
pub struct VertexProvider { ... }

/// Embedded llama.cpp (runs in-process)
pub struct LocalGgufProvider { ... }

/// Registry — all providers registered at startup
pub struct ProviderRegistry {
    providers: HashMap<String, ProviderDefinition>,
}
```

### Config Example

```toml
# awakened.toml — pick ONE provider, all are registered
[agent]
provider = "nvidia"
model = "meta/llama-3.1-70b-instruct"

# API keys from environment (never stored in config)
# OPENAI_API_KEY, ANTHROPIC_API_KEY, NVIDIA_API_KEY, etc.
```

---

## 🆕 R2: Hardware Detection + Resource Monitor (CRITICAL — jcode-Inspired)

**Research source:** jcode achieves ~28MB idle, 0.3% CPU, 14ms startup using:
- `tikv-jemallocator` — reduces memory fragmentation for long-running server
- `sysinfo` — cross-platform CPU/RAM/process monitoring
- Shared server + lightweight clients — one daemon, many thin TUI clients
- Unix socket communication — no TCP overhead
- Hot reload via `exec()` — same PID, same socket path
- No complex GPU detection — simple, effective, cross-platform

### Architecture: Shared Server + Lightweight Clients (jcode Pattern)

```
┌─────────────────────────────────────────────────────────────┐
│ SERVER (daemon) — ~30 MB                                    │
│ awakened serve                                              │
│ ├── Unix socket: $TMPDIR/awakened.sock                      │
│ ├── Provider pool (shared across sessions)                  │
│ ├── MCP pool (shared across sessions)                       │
│ ├── Memory store (shared, deduplicated)                     │
│ ├── Swarm coordinator (multi-agent conflict detection)      │
│ └── Sessions:                                               │
│     ├── 🦊 fox (active)                                     │
│     ├── 🐻 bear (active)                                    │
│     └── 🦉 owl (idle)                                       │
└─────────────────────────────────────────────────────────────┘
         ▲                    ▲                    ▲
         │ Unix socket        │ Unix socket        │ Unix socket
         ▼                    ▼                    ▼
┌──────────────┐    ┌──────────────┐    ┌──────────────┐
│ Client 1 TUI │    │ Client 2 TUI │    │ Client 3 TUI │
│ ~15 MB each  │    │ ~15 MB each  │    │ ~15 MB each  │
└──────────────┘    └──────────────┘    └──────────────┘
```

**Key insight:** jcode's memory efficiency comes from **shared server state**. Each client is a thin TUI renderer (~15 MB). The server holds all heavy state (provider connections, memory graph, tool registry). 10 sessions = 1 server (30 MB) + 10 clients (150 MB) = 180 MB total vs jcode's 117 MB. Our target: <90 MB.

### New Crate: `awakened-monitor`

```toml
# crates/awakened-monitor/Cargo.toml
[package]
name = "awakened-monitor"
version.workspace = true
edition.workspace = true

[dependencies]
sysinfo = "0.33"           # Cross-platform CPU/RAM/process info
num_cpus = "1.17"          # CPU core count

# jemalloc for memory efficiency (optional, enabled in release)
tikv-jemallocator = { version = "0.6", optional = true, features = ["unprefixed_malloc_on_supported_platforms"] }
tikv-jemalloc-ctl = { version = "0.6", optional = true }

# Optional GPU monitoring (feature-gated, runtime detection)
[target.'cfg(any(target_os = "linux", target_os = "windows"))'.dependencies]
nvml-wrapper = { version = "0.10", optional = true }

[features]
jemalloc = ["dep:tikv-jemallocator", "dep:tikv-jemalloc-ctl"]
nvidia = ["nvml-wrapper"]
default = []
```

### Hardware Detection (jcode-Style: Simple, Fast, Cross-Platform)

```rust
// crates/awakened-monitor/src/hardware.rs

use sysinfo::{System, CpuRefreshKind, MemoryRefreshKind, RefreshKind};

/// One-time hardware snapshot at startup. Cached forever.
#[derive(Debug, Clone)]
pub struct HardwareProfile {
    pub cpu_name: String,
    pub cpu_physical_cores: usize,
    pub cpu_logical_cores: usize,
    pub total_memory_gb: f64,
    pub gpus: Vec<GpuInfo>,
    pub os_name: String,
    pub arch: String,
}

#[derive(Debug, Clone)]
pub struct GpuInfo {
    pub name: String,
    pub vendor: GpuVendor,
    pub memory_gb: f64,
    pub backend: GpuBackend,
}

#[derive(Debug, Clone, PartialEq)]
pub enum GpuVendor { Nvidia, Amd, Intel, Apple, Unknown }

#[derive(Debug, Clone, PartialEq)]
pub enum GpuBackend { Cuda, Rocm, Metal, DirectML, Vulkan, None }

impl HardwareProfile {
    /// Detect hardware once at startup. <5ms target.
    pub fn detect() -> Self {
        let mut sys = System::new_with_specifics(
            RefreshKind::nothing()
                .with_cpu(CpuRefreshKind::new())
                .with_memory(MemoryRefreshKind::new())
        );
        sys.refresh_cpu_specifics(CpuRefreshKind::new());
        sys.refresh_memory();

        let cpu_name = sys.cpus().first()
            .map(|c| c.brand().to_string())
            .unwrap_or_else(|| "Unknown CPU".into());

        let physical_cores = sys.physical_core_count()
            .unwrap_or_else(|| num_cpus::get());

        let logical_cores = num_cpus::get();

        let total_memory_gb = sys.total_memory() as f64 / (1024.0 * 1024.0 * 1024.0);

        // GPU detection: cascade through backends, collect ALL found
        // Priority: NVML → nvidia-smi → sysfs → Metal → WMI
        let gpus = Self::detect_gpus();

        Self {
            cpu_name,
            cpu_physical_cores: physical_cores,
            cpu_logical_cores: logical_cores,
            total_memory_gb,
            gpus,
            os_name: format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
            arch: std::env::consts::ARCH.to_string(),
        }
    }

    /// GPU detection cascade — fast, non-blocking, graceful fallback
    fn detect_gpus() -> Vec<GpuInfo> {
        let mut gpus = Vec::new();

        // 1. NVIDIA via NVML (Linux + Windows, most reliable)
        #[cfg(feature = "nvidia")]
        if let Ok(nvml_gpus) = Self::detect_nvidia_nvml() {
            gpus.extend(nvml_gpus);
        }

        // 2. NVIDIA via nvidia-smi (fallback, works without NVML feature)
        if gpus.is_empty() {
            if let Ok(smi_gpus) = Self::detect_nvidia_smi() {
                gpus.extend(smi_gpus);
            }
        }

        // 3. AMD via rocm-smi (Linux only)
        #[cfg(target_os = "linux")]
        if let Ok(amd_gpus) = Self::detect_amd_rocm() {
            gpus.extend(amd_gpus);
        }

        // 4. Linux sysfs (works without ROCm/NVML, reads /sys/class/drm)
        #[cfg(target_os = "linux")]
        if let Ok(sysfs_gpus) = Self::detect_sysfs_gpus() {
            gpus.extend(sysfs_gpus);
        }

        // 5. Apple Metal (macOS only)
        #[cfg(target_os = "macos")]
        if let Ok(metal_gpu) = Self::detect_apple_metal() {
            gpus.push(metal_gpu);
        }

        // 6. Windows WMI fallback (AMD/Intel on Windows)
        #[cfg(target_os = "windows")]
        if gpus.is_empty() {
            if let Ok(wmi_gpus) = Self::detect_windows_wmi() {
                gpus.extend(wmi_gpus);
            }
        }

        gpus
    }

    /// NVIDIA via NVML — most reliable, exact VRAM + utilization
    #[cfg(feature = "nvidia")]
    fn detect_nvidia_nvml() -> Result<Vec<GpuInfo>, Box<dyn std::error::Error>> {
        use nvml_wrapper::Nvml;
        let nvml = Nvml::init()?;
        let device_count = nvml.device_count()?;
        let mut gpus = Vec::new();

        for i in 0..device_count {
            let device = nvml.device_by_index(i)?;
            let name = device.name()?;
            let memory = device.memory_info()?;
            let memory_gb = memory.total as f64 / (1024.0 * 1024.0 * 1024.0);

            gpus.push(GpuInfo {
                name,
                vendor: GpuVendor::Nvidia,
                memory_gb,
                backend: GpuBackend::Cuda,
            });
        }

        Ok(gpus)
    }

    /// NVIDIA via nvidia-smi — works without NVML feature flag
    fn detect_nvidia_smi() -> Result<Vec<GpuInfo>, Box<dyn std::error::Error>> {
        let output = std::process::Command::new("nvidia-smi")
            .args(["--query-gpu=name,memory.total", "--format=csv,noheader,nounits"])
            .output()?;

        if !output.status.success() {
            return Err("nvidia-smi failed".into());
        }

        let text = String::from_utf8(output.stdout)?;
        let mut gpus = Vec::new();

        for line in text.lines() {
            let parts: Vec<&str> = line.split(',').collect();
            if parts.len() >= 2 {
                let name = parts[0].trim().to_string();
                let memory_mb: f64 = parts[1].trim().parse().unwrap_or(0.0);

                gpus.push(GpuInfo {
                    name,
                    vendor: GpuVendor::Nvidia,
                    memory_gb: memory_mb / 1024.0,
                    backend: GpuBackend::Cuda,
                });
            }
        }

        Ok(gpus)
    }

    /// Linux sysfs GPU detection — works without any GPU drivers installed
    #[cfg(target_os = "linux")]
    fn detect_sysfs_gpus() -> Result<Vec<GpuInfo>, Box<dyn std::error::Error>> {
        use std::fs;
        let mut gpus = Vec::new();

        if let Ok(entries) = fs::read_dir("/sys/class/drm") {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let name_str = name.to_string_lossy();
                if !name_str.starts_with("card") || name_str.contains('-') {
                    continue;
                }

                let card_path = entry.path();
                let vendor_path = card_path.join("device/vendor");
                if let Ok(vendor_id) = fs::read_to_string(&vendor_path) {
                    let vendor_id = vendor_id.trim().to_lowercase();
                    let (vendor, backend) = match vendor_id.as_str() {
                        "0x10de" => (GpuVendor::Nvidia, GpuBackend::Cuda),
                        "0x1002" => (GpuVendor::Amd, GpuBackend::Rocm),
                        "0x8086" => (GpuVendor::Intel, GpuBackend::Vulkan),
                        _ => (GpuVendor::Unknown, GpuBackend::None),
                    };

                    let vram_path = card_path.join("device/mem_info_vram_total");
                    let memory_gb = if let Ok(vram_bytes) = fs::read_to_string(&vram_path) {
                        vram_bytes.trim().parse::<f64>().unwrap_or(0.0) / (1024.0 * 1024.0 * 1024.0)
                    } else { 0.0 };

                    gpus.push(GpuInfo {
                        name: format!("GPU ({})", vendor_id),
                        vendor,
                        memory_gb,
                        backend,
                    });
                }
            }
        }

        Ok(gpus)
    }

    /// Apple Metal detection (macOS)
    #[cfg(target_os = "macos")]
    fn detect_apple_metal() -> Result<GpuInfo, Box<dyn std::error::Error>> {
        // Use sysctl hw.model to detect Apple Silicon
        let output = std::process::Command::new("sysctl")
            .arg("-n")
            .arg("hw.model")
            .output()?;

        let chip = String::from_utf8(output.stdout)?.trim().to_string();
        let is_apple_silicon = chip.starts_with("arm64") || chip.contains("Apple");

        if is_apple_silicon {
            // Apple Silicon has unified memory — GPU shares system RAM
            let mut sys = System::new_with_specifics(
                RefreshKind::nothing().with_memory(MemoryRefreshKind::new())
            );
            sys.refresh_memory();
            let memory_gb = sys.total_memory() as f64 / (1024.0 * 1024.0 * 1024.0);

            Ok(GpuInfo {
                name: chip,
                vendor: GpuVendor::Apple,
                memory_gb,
                backend: GpuBackend::Metal,
            })
        } else {
            Err("Not Apple Silicon".into())
        }
    }

    /// Windows WMI fallback
    #[cfg(target_os = "windows")]
    fn detect_windows_wmi() -> Result<Vec<GpuInfo>, Box<dyn std::error::Error>> {
        // Use wmi crate to query Win32_VideoController
        // Returns name, adapter RAM, driver version
        // Simplified — full implementation uses wmi crate
        Ok(vec![])
    }
}
```

### Resource Monitor (Continuous, Low-Overhead — <0.2% CPU)

```rust
// crates/awakened-monitor/src/resource.rs

use sysinfo::{System, RefreshKind, CpuRefreshKind, MemoryRefreshKind};

/// Current resource usage snapshot
#[derive(Debug, Clone)]
pub struct ResourceSnapshot {
    pub cpu_percent: f32,
    pub memory_used_gb: f64,
    pub memory_total_gb: f64,
    pub memory_percent: f32,
    pub gpu_percent: Option<f32>,
    pub gpu_memory_used_gb: Option<f64>,
    pub gpu_memory_total_gb: Option<f64>,
    pub awakened_process_memory_mb: f64,
}

/// Resource monitor — polls system stats at configurable interval
/// Cached to avoid sysinfo overhead. Target: <0.2% CPU at idle.
pub struct ResourceMonitor {
    snapshot_cache: std::sync::Mutex<Option<(ResourceSnapshot, std::time::Instant)>>,
    cache_ttl_secs: u64,
}

impl ResourceMonitor {
    pub fn new(cache_ttl_secs: u64) -> Self {
        Self {
            snapshot_cache: std::sync::Mutex::new(None),
            cache_ttl_secs,
        }
    }

    /// Get current resource snapshot (cached to avoid sysinfo overhead)
    pub fn snapshot(&self) -> ResourceSnapshot {
        // Check cache first
        {
            let cache = self.snapshot_cache.lock().unwrap();
            if let Some((snap, timestamp)) = cache.as_ref() {
                if timestamp.elapsed().as_secs() < self.cache_ttl_secs {
                    return snap.clone();
                }
            }
        }

        // Refresh system info (lightweight — only CPU usage + memory)
        let mut sys = System::new_with_specifics(
            RefreshKind::nothing()
                .with_cpu(CpuRefreshKind::cpu_usage())
                .with_memory(MemoryRefreshKind::everything())
                .with_processes()
        );
        sys.refresh_all();

        // Get our process memory
        let awakened_memory_mb = sys.process(sysinfo::get_current_pid().unwrap())
            .map(|p| p.memory() as f64 / (1024.0 * 1024.0))
            .unwrap_or(0.0);

        let cpu_percent = sys.global_cpu_usage();
        let memory_used_gb = sys.used_memory() as f64 / (1024.0 * 1024.0 * 1024.0);
        let memory_total_gb = sys.total_memory() as f64 / (1024.0 * 1024.0 * 1024.0);
        let memory_percent = (sys.used_memory() as f32 / sys.total_memory() as f32) * 100.0;

        // GPU usage (if NVML available)
        let (gpu_percent, gpu_mem_used, gpu_mem_total) = self.get_gpu_usage();

        let snapshot = ResourceSnapshot {
            cpu_percent,
            memory_used_gb,
            memory_total_gb,
            memory_percent,
            gpu_percent,
            gpu_memory_used_gb: gpu_mem_used,
            gpu_memory_total_gb: gpu_mem_total,
            awakened_process_memory_mb: awakened_memory_mb,
        };

        // Update cache
        {
            let mut cache = self.snapshot_cache.lock().unwrap();
            *cache = Some((snapshot.clone(), std::time::Instant::now()));
        }

        snapshot
    }

    fn get_gpu_usage(&self) -> (Option<f32>, Option<f64>, Option<f64>) {
        #[cfg(feature = "nvidia")]
        {
            if let Ok(nvml) = nvml_wrapper::Nvml::init() {
                if let Ok(device) = nvml.device_by_index(0) {
                    if let Ok(util) = device.utilization_rates() {
                        let gpu_pct = util.gpu as f32;
                        if let Ok(mem_info) = device.memory_info() {
                            let mem_used = mem_info.used as f64 / (1024.0 * 1024.0 * 1024.0);
                            let mem_total = mem_info.total as f64 / (1024.0 * 1024.0 * 1024.0);
                            return (Some(gpu_pct), Some(mem_used), Some(mem_total));
                        }
                        return (Some(gpu_pct), None, None);
                    }
                }
            }
        }
        (None, None, None)
    }
}
```

### Safety Limits + Auto-Throttle (Never Crash User's Machine)

```rust
// crates/awakened-monitor/src/safety.rs

#[derive(Debug, Clone)]
pub struct SafetyLimits {
    pub max_cpu_percent: f32,          // Default: 85%
    pub max_memory_percent: f32,       // Default: 85%
    pub max_gpu_percent: f32,          // Default: 90%
    pub max_gpu_memory_percent: f32,   // Default: 90%
    pub min_free_ram_gb: f64,          // Default: 2.0 GB
    pub min_free_vram_gb: f64,         // Default: 0.5 GB
}

#[derive(Debug, Clone, PartialEq)]
pub enum SafetyStatus {
    Safe,
    Warning { cpu_percent: f32, memory_percent: f32, gpu_percent: Option<f32> },
    Critical { reason: String, retry_after_secs: u64 },
}

impl SafetyLimits {
    pub fn check(&self, snapshot: &ResourceSnapshot) -> SafetyStatus {
        let free_ram_gb = snapshot.memory_total_gb - snapshot.memory_used_gb;
        let free_vram_gb = snapshot.gpu_memory_total_gb
            .map(|total| total - snapshot.gpu_memory_used_gb.unwrap_or(0.0))
            .unwrap_or(f64::MAX);

        // Critical: hard limits exceeded
        if snapshot.cpu_percent > self.max_cpu_percent {
            return SafetyStatus::Critical {
                reason: format!("CPU at {:.1}% (limit: {:.1}%)", snapshot.cpu_percent, self.max_cpu_percent),
                retry_after_secs: 10,
            };
        }
        if snapshot.memory_percent > self.max_memory_percent {
            return SafetyStatus::Critical {
                reason: format!("Memory at {:.1}% (limit: {:.1}%)", snapshot.memory_percent, self.max_memory_percent),
                retry_after_secs: 10,
            };
        }
        if free_ram_gb < self.min_free_ram_gb {
            return SafetyStatus::Critical {
                reason: format!("Only {:.1}GB RAM free (min: {:.1}GB)", free_ram_gb, self.min_free_ram_gb),
                retry_after_secs: 15,
            };
        }
        if let Some(gpu_pct) = snapshot.gpu_percent {
            if gpu_pct > self.max_gpu_percent {
                return SafetyStatus::Critical {
                    reason: format!("GPU at {:.1}% (limit: {:.1}%)", gpu_pct, self.max_gpu_percent),
                    retry_after_secs: 10,
                };
            }
        }
        if free_vram_gb < self.min_free_vram_gb {
            return SafetyStatus::Critical {
                reason: format!("Only {:.1}GB VRAM free (min: {:.1}GB)", free_vram_gb, self.min_free_vram_gb),
                retry_after_secs: 10,
            };
        }

        // Warning: approaching limits
        if snapshot.cpu_percent > self.max_cpu_percent * 0.8
            || snapshot.memory_percent > self.max_memory_percent * 0.8
        {
            return SafetyStatus::Warning {
                cpu_percent: snapshot.cpu_percent,
                memory_percent: snapshot.memory_percent,
                gpu_percent: snapshot.gpu_percent,
            };
        }

        SafetyStatus::Safe
    }
}
```

### Memory Leak Prevention

```rust
// crates/awakened-monitor/src/leak_guard.rs

pub struct LeakGuard {
    baseline_memory_mb: f64,
    max_memory_mb: f64,
    check_interval_secs: u64,
    last_check: std::time::Instant,
    growth_rate_mb_per_hour: f64,
    samples: Vec<(std::time::Instant, f64)>,
}

impl LeakGuard {
    pub fn new(max_memory_mb: f64) -> Self {
        Self {
            baseline_memory_mb: 0.0,
            max_memory_mb,
            check_interval_secs: 30,
            last_check: std::time::Instant::now(),
            growth_rate_mb_per_hour: 0.0,
            samples: Vec::with_capacity(100),
        }
    }

    pub fn set_baseline(&mut self, memory_mb: f64) {
        self.baseline_memory_mb = memory_mb;
    }

    pub fn check(&mut self, current_memory_mb: f64) -> LeakStatus {
        let now = std::time::Instant::now();
        if now.duration_since(self.last_check).as_secs() < self.check_interval_secs {
            return LeakStatus::Ok;
        }
        self.last_check = now;
        self.samples.push((now, current_memory_mb));
        if self.samples.len() > 100 { self.samples.remove(0); }

        // Calculate growth rate
        if self.samples.len() >= 2 {
            let first = &self.samples[0];
            let last = self.samples.last().unwrap();
            let elapsed_hours = last.0.duration_since(first.0).as_secs_f64() / 3600.0;
            if elapsed_hours > 0.0 {
                self.growth_rate_mb_per_hour = (last.1 - first.1) / elapsed_hours;
            }
        }

        // Hard limit
        if current_memory_mb > self.max_memory_mb {
            return LeakStatus::Critical {
                current_mb: current_memory_mb,
                max_mb: self.max_memory_mb,
                action: "Restart required — memory exceeds hard limit",
            };
        }

        // Growth rate >50MB/hr = likely leak
        if self.growth_rate_mb_per_hour > 50.0 {
            return LeakStatus::Warning {
                current_mb: current_memory_mb,
                growth_rate: self.growth_rate_mb_per_hour,
                action: "Memory growing rapidly — possible leak",
            };
        }

        LeakStatus::Ok
    }
}

pub enum LeakStatus {
    Ok,
    Warning { current_mb: f64, growth_rate: f64, action: &'static str },
    Critical { current_mb: f64, max_mb: f64, action: &'static str },
}
```

### TUI Monitor Panel

```rust
// crates/awakened-tui/src/monitor.rs

/// Resource monitor panel — toggleable overlay (press M to show/hide)
/// Renders CPU/RAM/GPU gauges with green/yellow/red status colors
pub struct MonitorPanel {
    cpu_history: Vec<f32>,    // Last 60 samples
    memory_history: Vec<f32>,
    max_history: usize,
}

impl MonitorPanel {
    pub fn update(&mut self, snapshot: &ResourceSnapshot) {
        self.cpu_history.push(snapshot.cpu_percent);
        self.memory_history.push(snapshot.memory_percent);
        if self.cpu_history.len() > self.max_history {
            self.cpu_history.remove(0);
            self.memory_history.remove(0);
        }
    }

    pub fn render(&self, f: &mut Frame, area: Rect, snapshot: &ResourceSnapshot, safety: &SafetyStatus, hardware: &HardwareProfile) {
        // Gauges: CPU, Memory, GPU (if available), Process Memory, Safety Status
        // Green <60%, Yellow 60-80%, Red >80%
        // ... (full rendering code in implementation)
    }
}
```

---

## 🆕 R3: Localhost Security (Prevent Hijacking)

**Problem:** Local server listening on `127.0.0.1` can be hijacked if:
- Another process binds to the same port before us
- Malicious local process connects to our Unix socket
- DNS rebinding attacks redirect `localhost` to external IP
- SSRF via browser accessing local endpoints

### Security Measures

```rust
// 1. Unix socket with file permissions (not TCP)
// Only the owning user can connect
#[cfg(unix)]
fn create_secure_socket(path: &Path) -> std::io::Result<UnixListener> {
    // Remove stale socket
    let _ = std::fs::remove_file(path);

    let listener = UnixListener::bind(path)?;

    // Set permissions: owner read/write only (0600)
    use std::os::unix::fs::PermissionsExt;
    let mut perms = std::fs::metadata(path)?.permissions();
    perms.set_mode(0o600);
    std::fs::set_permissions(path, perms)?;

    Ok(listener)
}

// 2. Cookie-based authentication for socket connections
// Server generates random cookie at startup, clients must present it
pub struct ServerCookie {
    token: String,  // 32-byte random hex
}

impl ServerCookie {
    pub fn new() -> Self {
        use rand::Rng;
        let mut rng = rand::thread_rng();
        let bytes: [u8; 32] = rng.gen();
        Self {
            token: bytes.iter().map(|b| format!("{:02x}", b)).collect(),
        }
    }

    /// Write cookie to file in $TMPDIR (accessible only to owner)
    pub fn write_to_disk(&self, path: &Path) -> std::io::Result<()> {
        std::fs::write(path, &self.token)
    }

    /// Read cookie from disk
    pub fn read_from_disk(path: &Path) -> std::io::Result<Self> {
        let token = std::fs::read_to_string(path)?;
        Ok(Self { token })
    }
}

// 3. Port binding race condition prevention
// Use SO_EXCLUSIVEADDRUSE (Windows) or SO_REUSEPORT (Unix) carefully
fn bind_exclusive(addr: &str) -> std::io::Result<TcpListener> {
    let socket = Socket2::Socket::new(
        Domain::IPV4,
        Type::STREAM,
        Some(Protocol::TCP),
    )?;

    #[cfg(unix)]
    socket.set_reuse_port(false)?;  // No sharing

    #[cfg(windows)]
    socket.set_exclusive_address_use(true)?;  // Windows exclusive

    socket.set_nonblocking(true)?;
    socket.bind(&addr.parse::<SocketAddr>()?.into())?;
    socket.listen(128)?;

    Ok(TcpListener::from_std(socket.into()))
}

// 4. Request origin validation (for HTTP server)
fn validate_origin(headers: &HeaderMap) -> Result<(), StatusCode> {
    // Reject requests with Origin header pointing to external domains
    if let Some(origin) = headers.get("Origin") {
        let origin_str = origin.to_str().unwrap_or("");
        if !origin_str.starts_with("http://localhost")
            && !origin_str.starts_with("http://127.0.0.1")
            && !origin_str.starts_with("http://[::1]")
        {
            return Err(StatusCode::FORBIDDEN);
        }
    }
    Ok(())
}

// 5. Rate limiting on local server
// Prevent abuse from malicious local processes
use tower::ServiceBuilder;
use tower_http::limit::RequestBodyLimitLayer;

let app = Router::new()
    .route("/health", get(handlers::health))
    .route("/sessions", get(handlers::list_sessions))
    .layer(ServiceBuilder::new()
        .layer(RequestBodyLimitLayer::new(10 * 1024 * 1024))  // 10MB max
        .layer(ConcurrencyLimitLayer::new(100))               // 100 concurrent
    );
```

### Config Integration

```toml
# awakened.toml

[server]
# Unix socket (default, most secure)
transport = "unix"
socket_path = "~/.awakened/awakened.sock"

# OR TCP (less secure, for remote access)
# transport = "tcp"
# host = "127.0.0.1"  # NEVER use 0.0.0.0
# port = 8080

[security]
# Cookie-based auth for socket connections
cookie_auth = true

# Rate limiting
max_concurrent_requests = 100
max_request_body_mb = 10

# Origin validation (HTTP only)
validate_origin = true
```

---

## 🆕 R4: Swarm Architecture (Multi-Agent Collaboration)

**Research source:** jcode's swarm mode — spawn 2+ agents in same repo, server manages conflicts automatically. Agents DM, broadcast, or repo-target message. Server detects file changes and notifies affected agents.

### Swarm Design

```
┌─────────────────────────────────────────────────────────────┐
│ SERVER — Swarm Coordinator                                  │
│                                                             │
│  Swarm: "my-project"                                        │
│  ├── 🦊 fox (agent) — editing src/auth.rs                  │
│  ├── 🐻 bear (agent) — editing src/api.rs                  │
│  └── 🦉 owl (agent) — editing src/db.rs                    │
│                                                             │
│  Conflict Detection:                                        │
│  ├── File touch tracking (which agent read which file)     │
│  ├── Change notifications (agent A edits → notify agent B) │
│  └── Auto-resolution (agent B checks diff, decides)        │
│                                                             │
│  Messaging:                                                 │
│  ├── DM: fox → bear ("I changed the auth interface")       │
│  ├── Repo broadcast: all agents in my-project              │
│  └── Global broadcast: all agents on server                │
│                                                             │
│  Plan Management:                                           │
│  ├── Coordinator creates plan, assigns tasks               │
│  ├── Agents propose plan updates                           │
│  └── Coordinator approves/rejects                          │
└─────────────────────────────────────────────────────────────┘
```

### Swarm Implementation

```rust
// crates/awakened-swarm/src/lib.rs (NEW CRATE)

/// Swarm coordinator — manages multi-agent collaboration
pub struct SwarmManager {
    swarms: HashMap<String, Swarm>,
    file_registry: FileRegistry,  // Tracks which agent read/edited which file
    message_bus: MessageBus,       // Inter-agent messaging
}

/// A swarm = group of agents working on same repo
pub struct Swarm {
    pub id: String,
    pub repo_path: PathBuf,
    pub agents: HashMap<Uuid, SwarmAgent>,
    pub plan: SwarmPlan,
    pub coordinator_id: Option<Uuid>,
}

/// Agent in a swarm
pub struct SwarmAgent {
    pub id: Uuid,
    pub session_id: String,
    pub name: String,
    pub state: AgentState,
    pub files_read: HashSet<PathBuf>,
    pub files_edited: HashSet<PathBuf>,
}

/// File registry — tracks file access for conflict detection
pub struct FileRegistry {
    /// file_path → set of agent IDs that have read it
    readers: HashMap<PathBuf, HashSet<Uuid>>,
    /// file_path → agent ID that last edited it
    editors: HashMap<PathBuf, Uuid>,
}

impl FileRegistry {
    /// Record that an agent read a file
    pub fn record_read(&mut self, agent_id: Uuid, file: PathBuf) {
        self.readers.entry(file).or_default().insert(agent_id);
    }

    /// Record that an agent edited a file — returns list of agents to notify
    pub fn record_edit(&mut self, agent_id: Uuid, file: PathBuf) -> Vec<Uuid> {
        let readers = self.readers.get(&file).cloned().unwrap_or_default();
        self.editors.insert(file.clone(), agent_id);

        // Notify all agents that read this file (except the editor)
        readers.into_iter()
            .filter(|r| *r != agent_id)
            .collect()
    }
}

/// Inter-agent messaging
pub struct MessageBus {
    channels: HashMap<String, Vec<Uuid>>,  // channel_name → agent IDs
    queues: HashMap<Uuid, VecDeque<SwarmMessage>>,  // agent_id → message queue
}

#[derive(Clone)]
pub enum SwarmMessage {
    DirectMessage { from: Uuid, to: Uuid, content: String },
    RepoBroadcast { from: Uuid, content: String },
    GlobalBroadcast { from: Uuid, content: String },
    FileChangeNotification { file: PathBuf, editor: Uuid, diff: String },
    PlanUpdate { plan: SwarmPlan },
    LifecycleEvent { agent_id: Uuid, event: AgentLifecycleEvent },
}

/// Swarm plan — managed by coordinator
pub struct SwarmPlan {
    pub id: String,
    pub tasks: Vec<PlanTask>,
    pub status: PlanStatus,
}

pub struct PlanTask {
    pub id: String,
    pub description: String,
    pub assigned_to: Option<Uuid>,
    pub status: TaskStatus,
    pub dependencies: Vec<String>,
}
```

### Server Integration (Conflict Detection)

```rust
// crates/awakened-server/src/swarm_handler.rs

impl ServerRuntime {
    /// Called when an agent edits a file
    pub async fn on_file_edit(
        &self,
        agent_id: Uuid,
        file_path: PathBuf,
        diff: String,
    ) -> Result<()> {
        let swarm = self.get_swarm_for_agent(agent_id)?;

        // Record edit, get list of agents to notify
        let agents_to_notify = swarm.file_registry.record_edit(agent_id, file_path.clone());

        // Send file change notifications
        for target_id in agents_to_notify {
            let msg = SwarmMessage::FileChangeNotification {
                file: file_path.clone(),
                editor: agent_id,
                diff: diff.clone(),
            };
            swarm.message_bus.send(target_id, msg).await?;
        }

        Ok(())
    }

    /// Called when an agent reads a file
    pub async fn on_file_read(&self, agent_id: Uuid, file_path: PathBuf) -> Result<()> {
        let swarm = self.get_swarm_for_agent(agent_id)?;
        swarm.file_registry.record_read(agent_id, file_path);
        Ok(())
    }
}
```

---

## 🆕 R5: MCP Support (Model Context Protocol)

**Research source:** Official MCP Rust SDK (`rmcp` v0.16.0). jcode uses `~/.jcode/mcp.json` for global + project-local MCP servers, compatible with `.claude/mcp.json`.

### MCP Implementation

```rust
// crates/awakened-mcp/src/lib.rs (NEW CRATE)

use rmcp::{McpClientManager, McpServerConfig};

/// MCP client manager — connects to MCP servers, proxies tools
pub struct McpManager {
    clients: McpClientManager,
    proxy_tools: Vec<McpProxyTool>,
}

impl McpManager {
    /// Load MCP config from global + project-local files
    pub async fn load_config(&mut self) -> Result<()> {
        // Global: ~/.awakened/mcp.json
        // Project: .awakened/mcp.json
        // Fallback: .claude/mcp.json
        let configs = self.find_mcp_configs()?;

        for config in configs {
            match config.transport {
                McpTransport::Stdio { command, args, env } => {
                    self.clients.connect(&McpServerConfig::stdio(
                        &config.name, &command
                    ).with_args(args).with_env(env)).await?;
                }
                McpTransport::Http { url, headers } => {
                    self.clients.connect(&McpServerConfig::http(
                        &config.name, &url
                    ).with_headers(headers)).await?;
                }
            }
        }

        // Create proxy tools to register with agent's tool registry
        self.proxy_tools = self.clients.create_proxy_tools().await;

        Ok(())
    }

    /// Get all MCP tools as awakened Tool implementations
    pub fn get_tools(&self) -> Vec<Box<dyn Tool>> {
        self.proxy_tools.iter()
            .map(|t| t.as_boxed_tool())
            .collect()
    }
}

/// MCP config (compatible with .claude/mcp.json format)
#[derive(Deserialize)]
pub struct McpConfig {
    pub servers: HashMap<String, McpServerConfig>,
}

#[derive(Deserialize)]
#[serde(tag = "transport", rename_all = "lowercase")]
pub enum McpTransport {
    Stdio {
        command: String,
        args: Vec<String>,
        #[serde(default)]
        env: HashMap<String, String>,
    },
    Http {
        url: String,
        #[serde(default)]
        headers: HashMap<String, String>,
    },
}
```

### Config Example

```json
// ~/.awakened/mcp.json (global)
{
  "servers": {
    "filesystem": {
      "command": "npx",
      "args": ["-y", "@anthropic/mcp-server-filesystem", "/workspace"],
      "transport": "stdio"
    },
    "github": {
      "command": "npx",
      "args": ["-y", "@modelcontextprotocol/server-github"],
      "transport": "stdio",
      "env": { "GITHUB_PERSONAL_ACCESS_TOKEN": "${GITHUB_TOKEN}" }
    }
  }
}
```

---

## 🆕 R6: Self-Dev Mode + Hot Reload

**Research source:** jcode's self-dev mode — agent modifies its own source code, builds, tests, hot-reloads binary. Canary deploy with auto-rollback on crash.

### Self-Dev Architecture

```rust
// crates/awakened-selfdev/src/lib.rs (NEW CRATE)

/// Self-dev mode — agent can modify, build, and reload itself
pub struct SelfDevManager {
    repo_path: PathBuf,
    last_stable_binary: PathBuf,
    canary_binary: PathBuf,
    build_script: String,
}

impl SelfDevManager {
    /// Check if we're running inside our own repo
    pub fn detect_self_dev_mode() -> bool {
        // Check if current directory contains Cargo.toml with name = "awakened"
        // and .git directory exists
        let cargo_toml = Path::new("Cargo.toml");
        let git_dir = Path::new(".git");
        cargo_toml.exists() && git_dir.exists()
    }

    /// Build the canary binary
    pub async fn build_canary(&self) -> Result<PathBuf> {
        let output = tokio::process::Command::new("cargo")
            .args(["build", "--release", "-p", "awakened", "--bin", "awakened"])
            .current_dir(&self.repo_path)
            .output()
            .await?;

        if !output.status.success() {
            return Err(SelfDevError::BuildFailed(
                String::from_utf8_lossy(&output.stderr).to_string()
            ).into());
        }

        let canary = self.repo_path.join("target/release/awakened");
        Ok(canary)
    }

    /// Hot reload — exec into new binary, same socket path
    pub async fn hot_reload(&self) -> Result<()> {
        let canary = self.build_canary().await?;

        // Test canary first
        let test_output = tokio::process::Command::new(&canary)
            .arg("--version")
            .output()
            .await?;

        if !test_output.status.success() {
            return Err(SelfDevError::CanaryTestFailed.into());
        }

        // Save current binary as stable
        std::fs::copy(&self.last_stable_binary, &self.canary_binary)?;

        // Exec into new binary (same PID, same socket)
        // On Unix: exec() replaces current process
        // On Windows: spawn new process, kill old one
        self.exec_new_binary(&canary).await
    }

    /// Auto-rollback if canary crashes
    pub fn rollback(&self) -> Result<()> {
        if self.canary_binary.exists() {
            std::fs::copy(&self.canary_binary, &self.last_stable_binary)?;
            tracing::info!("Rolled back to last stable binary");
        }
        Ok(())
    }
}
```

### Hot Reload Flow (jcode Pattern)

```
1. User runs `/reload` in TUI
2. Client sends Request::Reload to server via Unix socket
3. Server sends Reloading event to requesting client
4. Server calls exec() into new binary (same PID, same socket path)
5. New server process starts on same socket
6. All clients auto-reconnect (exponential backoff: 1s, 2s, 4s... max 30s)
7. Initiating client re-execs if its binary is outdated
```

---

## 🆕 R7: UI Design (Surpass jcode's TUI)

**jcode TUI:** 1,400+ FPS, sub-ms rendering, side panels, Mermaid diagrams, markdown + syntax highlighting.

**AWAKENED TUI targets:**
- 2,000+ FPS rendering (<0.5ms per frame)
- Dirty-rect rendering (only redraw changed areas)
- Two-column layout: sidebar (24 cols) + main panel
- Responsive breakpoints: wide (>120), medium (80-120), narrow (<80)
- Streaming output display (token-by-token, animated cursor)
- Input history (Up/Down arrows), Ctrl+R reverse search, Shift+Enter multi-line
- Monitor overlay (press M): CPU/RAM/GPU gauges
- Swarm status panel (when in swarm mode)
- MCP server status indicator

### Rendering Optimization

```rust
// crates/awakened-tui/src/renderer.rs

/// Dirty-rect renderer — only redraw changed areas
pub struct DirtyRectRenderer {
    dirty_regions: HashSet<Rect>,
    last_frame: FrameBuffer,
}

impl DirtyRectRenderer {
    pub fn mark_dirty(&mut self, region: Rect) {
        self.dirty_regions.insert(region);
    }

    pub fn render(&mut self, terminal: &mut Terminal<impl Backend>) -> Result<()> {
        if self.dirty_regions.is_empty() {
            return Ok(());  // Skip frame — nothing changed
        }

        terminal.draw(|f| {
            for region in &self.dirty_regions {
                self.render_region(f, *region);
            }
        })?;

        self.dirty_regions.clear();
        Ok(())
    }
}
```

---

## 🆕 R8: Subagent Effectiveness

**Problem:** Most CLIs spawn subagents but they're dumb — no context sharing, no conflict resolution, no progress tracking.

**AWAKENED approach:**
1. **Context injection:** Subagents receive full plan + scoped instructions + relevant file context
2. **Progress tracking:** Server tracks subagent state (idle, running, blocked, completed, crashed)
3. **Completion reports:** Subagents must report outcome, changes, validation, blockers
4. **Auto-spawn:** Main agent can spawn subagents without user intervention
5. **Resource limits:** Each subagent has memory/CPU budget from SafetyLimits

```rust
// crates/awakened-agents/src/subagent.rs

pub struct SubAgentSpawner {
    max_concurrent: usize,
    memory_budget_mb: f64,
    timeout_secs: u64,
}

impl SubAgentSpawner {
    pub async fn spawn(
        &self,
        prompt: String,
        context: SubAgentContext,
    ) -> Result<SubAgentHandle> {
        // Check resource limits
        let snapshot = self.monitor.snapshot();
        if !self.safety.is_safe_to_run(&snapshot) {
            return Err(SubAgentError::ResourceLimitExceeded.into());
        }

        // Create isolated session for subagent
        let session = self.server.create_session(&prompt).await?;

        // Inject context
        session.inject_context(context).await?;

        // Spawn with timeout
        let handle = tokio::spawn(async move {
            let result = tokio::time::timeout(
                Duration::from_secs(self.timeout_secs),
                session.run_turn(),
            ).await;

            // Generate completion report
            let report = self.generate_completion_report(&result);

            // Notify coordinator
            self.message_bus.send_completion_report(report).await;

            result
        });

        Ok(SubAgentHandle { session_id: session.id, task: handle })
    }
}
```

---

## Implementation Order

```
Phase 1 (Week 1): Critical fixes + new crates scaffold
  ├── C1: Fix server write lock (non-blocking turns)
  ├── C2: Fix plugins compilation
  ├── C3: Wire shutdown into TUI + server
  ├── C4: Remove Cargo.lock from .gitignore, commit it
  ├── NEW: awakened-monitor crate (hardware detection + resource monitor + leak guard)
  ├── NEW: awakened-provider crate (75+ provider registry)
  ├── NEW: awakened-swarm crate (multi-agent coordination)
  ├── NEW: awakened-mcp crate (MCP client via rmcp)
  └── NEW: awakened-selfdev crate (hot reload + canary deploy)

Phase 2 (Week 2): All 75+ providers registered + localhost security
  ├── Register ALL provider definitions
  ├── Implement OpenAiCompatibleProvider (40+ providers)
  ├── Implement AnthropicProvider, BedrockProvider, VertexProvider
  ├── Implement LocalGgufProvider
  ├── Add localhost security (Unix socket permissions, cookie auth, rate limiting)
  └── Wire provider selection into Runtime

Phase 3 (Week 2-3): Hardware detection + safety + benchmark targets
  ├── HardwareProfile::detect() — <5ms startup
  ├── ResourceMonitor — <0.2% CPU at idle
  ├── SafetyLimits — auto-throttle + backoff
  ├── LeakGuard — memory leak detection
  ├── jemalloc integration (release builds)
  └── Benchmark: measure idle memory, startup time, frame render

Phase 4 (Week 3): Server/Client architecture (jcode pattern)
  ├── Shared server daemon (Unix socket)
  ├── Lightweight TUI clients (~15 MB each)
  ├── Client reconnect loop (exponential backoff)
  ├── Hot reload via exec()
  ├── Session persistence on disk
  └── Benchmark: 10 sessions <90 MB total

Phase 5 (Week 3-4): Swarm + MCP + Subagents
  ├── SwarmManager — multi-agent coordination
  ├── FileRegistry — conflict detection
  ├── MessageBus — inter-agent messaging (DM, broadcast, repo)
  ├── McpManager — load MCP servers, proxy tools
  ├── SubAgentSpawner — context injection, completion reports
  └── Benchmark: 5 concurrent agents on 8GB laptop

Phase 6 (Week 4): TUI polish + Self-Dev
  ├── Dirty-rect rendering (2,000+ FPS target)
  ├── Two-column layout + responsive breakpoints
  ├── Streaming output display
  ├── Monitor overlay (press M)
  ├── Swarm status panel
  ├── SelfDevManager — build, test, hot-reload
  └── Benchmark: time to first frame <10ms, time to first input <35ms

Phase 7 (Week 4-5): Core runtime fixes
  ├── M1: Fix Agent ID stability
  ├── M3: TurnMessage role enum
  ├── M5: Atomic memory append
  ├── M6: Decouple core from config/memory via traits
  └── M8: Remove dead SharedConfig or wire it in

Phase 8 (Week 5-8): Testing
  ├── Unit tests for all crates
  ├── Mock LLM provider for integration tests
  ├── In-memory MemoryStore for tests
  ├── CLI tests with assert_cmd
  ├── Swarm integration tests (conflict detection)
  └── Target: 80%+ coverage
```

---

## New Crate Summary

| Crate | Purpose | Dependencies |
|-------|---------|-------------|
| `awakened-monitor` | Hardware detection, resource monitoring, safety limits, leak guard, jemalloc | sysinfo, num_cpus, nvml-wrapper (optional), tikv-jemallocator (optional) |
| `awakened-provider` | 75+ LLM provider registry, OpenAI-compatible adapter, Anthropic/Bedrock/Vertex native, local GGUF | reqwest, serde, serde_json, async-trait |
| `awakened-swarm` | Multi-agent coordination, conflict detection, messaging, plan management | uuid, serde, tokio |
| `awakened-mcp` | MCP client via rmcp, tool proxy, config loading | rmcp, serde_json |
| `awakened-selfdev` | Self-dev mode, hot reload, canary deploy, auto-rollback | tokio, serde |

---

## Benchmark Tracking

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

## Questions to Answer Before Implementation

1. **Local GGUF backend:** `blazen-llm-llamacpp` (Rust bindings to llama.cpp, feature-gated CUDA/Metal/Vulkan/ROCm) or `candle` (pure Rust, limited models)?

2. **Windows AMD GPU:** ROCm on Windows is limited. Should Windows AMD users fall back to DirectML/Vulkan via sysfs, or CPU only?

3. **Server/Client split:** jcode uses Unix sockets (Linux/macOS). Windows uses named pipes. Should we use `tokio-util`'s `LocalSocket` abstraction, or platform-specific implementations?

4. **MCP SDK:** Use official `rmcp` (modelcontextprotocol/rust-sdk) or `codive-mcp`? rmcp is official but newer. codive-mcp is more mature.

5. **Self-dev on Windows:** `exec()` doesn't exist on Windows. Should we use spawn-new-kill-old pattern, or require WSL2 for self-dev mode?

6. **jemalloc:** jcode uses it optionally. Should we enable by default in release builds, or make it a feature flag?
