# Awakening CLI Beta

A high-performance, open-source agentic coding runtime built in Rust. Designed for sub-100ms cold starts, low memory footprint, and extensibility via MCP.

> **Identity:** The fastest open agentic coding runtime.

---

## Quick Links

| Document | What you'll find |
|---|---|
| [`ROADMAP.md`](ROADMAP.md) | Unified strategic plan, milestones, and execution order |
| [`GUIDE.md`](GUIDE.md) | How to use the CLI day-to-day |
| [`INSTALL.md`](INSTALL.md) | Install from source or binary |
| [`SETUP.md`](SETUP.md) | Development environment setup |
| [`ARCHITECTURE.md`](ARCHITECTURE.md) | Technical blueprint and crate boundaries |
| [`DESIGN_SPEC.md`](awakened/DESIGN_SPEC.md) | TUI design system and performance budgets |
| [`BENCHMARKS.md`](awakened/BENCHMARKS.md) | Benchmark infrastructure and targets |
| [`RESEARCH_SOURCE.md`](awakened/RESEARCH_SOURCE.md) | Curated crate references and competitive analysis |

---

## Structure

```
awakened/          Core Rust workspace (20+ crates)
src/               Additional source files
tests/             Integration tests
docs/              (deprecated — docs now live at root)
```

---

## Getting Started

### Install

See [`INSTALL.md`](INSTALL.md) for platform-specific installation.

Quick start:
```bash
cd awakened
cargo build --release
./target/release/awakened
```

### Use

See [`GUIDE.md`](GUIDE.md) for the full user guide.

### Develop

See [`SETUP.md`](SETUP.md) for building, testing, and contributing.

---

## Status

- **Phase:** Stabilization (Phase 0) → Minimal Agent Loop (Phase 1)
- **Tests:** 498 passing across all crates
- **Target v0.1:** One prompt → stream → tool → save → restore

See [`ROADMAP.md`](ROADMAP.md) for full phase details and milestones.

---

## License

MIT
