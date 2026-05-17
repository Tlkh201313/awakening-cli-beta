# Setup Guide — AWAKENED CLI

> **Prerequisites:** Rust 1.85+ (2024 edition), Git, a supported OS (Linux, macOS, Windows)

---

## 1. Clone the Repository

```bash
git clone <repository-url>
cd awakened-cli/awakened
```

---

## 2. Verify Rust Toolchain

```bash
rustc --version   # Must be 1.85 or higher
cargo --version
```

If you need to update:

```bash
rustup update stable
```

---

## 3. Build the Workspace

```bash
# Debug build (fast compile, slower runtime)
cargo build

# Release build (LTO, stripped — target for distribution)
cargo build --release
```

The release profile is tuned for minimal binary size and fast startup:
- `lto = true`
- `codegen-units = 1`
- `strip = true`

---

## 4. Run Tests

```bash
# All tests across all crates
cargo test --workspace

# Tests for a specific crate
cargo test -p awakened-core
cargo test -p awakened-tools

# With output visible
cargo test --workspace -- --nocapture
```

**Current status:** 498 tests passing across all crates. One known flaky failure in `awakened-tasks::manager::tests::output_file_written`.

---

## 5. Run Linting & Formatting

```bash
# Format all code
cargo fmt --all

# Run Clippy (strict)
# Note: --all-features is omitted because awakened-plugins fails to compile with it (C2 bug)
cargo clippy --workspace --all-targets -- -D warnings
```

---

## 6. Run the CLI

```bash
# Interactive TUI mode
cargo run --bin awakened

# Server mode (daemon)
cargo run --bin awakened -- server

# With specific configuration
cargo run --bin awakened -- --config path/to/config.toml
```

---

## 7. Development Workflow

### Running a Single Crate

```bash
cargo test -p awakened-core
cargo test -p awakened-provider
cargo test -p awakened-tools
```

### Benchmarking

```bash
# Run all benchmarks
cargo bench

# Run a specific benchmark suite
cargo bench -- startup
cargo bench -- memory
cargo bench -- tui
```

See `BENCHMARKS.md` for detailed benchmark categories and CI integration.

---

## 8. IDE / Editor Setup

### VS Code

Recommended extensions:
- `rust-lang.rust-analyzer`
- `tamasfe.even-better-toml`

### IntelliJ / RustRover

Import the `awakened/` directory as a Cargo workspace. The project uses 2024 edition syntax; ensure your IDE supports it.

---

## 9. Platform-Specific Notes

### Linux

- Ensure `pkg-config` and `libssl-dev` (or equivalent) are installed for HTTPS providers.
- `jemalloc` is used automatically on supported targets.

### macOS

- Install Xcode Command Line Tools: `xcode-select --install`
- `jemalloc` supported on Apple Silicon and Intel.

### Windows

- Use `rustup` with the MSVC toolchain (default).
- Some Unix-socket-based features in `awakened-server` may use named pipes on Windows.
- Path handling in tools uses `std::path` for cross-platform safety.

---

## 10. Troubleshooting

### Build fails with edition errors

Ensure Rust >= 1.85:
```bash
rustup update stable
```

### `awakened-plugins` compilation error

This crate currently fails with `--all-features`. Build without it:
```bash
cargo build --workspace
```

### Tests hang or timeout

If `awakened-tasks` tests hang, the `output_file_written` test is known to be flaky on Windows. Run with:
```bash
cargo test --workspace --exclude awakened-tasks
```

---

## 11. Next Steps

After building successfully:

1. Read `ROADMAP.md` for the strategic plan.
2. Read `GUIDE.md` for usage instructions.
3. Read `ARCHITECTURE.md` for crate boundaries and design philosophy.
4. Read `DESIGN_SPEC.md` for TUI design system details.

---

*For binary installation (not building from source), see `INSTALL.md`.*
