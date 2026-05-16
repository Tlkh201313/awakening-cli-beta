# AWAKENED

A high-performance CLI framework for building intelligent agent systems with sub-100ms startup times.

## Features

- **Fast Startup**: Optimized release profile with LTO, codegen-units=1, and strip
- **Terminal UI**: Rich TUI built on ratatui and crossterm
- **Agent Runtime**: Async agent lifecycle management with tokio
- **Plugin System**: Dynamic plugin loading and registry
- **Skill System**: Extensible skill definitions and execution
- **Tool Calling**: Standardized tool interface for agent capabilities
- **Persistent Memory**: Session and long-term memory storage
- **Server Mode**: Client/server architecture for remote connections

## Architecture

```
awakened/
├── crates/
│   ├── awakened/          # Binary entry point
│   ├── awakened-core/     # Agent runtime, turn loop
│   ├── awakened-server/   # Client connections, session management
│   ├── awakened-tui/      # Terminal user interface
│   ├── awakened-skills/   # Skill system
│   ├── awakened-agents/   # Sub-agent orchestration
│   ├── awakened-tools/    # Tool calling interface
│   ├── awakened-plugins/  # Plugin registry
│   ├── awakened-memory/   # Persistent memory
│   └── awakened-config/   # Configuration management
└── .opencode/             # OpenCode agent definitions
```

## Quick Start

```bash
# Build in release mode
cargo build --release

# Run the CLI
cargo run --release -- --help

# Start in server mode
cargo run --release -- server --port 8080

# Launch the TUI
cargo run --release -- tui
```

## Development

```bash
# Run with tracing enabled
RUST_LOG=debug cargo run

# Run tests
cargo test --workspace

# Check formatting
cargo fmt --all -- --check

# Run clippy
cargo clippy --workspace -- -D warnings
```

## License

MIT
