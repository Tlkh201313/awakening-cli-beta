# Memory Vault Bridge MCP Server — Implementation Plan

> **Status:** Draft  
> **Date:** 2026-05-16  
> **Goal:** Implement an MCP server that bridges Obsidian vaults (or any `.md`-based knowledge base) into OpenCode as a persistent memory layer.  
> **References:**
> - Official MCP Specification (JSON-RPC 2.0, stdio/HTTP)
> - OpenCode `opencode.json` MCP configuration schema
> - Existing community projects: `fufic123/obsidian-mcp`, `dbmcco/obsidian-mcp`, `igorilic/obsidian-mcp`, `jason-c-dev/obsidian-mcp`, `eddmann/obsidian-mcp`, `shivamsharmxa/obsidian-mcp-server`, `MCPVault` by bitbonsai

---

## 1. Project Overview & Goals

### 1.1 What Is Memory Vault Bridge?

Memory Vault Bridge is a local Model Context Protocol (MCP) server that exposes an Obsidian vault (or any folder of `.md` files with YAML frontmatter) to OpenCode as a **persistent memory layer**.  

Instead of stateless conversation, the AI can:
- Read notes as context
- Create, update, and append notes
- Search, tag, and link notes
- Maintain daily notes and structured memory
- Query backlinks and properties

### 1.2 Goals

| # | Goal | Priority |
|----|------|----------|
| 1 | **Work without Obsidian running** — direct filesystem access only | Must |
| 2 | **Zero-config integration with OpenCode** — stdio transport, auto-discovery | Must |
| 3 | **Full CRUD on `.md` files**, including YAML frontmatter | Must |
| 4 | **Support Obsidian-specific features** — `[[WikiLink]]`, `#tag`, backlink lookups | Must |
| 5 | **Single-vault boundary enforcement** — no escaped access | Must |
| 6 | Installable via `npx` or `npm install -g` | Should |
| 7 | Support README + docs for onboarding | Should |
| 8 | Optional Phase 2+ features (see §4) | Could |

### 1.3 Non-Goals

- Obsidian UI plugin — we are not building an Obsidian plugin.
- Multi-vault support in Phase 1 (single vault per server instance).
- Git sync logic — we assume the user has their own sync (Obsidian Sync, Git, Dropbox, Syncthing).

---

## 2. Architecture

### 2.1 High-Level Diagram

```
┌─────────────────────────────────────────────────────────────────┐
│                          OpenCode                                 │
│  ┌─────────────────────────────────────────────────────────┐    │
│  │              ~ / .config / opencode / opencode.json       │    │
│  │  "mcp": {                                                │    │
│  │    "memory-vault": {                                      │    │
│  │      "type": "local",                                    │    │
│  │      "command": ["npx", "memory-vault-bridge", "/path"]   │    │
│  │    }                                                      │    │
│  │  }                                                        │    │
│  └─────────────────────────────────────────────────────────┘    │
│                          │                                      │
│                          ▼ (stdio, JSON-RPC 2.0)               │
│  ┌─────────────────────────────────────────────────────────┐    │
│  │           Memory Vault Bridge MCP Server                  │    │
│  │  (Node.js + TypeScript, stdio transport, direct fs)     │    │
│  │                                                         │    │
│  │  ┌───────────┐  ┌───────────┐  ┌─────────────────────┐ │    │
│  │  │  Tools    │  │ Resources │  │ Prompts             │ │    │
│  │  │  Handler  │  │  Handler  │  │  Handler            │ │    │
│  │  └─────┬─────┘  └─────┬─────┘  └──────────┬──────────┘ │    │
│  │        │              │                     │            │    │
│  │        ▼              ▼                     ▼            │    │
│  │  ┌─────────────────────────────────────────────────┐    │    │
│  │  │              Vault Engine                         │    │
│  │  │  (gray-matter, fs, path, glob, minimatch, ...)   │    │
│  │  └─────────────────────────────────────────────────┘    │    │
│  └─────────────────────────────────────────────────────────┘    │
│                          │                                      │
│                          ▼ (direct fs read/write)              │
│  ┌─────────────────────────────────────────────────────────┐    │
│  │              Obsidian Vault (folder of .md files)         │    │
│  │         /path/to/vault/                                  │    │
│  │            ├── daily/                                      │    │
│  │            ├── projects/                                   │    │
│  │            ├── templates/                                  │    │
│  │            └── ...                                        │    │
│  └─────────────────────────────────────────────────────────┘    │
└─────────────────────────────────────────────────────────────────┘
```

### 2.2 Component Breakdown

| Component | Role |
|-----------|------|
| **Transport Layer** | `stdio` duplex stream → JSON-RPC 2.0 framing per MCP spec. |
| **MCP Protocol Handler** | Parses `initialize`, `tools/list`, `tools/call`, `resources/list`, `prompts/list`, etc. |
| **Tool Router** | Maps tool names to handler functions. Validates args with Zod schemas. |
| **Resource Router** | Maps `vault://` URIs to file reads. |
| **Prompt Router** | Renders prompt templates with optional interpolation. |
| **Vault Engine** | Core domain logic: read, write, create, delete, search, tag, backlink, property management. |
| **Security Layer** | Path traversal guard, vault boundary check, allowed-extensions filter. |
| **Logger** | Structured JSON logs to `stderr` (never interfere with stdio JSON-RPC). |

---

## 3. Tech Stack with Justification

| Layer | Tech | Why |
|-------|------|-----|
| Language | **TypeScript** | Type safety, widespread in MCP ecosystem, best official SDK support. |
| Runtime | **Node.js ≥18** | Stdio transport is trivial in Node; native `fs/promises`, `path`, `crypto`. |
| MCP SDK | **`@modelcontextprotocol/server`** | Official SDK by MCP authors. Provides stdio transport, protocol framing, type-safe handlers. |
| YAML Parsing | **`gray-matter`** | Industry standard for YAML frontmatter in `.md` files. Used by Gatsby, Eleventy, etc. |
| Search | **Minimattch** + **native `includes`** | Fast glob matching for list; simple substring search for MVP. Phase 2 can swap for `fuse.js` or `flexsearch`. |
| Validation | **`zod`** | Schema validation for tool arguments; easy error reporting to the model. |
| Testing | **Vitest** | Fast, Vite-native, excellent TS support. |
| Linting | **Biome** or **ESLint + Prettier** | Fast formatting and linting. |
| Build | **`tsc` + `tsup`** | `tsup` for bundling to a single `.js` entry for `npx`. |
| Distribution | **`npm` + `npx`** | Zero-install for users: `npx memory-vault-bridge /path/to/vault`. |

### 3.1 Why Not Python (FastMCP)?

- FastMCP is excellent and simpler for rapid prototypes.
- However, the Node.js MCP SDK is more mature, the stdio transport is fully abstracted, and the existing open-source `obsidian-mcp` projects are predominantly TypeScript. Aligning with the dominant ecosystem reduces friction for contributors and maintainers.
- **Decision:** TypeScript / Node.js for Phase 1. Re-evaluate for Phase 3 if a Python rewrite is requested by users.

---

## 4. Directory Structure

```
memory-vault-bridge/
├── src/
│   ├── index.ts                 # Entry point: parse CLI, spawn stdio server
│   ├── server.ts                # MCP Server setup (SDK initialization)
│   ├── transport.ts             # Stdio transport wrapper + JSON-RPC framing
│   ├── handlers/
│   │   ├── tools.ts             # Tool definitions + dispatcher
│   │   ├── resources.ts         # Resource definitions + dispatcher
│   │   └── prompts.ts           # Prompt definitions + renderer
│   ├── engine/
│   │   ├── vault.ts             # Core VaultEngine class (CRUD, search, etc.)
│   │   ├── parser.ts            # Frontmatter parser (wraps gray-matter)
│   │   ├── search.ts            # Search implementation (glob + substring)
│   │   ├── tags.ts              # Tag extraction and indexing
│   │   ├── backlinks.ts         # Backlink graph construction
│   │   └── daily.ts             # Daily note helpers
│   ├── security/
│   │   └── pathGuard.ts         # Vault boundary enforcement, path normalization
│   └── types.ts                 # Shared TypeScript interfaces
├── tests/
│   ├── engine.test.ts           # Vault engine unit tests
│   ├── security.test.ts         # Path traversal tests
│   └── integration.test.ts      # MCP protocol integration tests
├── fixtures/
│   └── sample-vault/            # Minimal Obsidian vault for testing
├── dist/                        # Build output (gitignored)
├── package.json
├── tsconfig.json
├── tsup.config.ts
└── README.md
```

---

## 5. Phase Breakdown

### 5.1 Phase 1: MVP (Week 1–2)

**Goal:** A functional MCP server that OpenCode can discover and use for basic vault operations.

| Task | Deliverable |
|------|-------------|
| Scaffold project | `package.json`, `tsconfig.json`, `tsup.config.ts`, `vitest` setup |
| Implement stdio transport | `transport.ts` using `@modelcontextprotocol/server` |
| Implement Vault Engine | `vault.ts`: read, create, update (overwrite), append, delete, list |
| Implement all 12 core tools | See §6 |
| Implement core resources | `vault://{path}`, `vault://tags`, `vault://recent` |
| Implement core prompts | `summarize_session`, `capture_insight`, `daily_standup` |
| Security: path guard | `pathGuard.ts` with absolute realpath checking |
| Integration tests | Against a temp vault; verify MCP protocol compliance |
| README + usage docs | Install, configure `opencode.json`, run |
| Publish to npm | `npm publish` as `memory-vault-bridge` |

**Success Criteria:**
- `npx memory-vault-bridge /path/to/vault` starts without error.
- OpenCode lists all 12 tools after discovery.
- CRUD operations on `.md` files with YAML frontmatter are correct.
- No path traversal outside the vault is possible.

### 5.2 Phase 2: Enhancements (Week 3–4)

| Feature | Description |
|---------|-------------|
| **Full-text search** | Replace simple `includes` with `fuse.js` or `flexsearch` for fuzzy, ranked search. |
| **Backlink graph** | `vault_backlinks` tool returns incoming/outgoing links for a note. Build a simple in-memory graph on startup. |
| **Property CRUD** | `vault_property_get`, `vault_property_set`, `vault_property_delete` for YAML frontmatter. |
| **Templates** | `vault_create_from_template` — copy a note from a `templates/` folder, with simple `{{variable}}` interpolation. |
| **Daily note auto-create** | `vault_daily_note` creates the daily note if it doesn't exist, with configurable templates. |
| **Batch operations** | `vault_batch_update` for updating multiple notes in one call. |
| **Resource: `vault://graph`** | Exposes a JSON representation of the link graph. |
| **Resource: `vault://search?q=`** | Read-only resource that runs a search and returns results. |
| **Configuration file** | Support `.memory-vault-bridge.json` in the vault root for templates, daily note format, etc. |

### 5.3 Phase 3: Production (Week 5+)

| Feature | Description |
|---------|-------------|
| **Watcher / hot reload** | Use `chokidar` to watch for external changes and invalidate caches. |
| **Plugin system** | Allow custom JS plugins in `.memory-vault-bridge/plugins/` to register custom tools. |
| **Obsidian REST API bridge** | Optional mode: if Obsidian is running with the Local REST API plugin, use its endpoints instead of direct `fs` for live edit detection. |
| **Multi-vault** | Allow passing multiple vault paths or a `.vaults.json` manifest. |
| **Performance** | Benchmark against vaults with 10k+ notes; optimize file tree caching. |
| **CI/CD** | GitHub Actions for tests, lint, auto-publish on tag. |
| **Security audit** | Review for TOCTOU, race conditions, and symlink attacks. |

---

## 6. Core API / Tool Design

### 6.1 Tool Naming Convention

All tools prefixed with `vault_` to avoid collision with other MCP servers.

### 6.2 Tool Definitions

| # | Tool | Args (Zod schema) | Returns |
|---|------|-------------------|---------|
| 1 | `vault_read` | `path: string` | `{ content: string, frontmatter: object, body: string }` |
| 2 | `vault_create` | `path: string, content?: string, frontmatter?: object` | `{ path: string, success: boolean }` |
| 3 | `vault_update` | `path: string, content?: string, frontmatter?: object` | `{ path: string, success: boolean }` |
| 4 | `vault_append` | `path: string, text: string` | `{ path: string, success: boolean, newLength: number }` |
| 5 | `vault_delete` | `path: string, confirm?: boolean` | `{ path: string, success: boolean }` |
| 6 | `vault_search` | `query: string, limit?: number` | `{ results: Array<{path, score, excerpt}> }` |
| 7 | `vault_list` | `directory?: string, pattern?: string` | `{ files: Array<{path, mtime, size}> }` |
| 8 | `vault_tags` | `tag?: string` | `{ tags: Array<{name, count}> }` |
| 9 | `vault_backlinks` | `path: string` | `{ incoming: string[], outgoing: string[] }` |
| 10 | `vault_daily_note` | `date?: string (YYYY-MM-DD)` | `{ path: string, created?: boolean }` |
| 11 | `vault_property_get` | `path: string, key: string` | `{ value: any }` |
| 12 | `vault_property_set` | `path: string, key: string, value: any` | `{ path: string, success: boolean }` |

### 6.3 Detailed Spec: `vault_read`

**Input Schema (Zod):**
```ts
z.object({
  path: z.string().min(1).describe("Relative path within the vault, e.g. 'projects/idea.md'")
})
```

**Logic:**
1. Resolve `path` against the vault root.
2. Run `pathGuard` (§9.1) to enforce boundary.
3. Read file with `fs.promises.readFile`.
4. Parse with `gray-matter`.
5. Return:
```json
{
  "content": "raw markdown including frontmatter",
  "frontmatter": { "tags": ["idea"], "created": "2026-05-16" },
  "body": "# Heading\n\nBody text..."
}
```

### 6.4 Detailed Spec: `vault_create`

**Input Schema:**
```ts
z.object({
  path: z.string().min(1),
  content: z.string().optional(),
  frontmatter: z.record(z.any()).optional()
})
```

**Logic:**
1. Resolve `path` against vault root.
2. Run `pathGuard`.
3. If `frontmatter` is present and `content` is absent → content = `""`.
4. If `frontmatter` is present → serialize with `gray-matter.stringify(content, frontmatter)`.
5. Write with `fs.promises.writeFile(path, fullContent, { flag: 'wx' })` → fails if already exists.
6. Return success / failure.

### 6.5 Detailed Spec: `vault_update`

**Input Schema:**
```ts
z.object({
  path: z.string().min(1),
  content: z.string().optional(),
  frontmatter: z.record(z.any()).optional()
})
```

**Logic:**
1. Read existing file.
2. Parse existing frontmatter with `gray-matter`.
3. Merge `frontmatter` if provided (shallow merge).
4. Replace `content` (body) if provided.
5. Re-serialize and write.

### 6.6 Detailed Spec: `vault_search`

**Phase 1 (MVP):**
- Case-insensitive `includes` on file names and body text.
- Glob all `.md` files, read into memory, filter.
- Return top `limit` (default 10).

**Phase 2:**
- Swap engine for `fuse.js` or `flexsearch` for fuzzy, ranked, typo-tolerant search.

---

## 7. Resource & Prompt Design

### 7.1 Resources (Read-Only)

Resources are accessed by URI and return content or metadata.

| URI | Description | Returns |
|-----|-------------|---------|
| `vault://{relativePath}` | Read a specific note | Plain markdown or JSON (based on Accept header if HTTP; raw string if stdio) |
| `vault://tags` | List all tags with counts | JSON array `[{name, count}]` |
| `vault://recent` | Recently modified notes | JSON array `[{path, mtime}]` sorted by `mtime` desc, default 10 |
| `vault://graph` *(Phase 2)* | Full link graph | JSON adjacency list `{ "Note A": ["Note B", "Note C"], ... }` |

### 7.2 Prompts

Prompts are reusable slash-command style templates that OpenCode can invoke.

| Prompt | Description | Template |
|--------|-------------|----------|
| `summarize_session` | Summarize the current work session into a log note | "Summarize the following conversation into a concise paragraph for my memory vault. Include key decisions and action items." |
| `capture_insight` | Capture a quick insight into the vault | "Write the following insight into a new note in the vault under `insights/YYYY-MM-DD-insight.md`. Include relevant tags." |
| `daily_standup` | Generate a daily standup from activity | "Read my daily note for today and list what I worked on, what I plan to do, and any blockers." |

---

## 8. Configuration

### 8.1 OpenCode Integration (`opencode.json`)

Add the following to your OpenCode configuration:

```json
{
  "mcp": {
    "memory-vault": {
      "type": "local",
      "command": [
        "npx",
        "memory-vault-bridge",
        "/absolute/path/to/vault"
      ]
    }
  }
}
```

### 8.2 Alternative: Global Config

```json
{
  "mcp": {
    "memory-vault": {
      "type": "local",
      "command": [
        "npx",
        "memory-vault-bridge",
        "~/Documents/Obsidian/MemoryVault"
      ]
    }
  }
}
```

> **Note:** `~` expansion is handled by the shell if using `type: "local"`. If the shell does not expand it, the server should resolve `os.homedir()` on startup.

### 8.3 Optional Vault-Level Config (Phase 2)

Create `.memory-vault-bridge.json` in the vault root:

```json
{
  "dailyNote": {
    "folder": "daily",
    "format": "YYYY-MM-DD",
    "template": "templates/daily.md"
  },
  "templatesFolder": "templates",
  "defaultFrontmatter": {
    "created": "{{date}}",
    "tags": []
  }
}
```

---

## 9. Security Considerations

### 9.1 Vault Boundary (Path Traversal Prevention)

**Threat:** A malicious prompt could attempt `vault_read({ path: "../.ssh/id_rsa" })`.

**Mitigation (`pathGuard`):**
1. Resolve the requested path using `path.resolve(vaultRoot, userPath)`.
2. Resolve `vaultRoot` to an absolute, real path using `fs.realpath` (or `path.resolve`) at startup.
3. Ensure the resolved requested path **starts with** the resolved vault root + `path.sep`.
4. Reject any request that fails this check with a clear error.

```ts
export function resolveVaultPath(vaultRoot: string, userPath: string): string {
  const target = path.resolve(vaultRoot, userPath);
  const root = path.resolve(vaultRoot);
  if (!target.startsWith(root + path.sep) && target !== root) {
    throw new Error("Path traversal detected: requested path is outside the vault.");
  }
  return target;
}
```

### 9.2 Allowed File Extensions

**Threat:** Overwriting non-markdown files (e.g., `.js`, `.json`, `.exe`).

**Mitigation:**
- `vault_create`, `vault_update`, `vault_append` → reject if the target extension is not in `['.md', '.markdown', '.txt']`.
- `vault_read` → allow reading `.md` only (Phase 1). Phase 2 can allow `.json`, `.csv` if explicitly needed.

### 9.3 Symlink / Junction Attacks

**Threat:** A symlink inside the vault points outside it.

**Mitigation:**
- In Phase 1, do not follow symlinks during traversal; treat them as ordinary files (they won't contain markdown content, so they are harmless).
- In Phase 3, use `fs.realpath` on every operation and re-run boundary check.

### 9.4 Input Sanitization

- All tool arguments validated with **Zod** schemas.
- `path` arguments must not contain null bytes (`\0`).
- `frontmatter` values must be scalar (string, number, boolean, array of scalars). No nested objects beyond depth 2 to avoid YAML bombs.

### 9.5 Deletion Safety

- `vault_delete` requires an explicit `confirm: true` flag.
- Alternatively, do not implement true deletion in Phase 1; instead, move to `.trash/` inside the vault.

---

## 10. Testing Strategy

### 10.1 Unit Tests (Vitest)

| Module | Test Coverage |
|--------|---------------|
| `pathGuard.ts` | Path traversal attempts (double dots, symlinks, absolute paths, null bytes) — must all fail. |
| `parser.ts` | Parse files with/without frontmatter, malformed YAML, empty files. |
| `search.ts` | Empty query, no matches, case-insensitive match, limit behavior. |
| `tags.ts` | Extract inline `#tag`, frontmatter `tags: [...]`, mixed. |
| `backlinks.ts` | Parse `[[WikiLink]]`, `[[Wiki Link\|Alias]]`, ignore code blocks. |
| `daily.ts` | Date formatting, leap year, existing vs new note. |

### 10.2 Integration Tests

- Spawn the MCP server as a child process.
- Send JSON-RPC 2.0 messages over `stdin`.
- Assert on `stdout` responses.
- Test each of the 12 tools end-to-end against a temporary vault in `/tmp` (or `os.tmpdir()` on Windows).

**Mock Vault for Integration:**
```
fixtures/vault/
├── daily/
├── projects/
│   └── idea.md
├── templates/
│   └── daily.md
├── index.md
└── .memory-vault-bridge.json
```

### 10.3 Security Tests

- Attempt `vault_read({ path: "../../../etc/passwd" })` → expect boundary rejection.
- Attempt `vault_create({ path: "../../../evil.sh", content: "..." })` → expect boundary + extension rejection.
- Attempt `vault_delete({ path: "index.md" })` without `confirm: true` → expect rejection.

---

## 11. Deployment / Distribution

### 11.1 npm Package

```bash
npm publish --access public
```

- Package name: `memory-vault-bridge`
- Entry: `dist/index.js` (bundled with `tsup`)
- `bin`: `{ "memory-vault-bridge": "dist/index.js" }`
- Shebang: `#!/usr/bin/env node`

### 11.2 npx Usage (Zero Install)

```bash
npx memory-vault-bridge /path/to/vault
```

**Pros:**
- No global install needed.
- Always runs the latest version (unless pinned).

**Cons:**
- Slight startup delay on first run (npm fetch).
- Requires internet on first use (or cached).

### 11.3 Global Install (Optional)

```bash
npm install -g memory-vault-bridge
memory-vault-bridge /path/to/vault
```

### 11.4 OpenCode Marketplace (Future)

If OpenCode ever offers an MCP server marketplace, the package should follow their manifest format and be discoverable.

---

## 12. Risks & Mitigations

| Risk | Impact | Likelihood | Mitigation |
|------|--------|------------|------------|
| **Obsidian format drift** | Medium | Low | Stick to standard Markdown + YAML frontmatter. Avoid Obsidian-specific syntax (e.g., Dataview, Canvas) in core engine. |
| **Large vault performance** | High | Medium | Phase 1 loads files on demand. Phase 2 adds file tree cache + `chokidar` watcher. Phase 3 adds index persistence (SQLite or JSON). |
| **Path traversal bug** | Critical | Low | Extensive unit tests + `pathGuard` with realpath comparison. Security audit in Phase 3. |
| **YAML frontmatter corruption** | High | Medium | Use `gray-matter` for round-trip (parse → stringify). Test with edge cases (multiline strings, arrays, nested objects). |
| **MCP spec changes** | Low | Low | Pin `@modelcontextprotocol/server` to a specific minor version. Follow official changelog. |
| **Windows path issues** | Medium | Medium | Use `path.join`, `path.resolve`, and `path.sep` everywhere. Test CI on `windows-latest` runner. |
| **No Obsidian app feedback** | Low | Medium | Acceptable trade-off for Phase 1. Phase 3 optionally bridges to Obsidian Local REST API for live sync. |
| **User misconfigures vault path** | Medium | High | Validate vault path on startup (must exist, must contain at least one `.md` or `.obsidian` folder). Print helpful error. |

---

## Appendix A: Reference Projects

| Project | Language | Notes |
|---------|----------|-------|
| `fufic123/obsidian-mcp` | TypeScript | Closest to our goals; uses Obsidian REST API plugin |
| `dbmcco/obsidian-mcp` | TypeScript | Simpler tool set |
| `igorilic/obsidian-mcp` | TypeScript | Focuses on search and read |
| `eddmann/obsidian-mcp` | TypeScript | Uses `gray-matter`, good frontmatter patterns |
| `shivamsharmxa/obsidian-mcp-server` | TypeScript | Additional tools for backlinks |
| `MCPVault` (bitbonsai) | JavaScript | Cloud-based; not applicable to local-first design |

> **Action:** Review `eddmann/obsidian-mcp` and `fufic123/obsidian-mcp` source code for implementation patterns before starting Phase 1.

---

## Appendix B: Minimal `opencode.json` Example

```json
{
  "mcp": {
    "memory-vault": {
      "type": "local",
      "command": ["npx", "memory-vault-bridge", "~/Obsidian/MemoryVault"]
    }
  }
}
```

---

*End of Plan*
