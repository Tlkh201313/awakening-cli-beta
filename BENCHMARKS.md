# Awakening / Awakened CLI — benchmarks

## Cold-start probe (`bench-noop`)

Measures process startup + `Config::load_default` + JSON line to stdout (no TUI, no `Runtime`).

```powershell
cd awakened
cargo build --profile release-fast
Measure-Command { .\target\release-fast\awakened.exe bench-noop }
```

Compare with **jcode** (from [jcode README](https://github.com/1jehuang/jcode), Linux PTY sample, not identical hardware):

| Metric | jcode (reference) |
|--------|---------------------|
| Time to first frame | ~14 ms |
| Time to first input | ~48.7 ms |
| 1-session PSS (local embed off) | ~27.8 MB |

Awakening targets similar *shape* (fast TUI loop, lazy `Runtime`, `release-fast` profile); absolute numbers depend on OS and machine.

## Profiles

- `cargo build --release` — smallest binary (`lto=fat`, `opt-level=z`).
- `cargo build --profile release-fast` — better cold-start latency (`lto=thin`, `opt-level=3`).

## Minimal binary (no HTTP server)

```bash
cargo build --profile release-fast --no-default-features -p awakened
```

`server` subcommand requires `--features server`.
