# AWAKENED: Improvement & Evolution Plan

## 1. Executive Summary & Judgment

**Current State:** AWAKENED is a high-performance Rust foundation with exceptional latency (sub-100ms startup) but is currently a "skeleton" framework. It excels at low-level execution but lacks the high-level orchestration, UX polish, and "intelligence" features of Claude Code/OpenClaude.

**The Verdict:** 
*   **Performance (9/10):** Excellent choice of Rust/Ratatui. Reactive rendering and asynchronous task management are top-tier.
*   **Architecture (7/10):** Modular crates are great for maintenance, but the integration layer between them is thin.
*   **User Experience (3/10):** Strictly linear TUI, no streaming, and no interactive flow (e.g., plan approval).
*   **Extensibility (2/10):** The Skill and Plugin systems are mostly boilerplate traits without the "MD-to-Skill" or "easy install" mechanisms that drive community growth.

---

## 2. Strategic Improvement Plan

### Phase 1: High-Performance UX (The "Claude" Polish)
*Objective: Bring the fluid, interactive feel of Claude Code to the fast Rust core.*

1.  **Streaming TUI (Critical):**
    *   Implement token-by-token streaming in `awakened-tui`.
    *   Update `awakened-protocol` to handle incremental message deltas.
    *   *Why:* Reduces perceived latency from seconds to milliseconds.
2.  **Dashboard Layout:**
    *   Shift to a three-panel layout:
        *   **Left (Sidebar):** Project context, current branch, active memory.
        *   **Center (Chat):** Main turn loop with streaming text.
        *   **Right (Tool Inspector):** Real-time display of tool inputs/outputs, logs, and background tasks.
3.  **Interactive Approvals:**
    *   Implement an "Approval Modal" for sensitive tool execution (e.g., `bash_exec`, `github_pr`).
    *   Add a `--yes` flag to bypass for automated workflows.

### Phase 2: Agentic Intelligence (The "Full Stack" Brain)
*Objective: Move from a tool-executor to a true collaborative partner.*

1.  **Skill Parser (SKILL.md):**
    *   Finish the `SKILL.md` parser in `awakened-skills`.
    *   Support YAML frontmatter triggers (e.g., `on: glob "*.rs"`).
    *   *Why:* Allows non-Rust developers to create complex agent workflows using just Markdown.
2.  **Autonomous Plan-Mode:**
    *   Formalize the `awakened-plan` crate.
    *   Force the agent to generate an MD-based plan for any task requiring >2 file edits.
    *   Require explicit user `approve_plan` before execution.
3.  **Cross-Project Memory (Semantic Search):**
    *   Fully implement `awakened-memory` using a vector store (e.g., Qdrant or local SQLite-vss).
    *   Index previous sessions so the agent remembers "how we fixed that bug last time."

### Phase 3: Ecosystem & Extensibility
*Objective: Build the infrastructure for a community of plugins and tools.*

1.  **WASM Plugin Sandbox:**
    *   Integrate `wasmtime` into `awakened-plugins`.
    *   Define a host-ABI that allows WASM plugins to call restricted `awakened` tools.
    *   *Why:* Security. Users shouldn't risk their machine to install a community plugin.
2.  **One-Command Marketplace:**
    *   Implement `awakened install <plugin-id>`.
    *   Create a simple JSON registry for discovering community tools and skills.
3.  **MCP Hub:**
    *   Standardize the `awakened-mcp` layer to support both local stdio and remote SSE transports seamlessly.
    *   Add a `mcp list` and `mcp connect` command.

---

## 3. Technical Debt & Cleanup

1.  **Unify Error Types:** Create a workspace-wide `AwakenedError` enum in `awakened-core` and use `thiserror` for better propagation.
2.  **Hardware Acceleration:** Explore `ratatui`'s GPU-aware backends if rendering complex diffs becomes a bottleneck.
3.  **Telemetry:** Add an optional, privacy-focused `awakened-monitor` to track performance and token usage across sessions.

---

## 4. Final Comparison Matrix

| Feature | OpenClaude (JS) | AWAKENED (Rust) | Goal (Hybrid) |
| :--- | :--- | :--- | :--- |
| **Cold Start** | ~2-5s | **< 100ms** | < 100ms |
| **UI Layout** | Dynamic / Rich | Linear / Simple | **Dynamic TUI** |
| **Plugin Safety**| Process-based | Native DLL (Risky) | **WASM Sandbox** |
| **Development** | Easy (JS) | Hard (Rust) | **Easy (SKILL.md)** |
| **Hardware Use** | High (V8) | **Low (Binary)** | Low |

---
**Next Step Recommendation:** Focus on the **Streaming TUI** and **SKILL.md Parser** first. These two features bridge the biggest gap between "Fast Tool Executor" and "Agentic Companion."
