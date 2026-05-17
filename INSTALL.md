# Installation Guide — Awakening (awakened binary)

> **Current Status:** Awakening is in active development. Pre-built binaries are not yet distributed. Installation is currently from source only.

---

## Fast build profile (latency)

For lower cold-start latency (compare to [jcode](https://github.com/1jehuang/jcode) benchmarks), build with the workspace **`release-fast`** profile:

```bash
cd awakened-cli/awakened
cargo build --profile release-fast
```

Binary: `target/release-fast/awakened` (or `awakened.exe` on Windows).

Optional: build **without** the HTTP server crate for a thinner binary:

```bash
cargo build --profile release-fast --no-default-features -p awakened
```

---

## 1. Prerequisites

| Requirement | Version | Notes |
|---|---|---|
| Rust | 1.85+ | 2024 edition required |
| Git | Any | For cloning and git tools |
| OS | Linux, macOS, Windows | Windows uses named pipes for IPC |

Install Rust via [rustup](https://rustup.rs/):

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

---

## 2. Install from Source

### Step 1: Clone

```bash
git clone <repository-url>
cd awakened-cli/awakened
```

### Step 2: Build Release Binary

```bash
cargo build --release
```

The optimized binary will be located at:

```
target/release/awakened
```

### Step 3: Add to PATH

**Linux / macOS:**

```bash
# Move to a directory on your PATH
sudo cp target/release/awakened /usr/local/bin/

# Or symlink
ln -s $(pwd)/target/release/awakened ~/.local/bin/awakened
```

**Windows:**

```powershell
# Add the target\release directory to your PATH
# Or copy to a known location
Copy-Item target\release\awakened.exe C:\Tools\awakened.exe
```

### Step 4: Verify

```bash
awakened --version
```

---

## 3. Post-Install Configuration

### Configuration Directory

AWAKENED follows the XDG Base Directory specification:

| Platform | Config Path |
|---|---|
| Linux | `~/.config/awakened/` |
| macOS | `~/Library/Application Support/awakened/` |
| Windows | `%APPDATA%\awakened\` |

### Minimal Config File

Create `config.toml` in the config directory:

```toml
[provider]
default = "anthropic"

[provider.anthropic]
api_key = "sk-ant-..."
model = "claude-3-5-sonnet-latest"

[provider.local]
backend = "ollama"
url = "http://localhost:11434"
model = "codellama"

[tui]
theme = "default"
animation = false

[memory]
enabled = true
storage = "sqlite"
```

### API Key Setup

Set your API key via environment variable (recommended):

```bash
export ANTHROPIC_API_KEY=sk-ant-...
```

Or configure in the config file (less secure; ensure file permissions are `600`).

### MCP Servers

To reuse Claude Code MCP configs, place `.claude/mcp.json` in your project root or home directory. AWAKENED will auto-discover and load compatible servers.

Example:

```json
{
  "mcpServers": {
    "filesystem": {
      "command": "npx",
      "args": ["-y", "@modelcontextprotocol/server-filesystem", "/path/to/project"]
    }
  }
}
```

---

## 4. Optional: Daemon Mode

For the fastest experience, run AWAKENED as a background daemon:

```bash
# Start daemon
awakened daemon --socket /tmp/awakened.sock

# Attach client
awakened client --socket /tmp/awakened.sock
```

This keeps the runtime warm in memory, eliminating cold-start latency.

---

## 5. Uninstall

```bash
# Remove binary
rm /usr/local/bin/awakened

# Remove config and data
rm -rf ~/.config/awakened/
rm -rf ~/.local/share/awakened/
```

---

## 6. Updating

```bash
git pull
cargo build --release
```

---

*For development setup (running tests, benchmarks, contributing), see `SETUP.md`.*
