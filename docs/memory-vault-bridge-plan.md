# Memory Vault Bridge MCP Server — Implementation Plan

> **Status:** Draft v2
> **Date:** 2026-05-16
> **MCP Protocol Version:** 2025-03-26
> **Goal:** Implement an MCP server that bridges Obsidian vaults (or any `.md`-based knowledge base) into OpenCode as a persistent memory layer.
> **References:**
> - Official MCP Specification (JSON-RPC 2.0, stdio/HTTP) — protocol version 2025-03-26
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
- Move/rename notes atomically
- Check note existence without full reads
- Batch-read multiple notes in one call

### 1.2 Goals

| # | Goal | Priority |
|----|------|----------|
| 1 | **Work without Obsidian running** — direct filesystem access only | Must |
| 2 | **Zero-config integration with OpenCode** — stdio transport, auto-discovery | Must |
| 3 | **Full CRUD on `.md` files**, including YAML frontmatter | Must |
| 4 | **Support Obsidian-specific features** — `[[WikiLink]]`, `#tag`, backlink lookups | Must |
| 5 | **Single-vault boundary enforcement** — no escaped access | Must |
| 6 | **Secure by default** — symlink rejection, TOCTOU mitigation, move-to-trash deletion, audit logging | Must |
| 7 | Installable via `npx` or `npm install -g` | Should |
| 8 | Support README + docs for onboarding | Should |
| 9 | Structured logging to stderr for observability | Should |
| 10 | Graceful shutdown with request draining | Should |
| 11 | Optional Phase 2+ features (see §5) | Could |

### 1.3 Non-Goals

- Obsidian UI plugin — we are not building an Obsidian plugin.
- Multi-vault support in Phase 1 (single vault per server instance).
- Git sync logic — we assume the user has their own sync (Obsidian Sync, Git, Dropbox, Syncthing).
- Canvas file editing — `.canvas` files are explicitly rejected in Phase 1.

---

## 2. Architecture

### 2.1 High-Level Diagram

```
┌─────────────────────────────────────────────────────────────────────┐
│ OpenCode                                                            │
│ ┌───────────────────────────────────────────────────────────────┐   │
│ │ ~ / .config / opencode / opencode.json                        │   │
│ │ "mcp": {                                                      │   │
│ │   "memory-vault": {                                           │   │
│ │     "type": "local",                                          │   │
│ │     "command": ["npx", "memory-vault-bridge", "/path"]       │   │
│ │   }                                                           │   │
│ │ }                                                             │   │
│ └───────────────────────────────────────────────────────────────┘   │
│         │                                                           │
│         ▼ (stdio, JSON-RPC 2.0)                                    │
│ ┌───────────────────────────────────────────────────────────────┐   │
│ │ Memory Vault Bridge MCP Server                                │   │
│ │ (Node.js + TypeScript, stdio transport, direct fs)            │   │
│ │                                                               │   │
│ │  ┌───────────┐  ┌───────────┐  ┌──────────────────┐          │   │
│ │  │ Tools     │  │ Resources │  │ Prompts          │          │   │
│ │  │ Handler   │  │ Handler   │  │ Handler          │          │   │
│ │  └─────┬─────┘  └─────┬─────┘  └────────┬─────────┘          │   │
│ │        │               │                 │                    │   │
│ │        ▼               ▼                 ▼                    │   │
│ │  ┌─────────────────────────────────────────────────────┐     │   │
│ │  │ Vault Engine                                        │     │   │
│ │  │ (gray-matter, fs, path, glob, minimatch, ...)       │     │   │
│ │  └──────────────────────┬──────────────────────────────┘     │   │
│ │                         │                                     │   │
│ │         ┌───────────────┼───────────────┐                    │   │
│ │         ▼               ▼               ▼                    │   │
│ │  ┌────────────┐  ┌────────────┐  ┌──────────────┐           │   │
│ │  │ Vault Cache │  │Error Handler│  │Security Layer│           │   │
│ │  │ (file tree  │  │(VaultError │  │(pathGuard,   │           │   │
│ │  │ + tag index)│  │ taxonomy)  │  │ deny-lists,  │           │   │
│ │  └──────┬─────┘  └────────────┘  │ symlink chk)│           │   │
│ │         │                         └──────┬───────┘           │   │
│ │         │                                │                    │   │
│ │  ┌──────┴─────┐                         │                    │   │
│ │  │ CLI Parser  │                         │                    │   │
│ │  │ (meow)     │                         │                    │   │
│ │  │ + Config   │                         │                    │   │
│ │  └────────────┘                         │                    │   │
│ └─────────────────────────────────────────┼────────────────────┘   │
│                                            │                       │
│         ▼ (direct fs read/write)           ▼                       │
│ ┌───────────────────────────────────────────────────────────────┐   │
│ │ Obsidian Vault (folder of .md files)                         │   │
│ │ /path/to/vault/                                              │   │
│ │ ├── .obsidian/          ← denied by pathGuard               │   │
│ │ ├── daily/                                                   │   │
│ │ ├── projects/                                                │   │
│ │ ├── templates/                                               │   │
│ │ └── ...                                                      │   │
│ └───────────────────────────────────────────────────────────────┘   │
└─────────────────────────────────────────────────────────────────────┘
```

### 2.2 Component Breakdown

| Component | Role |
|-----------|------|
| **Transport Layer** | `stdio` duplex stream → JSON-RPC 2.0 framing per MCP spec. |
| **MCP Protocol Handler** | Parses `initialize`, `tools/list`, `tools/call`, `resources/list`, `prompts/list`, etc. |
| **CLI Parser** | Parses positional vault path, `--readonly`, `--help`, `--version`, `--verbose` flags. Resolves `VAULT_PATH`, `VAULT_READONLY`, `VAULT_EXTENSIONS` env vars. Uses `meow`. |
| **Config Resolver** | Merges CLI args → env vars → vault-level `.memory-vault-bridge.json` (Phase 2). Produces resolved `ServerConfig`. |
| **Tool Router** | Maps tool names to handler functions. Validates args with Zod schemas. |
| **Resource Router** | Maps `vault://` URIs to file reads. |
| **Prompt Router** | Renders prompt templates with optional interpolation. |
| **Vault Engine** | Core domain logic: read, write, create, delete, search, tag, backlink, property management. |
| **Vault Cache** | File-tree cache (paths + mtime) built on startup. Tag index cache. Invalidated on read/write/delete. Enables search on large vaults without scanning every file. |
| **Security Layer** | Path traversal guard, vault boundary check, allowed-extensions filter, deny-list for `.obsidian/`, `.git/`, `.env`, dotfiles, symlink rejection, TOCTOU mitigation. |
| **Error Handler** | Error taxonomy (`VaultError` base class), maps errors to MCP `isError: true` vs throw vs structured return. |
| **Logger** | Structured JSON logs to `stderr` (never interfere with stdio JSON-RPC). Uses `pino`. Levels: debug/info/warn/error. |
| **Graceful Shutdown** | SIGTERM/SIGINT handlers, drain in-flight requests, cleanup on exit. |

---

## 3. Tech Stack with Justification

| Layer | Tech | Why |
|-------|------|-----|
| Language | **TypeScript** | Type safety, widespread in MCP ecosystem, best official SDK support. |
| Runtime | **Node.js ≥18** | Stdio transport is trivial in Node; native `fs/promises`, `path`, `crypto`. |
| MCP SDK | **`@modelcontextprotocol/server`** | Official SDK by MCP authors. Provides stdio transport, protocol framing, type-safe handlers. |
| YAML Parsing | **`gray-matter`** | Industry standard for YAML frontmatter in `.md` files. Used by Gatsby, Eleventy, etc. |
| Search | **`minimatch`** + **native `includes`** | Fast glob matching for list; simple substring search for MVP. Phase 2 can swap for `fuse.js` or `flexsearch`. |
| Validation | **`zod`** | Schema validation for tool arguments; easy error reporting to the model. |
| CLI Parsing | **`meow`** | Minimal, zero-config CLI argument parser. Supports flags, positional args, help text, auto-version. |
| Structured Logging | **`pino`** | Fast structured JSON logger. Writes to stderr. Low overhead. |
| Caching | **`chokidar`** *(Phase 3)* | File watcher for cache invalidation. Explicitly listed as Phase 3 dependency. |
| Testing | **Vitest** + **`fast-check`** | Vitest: fast, Vite-native, excellent TS support. `fast-check`: property-based testing for pathGuard (random strings, Unicode, mixed separators, Windows paths). |
| Linting | **Biome** or **ESLint + Prettier** | Fast formatting and linting. |
| Build | **`tsup`** | Bundles to ESM output (dual CJS+ESM via `format: ["esm", "cjs"]`). Single entry for `npx`. |
| Distribution | **`npm` + `npx`** | Zero-install for users: `npx memory-vault-bridge /path/to/vault`. |

### 3.1 Why Not Python (FastMCP)?

- FastMCP is excellent and simpler for rapid prototypes.
- However, the Node.js MCP SDK is more mature, the stdio transport is fully abstracted, and the existing open-source `obsidian-mcp` projects are predominantly TypeScript. Aligning with the dominant ecosystem reduces friction for contributors and maintainers.
- **Decision:** TypeScript / Node.js for Phase 1. Re-evaluate for Phase 3 if a Python rewrite is requested by users.

### 3.2 tsup Build Configuration

Output both ESM and CJS for maximum compatibility:

```ts
// tsup.config.ts
import { defineConfig } from "tsup";

export default defineConfig({
  entry: ["src/index.ts"],
  format: ["esm", "cjs"],
  dts: true,
  clean: true,
  shims: true,
  banner: {
    js: "#!/usr/bin/env node",
  },
});
```

---

## 4. Directory Structure

```
memory-vault-bridge/
├── src/
│   ├── index.ts          # Entry point: parse CLI, validate vault, spawn stdio server, register shutdown handlers
│   ├── cli.ts            # CLI argument parsing (meow)
│   ├── config.ts         # Config resolution (env vars + CLI + vault config)
│   ├── server.ts         # MCP Server setup (SDK initialization)
│   ├── transport.ts      # Stdio transport wrapper + JSON-RPC framing
│   ├── errors.ts         # Error taxonomy (VaultError, PathTraversalError, etc.)
│   ├── logger.ts         # Structured logging (pino, JSON to stderr)
│   ├── cache.ts          # File tree cache + tag index cache
│   ├── handlers/
│   │   ├── tools.ts      # Tool definitions + dispatcher
│   │   ├── resources.ts  # Resource definitions + dispatcher
│   │   └── prompts.ts    # Prompt definitions + renderer
│   ├── engine/
│   │   ├── vault.ts      # Core VaultEngine class (CRUD, search, etc.)
│   │   ├── parser.ts     # Frontmatter parser (wraps gray-matter)
│   │   ├── search.ts     # Search implementation (glob + substring)
│   │   ├── tags.ts       # Tag extraction and indexing
│   │   ├── backlinks.ts  # Backlink graph construction
│   │   └── daily.ts      # Daily note helpers
│   ├── security/
│   │   └── pathGuard.ts  # Vault boundary enforcement, path normalization, symlink rejection, deny-lists
│   └── types.ts          # Shared TypeScript interfaces
├── tests/
│   ├── engine.test.ts    # Vault engine unit tests
│   ├── security.test.ts  # Path traversal tests + property-based tests (fast-check)
│   ├── cache.test.ts     # Cache invalidation tests
│   ├── errors.test.ts    # Error taxonomy tests
│   ├── concurrency.test.ts # Concurrent access tests
│   ├── performance.test.ts # Large vault performance benchmarks
│   ├── gray-matter-roundtrip.test.ts # Frontmatter round-trip fidelity test
│   ├── windows.test.ts   # Windows-specific test cases
│   └── integration.test.ts # MCP protocol integration tests
├── fixtures/
│   └── sample-vault/     # Minimal Obsidian vault for testing
│       ├── .obsidian/
│       │   └── app.json
│       ├── daily/
│       ├── projects/
│       │   └── idea.md
│       ├── templates/
│       │   └── daily.md
│       ├── index.md
│       └── .memory-vault-bridge.json
├── dist/                 # Build output (gitignored)
├── package.json
├── tsconfig.json
├── tsup.config.ts
├── CHANGELOG.md
├── LICENSE
├── CONTRIBUTING.md
└── README.md
```

---

## 5. Phase Breakdown

### 5.1 Phase 1: MVP (Week 1–2)

**Goal:** A functional MCP server that OpenCode can discover and use for basic vault operations. Cut to minimal scope: 7 tools, 1 resource, 0 prompts.

| Task | Deliverable |
|------|-------------|
| Scaffold project | `package.json` (with `engines`, `files`, `bin` fields), `tsconfig.json`, `tsup.config.ts`, `vitest` + `fast-check` setup |
| Implement CLI parser | `cli.ts` with meow: positional vault path, `--readonly`, `--help`, `--version`, `--verbose` |
| Implement config resolver | `config.ts`: merge CLI → env vars (`VAULT_PATH`, `VAULT_READONLY`, `VAULT_EXTENSIONS`) |
| Implement error taxonomy | `errors.ts`: `VaultError` base + all subtypes |
| Implement structured logger | `logger.ts`: pino JSON to stderr, log schema with timestamp/level/tool/duration |
| Implement graceful shutdown | SIGTERM/SIGINT handlers, drain in-flight, cleanup |
| Implement stdio transport | `transport.ts` using `@modelcontextprotocol/server` |
| Implement Vault Engine (core) | `vault.ts`: read, create, update, append, delete, search, list, move, exists, batch_read |
| Implement Vault Cache | `cache.ts`: scan vault on startup, cache file list + mtime, cache tag index. Invalidate on read/write/delete. |
| Implement 7 core tools | `vault_read`, `vault_create`, `vault_update`, `vault_append`, `vault_delete`, `vault_search`, `vault_list` + `vault_move`, `vault_exists`, `vault_batch_read` |
| Implement 1 resource | `vault://{path}` |
| Implement 0 prompts | (prompts deferred to Phase 2) |
| Security: pathGuard | Full `pathGuard.ts`: realpath comparison, symlink rejection (`fs.lstat`), TOCTOU mitigation (fd-first pattern), deny-list (`.obsidian/`, `.git/`, `.env`, dotfiles), null-byte rejection, UNC path rejection, UTF-8 overlong rejection, case-insensitive on Windows |
| Health/readiness validation | Startup: vault path exists, is directory, is readable, contains `.obsidian/` or `.md` files. Exit with clear error if not. Log readiness on stderr. |
| Audit logging | Path guard rejections, deletes, writes logged to stderr for forensic review |
| Unit tests | pathGuard (property-based with `fast-check`), parser, search, tags, cache, errors |
| Integration tests | MCP protocol compliance against temp vault (`os.tmpdir()`) |
| Windows-specific tests | Case-insensitive, backslash, UNC, long paths >260, spaces |
| Concurrent access test | Same-file concurrent access test |
| Large vault performance test | Benchmark with 1k+ files |
| Gray-matter round-trip test | Parse → stringify → parse fidelity |
| Coverage | 80% line coverage for pathGuard + vault engine, 60% overall |
| CI | GitHub Actions: test + lint on push/PR (Linux + Windows + macOS) |
| Security audit | Perform after Phase 1, before Phase 2 begins |
| README + usage docs | Install, configure `opencode.json`, run |

**Phase 1 Success Criteria:**
- `npx memory-vault-bridge /path/to/vault` starts without error.
- Startup validation passes: vault exists, is a directory, is readable, contains `.obsidian/` or `.md` files.
- OpenCode lists all 10 tools after discovery.
- CRUD operations on `.md` files with YAML frontmatter are correct.
- No path traversal outside the vault is possible (including symlinks).
- `vault_delete` defaults to move-to-trash; `permanent: true` required for hard delete.
- All audit events logged to stderr.
- **Milestone: All Phase 1 tests pass on Linux + Windows + macOS.**
- **Milestone: Security audit completed. No critical findings unmitigated.**

### 5.2 Phase 2: Enhancements (Week 3–4)

**Prerequisites:** All Phase 1 milestone criteria met. Security audit complete with no critical findings.

| Feature | Description |
|---------|-------------|
| **Full-text search** | Replace simple `includes` with `fuse.js` or `flexsearch` for fuzzy, ranked search. |
| **Backlink graph** | `vault_backlinks` tool returns incoming/outgoing links for a note. Build a simple in-memory graph on startup. `[[WikiLink\|Alias]]` alias resolution — resolve aliases to their target note. |
| **Property CRUD** | `vault_property_get`, `vault_property_set`, `vault_property_delete` for YAML frontmatter. `vault_property_set` uses replace semantics (always replace key, never merge arrays). |
| **Daily note auto-create** | `vault_daily_note` creates the daily note if it doesn't exist, with configurable templates. |
| **Templates** | `vault_create_from_template` — copy a note from a `templates/` folder, with simple `{{variable}}` interpolation. |
| **Batch operations** | `vault_batch_update` for updating multiple notes in one call. |
| **Resources** | `vault://tags` (with pagination), `vault://recent` (with configurable limit parameter), `vault://daily` |
| **Prompts** | `summarize_session`, `capture_insight`, `daily_standup`, `recall_context`, `link_notes`, `export_summary`, `find_orphans` |
| **Resource: `vault://graph`** | Exposes a JSON representation of the link graph. |
| **Resource: `vault://search?q=`** | Read-only resource that runs a search and returns results. |
| **Configuration file** | Support `.memory-vault-bridge.json` in the vault root for templates, daily note format, etc. |

### 5.3 Phase 3: Production (Week 5+)

**Prerequisites:** Phase 2 complete. Version bump to `1.0.0`.

| Feature | Description |
|---------|-------------|
| **Watcher / hot reload** | Use `chokidar` to watch for external changes and invalidate caches. |
| **Plugin system** | Allow custom JS plugins in `.memory-vault-bridge/plugins/` to register custom tools. |
| **Obsidian REST API bridge** | Optional mode: if Obsidian is running with the Local REST API plugin, use its endpoints instead of direct `fs` for live edit detection. |
| **Multi-vault** | Allow passing multiple vault paths or a `.vaults.json` manifest. |
| **Performance** | Benchmark against vaults with 10k+ notes; optimize file tree caching. |
| **CI/CD** | GitHub Actions for tests, lint, auto-publish on tag. |
| **Canvas file handling** | Explicitly reject `.canvas` files or handle as JSON (don't silently ignore). |

---

## 6. Core API / Tool Design

### 6.1 Tool Naming Convention

All tools prefixed with `vault_` to avoid collision with other MCP servers.

### 6.2 Phase 1 Tool Definitions

| # | Tool | Args (Zod schema) | Returns |
|---|------|-------------------|---------|
| 1 | `vault_read` | `path: string` | `{ content: string, frontmatter: object, body: string, embeds: string[] }` |
| 2 | `vault_create` | `path: string, content?: string, frontmatter?: object` | `{ path: string, success: boolean }` |
| 3 | `vault_update` | `path: string, content?: string, frontmatter?: object, createIfNotExists?: boolean` | `{ path: string, success: boolean, created: boolean }` |
| 4 | `vault_append` | `path: string, text: string` | `{ path: string, success: boolean, newLength: number }` |
| 5 | `vault_delete` | `path: string, permanent?: boolean` | `{ path: string, success: boolean, permanent: boolean }` |
| 6 | `vault_search` | `query: string, limit?: number, tag?: string, directory?: string` | `{ results: Array<{path, score, excerpt}> }` |
| 7 | `vault_list` | `directory?: string, pattern?: string` | `{ files: Array<{path, mtime, size, tags: string[], frontmatter: object}> }` |
| 8 | `vault_move` | `from: string, to: string` | `{ from: string, to: string, success: boolean }` |
| 9 | `vault_exists` | `path: string` | `{ exists: boolean, path: string }` |
| 10 | `vault_batch_read` | `paths: string[]` | `{ results: Array<{path, content, frontmatter, body, exists}> }` |

### 6.3 Phase 2 Tool Definitions (Deferred from Original)

| # | Tool | Args (Zod schema) | Returns |
|---|------|-------------------|---------|
| 11 | `vault_backlinks` | `path: string` | `{ incoming: string[], outgoing: string[], aliases: Record<string, string> }` |
| 12 | `vault_property_get` | `path: string, key: string` | `{ value: any }` |
| 13 | `vault_property_set` | `path: string, key: string, value: any` | `{ path: string, success: boolean }` |
| 14 | `vault_daily_note` | `date?: string (YYYY-MM-DD)` | `{ path: string, created?: boolean }` |
| 15 | `vault_property_delete` | `path: string, key: string` | `{ path: string, success: boolean }` |
| 16 | `vault_create_from_template` | `template: string, path: string, variables?: Record<string, string>` | `{ path: string, success: boolean }` |
| 17 | `vault_batch_update` | `updates: Array<{path, content?, frontmatter?}>` | `{ results: Array<{path, success, error?}> }` |

### 6.4 Detailed Spec: `vault_read`

**Input Schema (Zod):**
```ts
z.object({
  path: z.string().min(1).describe("Relative path within the vault, e.g. 'projects/idea.md'")
})
```

**Logic:**
1. Resolve `path` against the vault root.
2. Run `pathGuard` (§9.1) to enforce boundary, reject symlinks, deny-list.
3. Open file descriptor with `fs.open()`, `fstat` the fd, validate real path of fd against vault boundary (TOCTOU mitigation — see §9.5), then read from fd.
4. Parse with `gray-matter`.
5. Scan body for `![[Embed]]` patterns and include `embeds` array in response.
6. Return:
```json
{
  "content": "raw markdown including frontmatter",
  "frontmatter": { "tags": ["idea"], "created": "2026-05-16" },
  "body": "# Heading\n\nBody text...",
  "embeds": ["image.png", "other-note"]
}
```

**Error behavior:** `FileNotFoundError` → MCP `isError: true` with message. `PathTraversalError` → MCP `isError: true`. `PermissionError` → MCP `isError: true`. See §13.

### 6.5 Detailed Spec: `vault_create`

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
3. Validate extension is in allowed list.
4. If `frontmatter` is present and `content` is absent → content = `""`.
5. If `frontmatter` is present → serialize with `gray-matter.stringify(content, frontmatter)`.
6. Write with `fs.promises.writeFile(path, fullContent, { flag: 'wx' })` → fails if already exists.
7. Invalidate cache entry for this path.
8. Audit log: write operation.
9. Return success / failure.

**Error behavior:** File already exists → MCP `isError: true`. Extension not allowed → `ValidationError` → MCP `isError: true`.

### 6.6 Detailed Spec: `vault_update`

**Input Schema:**
```ts
z.object({
  path: z.string().min(1),
  content: z.string().optional(),
  frontmatter: z.record(z.any()).optional(),
  createIfNotExists: z.boolean().default(false).describe("If true, create the file if it doesn't exist (upsert mode)")
})
```

**Logic:**
1. Resolve `path` against vault root.
2. Run `pathGuard`.
3. Validate extension.
4. If file exists:
   a. Read existing file (TOCTOU-safe: open fd, fstat, validate, read from fd).
   b. Parse existing frontmatter with `gray-matter`.
   c. If `frontmatter` provided → shallow merge into existing frontmatter.
   d. If `content` provided → replace body.
   e. Validate merged frontmatter can round-trip through `gray-matter.stringify` → `gray-matter` (mitigate "LLM writes malformed frontmatter" risk).
   f. Re-serialize and write.
5. If file does not exist and `createIfNotExists` is true → behave like `vault_create`.
6. If file does not exist and `createIfNotExists` is false → `FileNotFoundError` → MCP `isError: true`.
7. Invalidate cache entry.
8. Audit log: write operation.
9. Return `{ path, success: true, created: boolean }`.

### 6.7 Detailed Spec: `vault_append`

**Input Schema:**
```ts
z.object({
  path: z.string().min(1),
  text: z.string().min(1)
})
```

**Logic:**
1. Resolve `path` against vault root.
2. Run `pathGuard`.
3. Read existing file content.
4. **Newline separator behavior:** If the existing file content does not end with a newline (`\n`), prepend a newline before the appended text. Then append `text`.
5. Write the updated content.
6. Invalidate cache entry.
7. Return `{ path, success: true, newLength: number }`.

### 6.8 Detailed Spec: `vault_delete`

**Input Schema:**
```ts
z.object({
  path: z.string().min(1),
  permanent: z.boolean().default(false).describe("If true, permanently delete. If false (default), move to .trash/ inside the vault.")
})
```

**Logic:**
1. Resolve `path` against vault root.
2. Run `pathGuard`.
3. If `permanent` is `false` (default):
   a. Move file to `.trash/{relativePath}` inside the vault.
   b. Create `.trash/` directory structure if needed.
   c. Audit log: delete (trash) operation.
4. If `permanent` is `true`:
   a. Hard delete with `fs.promises.unlink`.
   b. Audit log: delete (permanent) operation.
5. Invalidate cache entry.
6. Return `{ path, success: true, permanent: boolean }`.

**Design decision:** No `confirm` boolean parameter — it is security theater since the LLM will always pass `confirm: true`. Default move-to-trash provides real safety.

### 6.9 Detailed Spec: `vault_search`

**Input Schema:**
```ts
z.object({
  query: z.string().min(1),
  limit: z.number().int().min(1).max(100).default(10),
  tag: z.string().optional().describe("Filter results to notes with this tag"),
  directory: z.string().optional().describe("Filter results to notes within this directory")
})
```

**Logic (Phase 1):**
1. Use cached file list (from Vault Cache) instead of scanning filesystem.
2. If `tag` filter provided → filter by tag index cache.
3. If `directory` filter provided → filter by path prefix.
4. Case-insensitive `includes` on file names and body text.
5. Read matching files, filter, return top `limit`.
6. Return `{ results: [{path, score, excerpt}] }`.

### 6.10 Detailed Spec: `vault_list`

**Input Schema:**
```ts
z.object({
  directory: z.string().optional().describe("List files in this directory (default: vault root)"),
  pattern: z.string().optional().describe("Glob pattern to filter files (e.g. 'projects/*.md')")
})
```

**Logic:**
1. Use cached file list.
2. If `directory` provided → filter to that directory.
3. If `pattern` provided → filter with `minimatch`.
4. Return file entries including `tags` (from tag index cache) and `frontmatter` subset (top-level keys + values, depth-limited to avoid large responses).
5. Return `{ files: [{path, mtime, size, tags: string[], frontmatter: object}] }`.

### 6.11 Detailed Spec: `vault_move`

**Input Schema:**
```ts
z.object({
  from: z.string().min(1).describe("Current relative path"),
  to: z.string().min(1).describe("New relative path")
})
```

**Logic:**
1. Resolve both `from` and `to` against vault root.
2. Run `pathGuard` on both.
3. Validate extension on `to`.
4. Rename atomically with `fs.promises.rename(from, to)`.
5. Invalidate cache entries for both paths.
6. Audit log: move operation.
7. Return `{ from, to, success: true }`.

**Error behavior:** Source not found → `FileNotFoundError` → MCP `isError: true`. Destination exists → `ValidationError` → MCP `isError: true`.

### 6.12 Detailed Spec: `vault_exists`

**Input Schema:**
```ts
z.object({
  path: z.string().min(1).describe("Relative path to check")
})
```

**Logic:**
1. Resolve `path` against vault root.
2. Run `pathGuard`.
3. Check `fs.promises.access(path, fs.constants.F_OK)`.
4. Return `{ exists: boolean, path }` — no error if file doesn't exist, just `exists: false`.

### 6.13 Detailed Spec: `vault_batch_read`

**Input Schema:**
```ts
z.object({
  paths: z.array(z.string().min(1)).min(1).max(50).describe("Array of relative paths to read (max 50)")
})
```

**Logic:**
1. For each path in `paths`:
   a. Resolve, run `pathGuard`.
   b. Attempt read (TOCTOU-safe pattern).
   c. Parse with `gray-matter`.
   d. Scan for `![[Embed]]`.
2. Return results array where each entry has `{path, content, frontmatter, body, exists}`.
3. If a file doesn't exist, include it with `exists: false` and empty content — do not fail the entire batch.

### 6.14 Detailed Spec: `vault_property_set` (Phase 2)

**Input Schema:**
```ts
z.object({
  path: z.string().min(1),
  key: z.string().min(1),
  value: z.any()
})
```

**Replace Semantics:** Always replaces the value at `key`. Never merges arrays. If `key` was `tags: ["a", "b"]` and you set `value: ["c"]`, the result is `tags: ["c"]` — not `tags: ["a", "b", "c"]`. This is explicit and unambiguous for the LLM.

---

## 7. Resource & Prompt Design

### 7.1 Resources (Read-Only)

Resources are accessed by URI and return content or metadata.

| URI | Phase | Description | Returns |
|-----|-------|-------------|---------|
| `vault://{relativePath}` | 1 | Read a specific note | Plain markdown or JSON (based on Accept header if HTTP; raw string if stdio) |
| `vault://tags` | 2 | List all tags with counts | JSON array `[{name, count}]` with pagination support: `vault://tags?page=1&perPage=50` |
| `vault://recent` | 2 | Recently modified notes | JSON array `[{path, mtime}]` sorted by `mtime` desc, configurable limit: `vault://recent?limit=10` (default 10) |
| `vault://daily` | 2 | Today's daily note | Content of today's daily note (creates if not exists when used with `vault_daily_note` tool) |
| `vault://graph` | 2 | Full link graph | JSON adjacency list `{ "Note A": ["Note B", "Note C"], ... }` |
| `vault://search?q=` | 2 | Read-only search resource | JSON search results |

### 7.2 Prompts

Prompts are reusable slash-command style templates that OpenCode can invoke.

| Prompt | Phase | Description | Template |
|--------|-------|-------------|----------|
| `summarize_session` | 2 | Summarize the current work session into a log note | "Summarize the following conversation into a concise paragraph for my memory vault. Include key decisions and action items." |
| `capture_insight` | 2 | Capture a quick insight into the vault | "Write the following insight into a new note in the vault under `insights/YYYY-MM-DD-insight.md`. Include relevant tags." |
| `daily_standup` | 2 | Generate a daily standup from activity | "Read my daily note for today and list what I worked on, what I plan to do, and any blockers." |
| `recall_context` | 2 | Recall relevant context from the vault for the current task | "Search the vault for notes related to the following topic. Summarize the most relevant findings and present them as context for the current task." |
| `link_notes` | 2 | Suggest and create wiki links between related notes | "Analyze the given note and suggest other notes in the vault that should be linked to it. Create `[[WikiLink]]` references where appropriate." |
| `export_summary` | 2 | Export a summary of a topic as a new note | "Search the vault for all notes related to the given topic. Compile a comprehensive summary note with proper citations (wiki links) to source notes." |
| `find_orphans` | 2 | Find orphan notes with no incoming or outgoing links | "Scan the vault for notes that have no incoming or outgoing `[[WikiLink]]` references. List them and suggest potential connections." |

---

## 8. Configuration

### 8.1 CLI Specification

```
memory-vault-bridge <vault-path> [options]

Arguments:
  vault-path              Absolute or relative path to the Obsidian vault

Options:
  --readonly              Run in read-only mode (no write/delete operations allowed)
  --verbose               Enable debug-level logging
  --help                  Show help text
  --version               Show version number

Environment Variables:
  VAULT_PATH              Fallback vault path when no CLI argument provided
  VAULT_READONLY          Set to "true" or "1" for read-only mode
  VAULT_EXTENSIONS        Comma-separated list of allowed extensions (default: ".md,.markdown,.txt")
```

**Resolution order:** CLI arg → env var → error (vault path is required).

**`~` expansion:** If the vault path starts with `~`, replace with `os.homedir()`. This handles cases where the shell doesn't expand `~` (e.g., when launched by OpenCode).

```ts
// src/cli.ts
import meow from "meow";
import path from "path";
import os from "os";

const cli = meow(`
  Usage
    $ memory-vault-bridge <vault-path>

  Options
    --readonly     Run in read-only mode
    --verbose      Enable debug-level logging
    --help         Show this help
    --version      Show version

  Environment
    VAULT_PATH       Fallback vault path
    VAULT_READONLY   Set to "true" or "1" for read-only mode
    VAULT_EXTENSIONS Comma-separated allowed extensions (default: ".md,.markdown,.txt")
`, {
  importMeta: import.meta,
  flags: {
    readonly: { type: "boolean", default: false },
    verbose: { type: "boolean", default: false },
  },
});

function resolveVaultPath(input: string | undefined): string {
  const raw = input ?? process.env.VAULT_PATH;
  if (!raw) {
    console.error("Error: Vault path required. Provide as CLI argument or VAULT_PATH env var.");
    process.exit(1);
  }
  const expanded = raw.startsWith("~") ? path.join(os.homedir(), raw.slice(1)) : raw;
  return path.resolve(expanded);
}
```

### 8.2 OpenCode Integration (`opencode.json`)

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

**Note:** The `opencode.json` MCP config schema above matches the OpenCode MCP server specification. The `type: "local"` field indicates a local subprocess with stdio transport. The `command` array is the full invocation including arguments.

### 8.3 Alternative: Global Config with `~` Expansion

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

> **Note:** `~` expansion is handled by the server itself using `os.homedir()` — it does not rely on the shell.

### 8.4 Read-Only Mode

```json
{
  "mcp": {
    "memory-vault": {
      "type": "local",
      "command": [
        "npx",
        "memory-vault-bridge",
        "/path/to/vault",
        "--readonly"
      ]
    }
  }
}
```

In read-only mode, `vault_create`, `vault_update`, `vault_append`, `vault_delete`, and `vault_move` return `PermissionError` → MCP `isError: true`.

### 8.5 Optional Vault-Level Config (Phase 2)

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

### 8.6 Startup Vault Validation

On startup, the server validates the vault path:

1. Path must exist (`fs.access`).
2. Path must be a directory (`fs.stat` → `isDirectory()`).
3. Path must be readable (`fs.access`, `fs.constants.R_OK`).
4. Path must contain either a `.obsidian/` directory OR at least one `.md` file (recursive scan to depth 2).
5. If any check fails → exit with clear error message to stderr.

```ts
// src/config.ts (excerpt)
async function validateVaultPath(vaultPath: string): Promise<void> {
  try {
    await fs.promises.access(vaultPath, fs.constants.R_OK);
  } catch {
    console.error(`Error: Vault path is not readable: ${vaultPath}`);
    process.exit(1);
  }
  const stat = await fs.promises.stat(vaultPath);
  if (!stat.isDirectory()) {
    console.error(`Error: Vault path is not a directory: ${vaultPath}`);
    process.exit(1);
  }
  const hasObsidian = await fs.promises.access(path.join(vaultPath, ".obsidian"), fs.constants.F_OK).then(() => true).catch(() => false);
  if (!hasObsidian) {
    const entries = await fs.promises.readdir(vaultPath, { recursive: true });
    const hasMd = entries.some(e => String(e).endsWith(".md"));
    if (!hasMd) {
      console.error(`Error: Vault path contains no .obsidian/ folder and no .md files: ${vaultPath}`);
      process.exit(1);
    }
  }
  logger.info({ vaultPath }, "Vault validation passed");
}
```

---

## 9. Security Considerations

### 9.1 Vault Boundary (Path Traversal Prevention)

**Threat:** A malicious prompt could attempt `vault_read({ path: "../.ssh/id_rsa" })`.

**Mitigation (`pathGuard`):**
1. Resolve the requested path using `path.resolve(vaultRoot, userPath)`.
2. Resolve `vaultRoot` to an absolute, real path using `fs.realpathSync` at startup.
3. On Windows: use `fs.realpathSync` on BOTH the vault root and the resolved path before comparison. Alternatively, lowercase both paths on Windows (`target.toLowerCase().startsWith(root.toLowerCase() + path.sep)`).
4. Ensure the resolved requested path **starts with** the resolved vault root + `path.sep`.
5. Reject any request that fails this check with `PathTraversalError`.

```ts
// src/security/pathGuard.ts
import path from "path";
import fs from "fs";
import os from "os";
import { PathTraversalError, ValidationError } from "../errors.js";

const DENIED_SEGMENTS = [".obsidian", ".git", ".env", ".trash"];
const DENIED_PREFIXES = [".git", ".env"];

function isWindows(): boolean {
  return os.platform() === "win32";
}

function pathsEqual(a: string, b: string): boolean {
  if (isWindows()) {
    return a.toLowerCase() === b.toLowerCase();
  }
  return a === b;
}

function pathsStartsWith(target: string, prefix: string): boolean {
  if (isWindows()) {
    return target.toLowerCase().startsWith(prefix.toLowerCase() + path.sep) ||
           pathsEqual(target, prefix);
  }
  return target.startsWith(prefix + path.sep) || target === prefix;
}

export function resolveVaultPath(vaultRoot: string, userPath: string): string {
  // Reject null bytes (UTF-8 overlong / injection)
  if (userPath.includes("\0")) {
    throw new ValidationError("Path contains null bytes");
  }

  // Reject non-ASCII path segments that could be overlong encodings
  // (Control characters U+0000-U+001F already rejected by null byte check above)

  const normalized = path.normalize(userPath);

  // Reject UNC paths on Windows
  if (isWindows() && (normalized.startsWith("\\\\?\\") || normalized.startsWith("\\\\") || /^[A-Za-z]:\\\\/.test(normalized))) {
    // Allow only properly resolved local paths
    if (normalized.startsWith("\\\\?\\") || normalized.startsWith("\\\\")) {
      throw new PathTraversalError("UNC paths are not allowed");
    }
  }

  const target = path.resolve(vaultRoot, normalized);
  const root = fs.realpathSync(vaultRoot);

  // Case-insensitive comparison on Windows
  if (!pathsStartsWith(target, root)) {
    // Try realpath on target too (handles symlinks that resolve inside vault)
    try {
      const realTarget = fs.realpathSync(target);
      if (!pathsStartsWith(realTarget, root)) {
        throw new PathTraversalError("Path traversal detected: requested path is outside the vault.");
      }
    } catch (e) {
      if (e instanceof PathTraversalError) throw e;
      // realpathSync failed (file doesn't exist) — still check the logical path
      throw new PathTraversalError("Path traversal detected: requested path is outside the vault.");
    }
  }

  return target;
}
```

### 9.2 Deny-List for Sensitive Directories

**Threat:** Accessing `.obsidian/` config, `.git/` history, `.env` secrets, or other dotfiles.

**Mitigation:** After path resolution, check each path segment against a deny-list:

```ts
function checkDenyList(resolvedPath: string, vaultRoot: string): void {
  const relative = path.relative(vaultRoot, resolvedPath);
  const segments = relative.split(path.sep);

  for (const segment of segments) {
    // Deny .obsidian/, .git/, .env, and dotfiles
    if (DENIED_SEGMENTS.includes(segment)) {
      throw new PathTraversalError(`Access denied: "${segment}" directory is not accessible`);
    }
    if (segment.startsWith(".") && DENIED_PREFIXES.some(p => segment.startsWith(p))) {
      throw new PathTraversalError(`Access denied: dotfile "${segment}" is not accessible`);
    }
  }
}
```

### 9.3 Symlink Attack Prevention (CRITICAL — Phase 1)

**Threat:** A symlink inside the vault points outside it. Reading the symlink would escape the vault boundary.

**Mitigation (Phase 1 — not deferred to Phase 3):**
1. Before any file operation, use `fs.lstat()` to check if the path is a symlink.
2. If it is a symlink → reject with `PathTraversalError`.
3. Alternatively, use `fs.realpath()` + re-check vault boundary after resolution.

```ts
async function rejectSymlinks(filePath: string): Promise<void> {
  const lstat = await fs.promises.lstat(filePath);
  if (lstat.isSymbolicLink()) {
    throw new PathTraversalError("Symlinks are not allowed inside the vault");
  }
}
```

### 9.4 TOCTOU Mitigation (Critical Section)

**Threat:** Time-of-check-to-time-of-use: file is validated then replaced by a symlink before read.

**Mitigation — fd-first pattern:**
1. Open the file descriptor first with `fs.open()`.
2. `fstat` the fd to get file metadata.
3. Validate the real path of the fd (`fs.realpathSync("/proc/self/fd/N")` on Linux, `fs.realpathSync` on the path on Windows).
4. Re-check vault boundary on the real path.
5. Read from the fd, not the original path.

```ts
async function safeReadFile(filePath: string, vaultRoot: string): Promise<Buffer> {
  // Step 1: Open fd
  const fd = await fs.promises.open(filePath, "r");
  try {
    // Step 2: fstat to verify it's a regular file
    const stat = await fd.stat();
    if (!stat.isFile()) {
      throw new ValidationError("Path does not point to a regular file");
    }

    // Step 3: Validate real path of fd
    const realPath = fs.realpathSync(filePath);
    if (!pathsStartsWith(realPath, fs.realpathSync(vaultRoot))) {
      throw new PathTraversalError("TOCTOU: real path of file descriptor is outside vault");
    }

    // Step 4: Read from fd
    const buffer = Buffer.alloc(stat.size);
    await fd.read(buffer, 0, stat.size, 0);
    return buffer;
  } finally {
    await fd.close();
  }
}
```

### 9.5 Allowed File Extensions

**Threat:** Overwriting non-markdown files (e.g., `.js`, `.json`, `.exe`).

**Mitigation:**
- Allowed extensions are configurable via `VAULT_EXTENSIONS` env var (default: `.md, .markdown, .txt`).
- `vault_create`, `vault_update`, `vault_append`, `vault_move` → reject if the target extension is not in the allowed list.
- `vault_read` → allow reading allowed extensions only (Phase 1).
- **Canvas files (`.canvas`):** explicitly rejected. They are JSON, not markdown. Do not silently ignore — return `ValidationError` explaining that `.canvas` files are not supported.

```ts
function validateExtension(filePath: string, allowedExtensions: string[]): void {
  const ext = path.extname(filePath).toLowerCase();
  if (ext === ".canvas") {
    throw new ValidationError("Canvas files (.canvas) are not supported. Use the Obsidian app to edit canvas files.");
  }
  if (!allowedExtensions.includes(ext)) {
    throw new ValidationError(`File extension "${ext}" is not allowed. Allowed: ${allowedExtensions.join(", ")}`);
  }
}
```

### 9.6 Input Sanitization

- All tool arguments validated with **Zod** schemas.
- `path` arguments must not contain null bytes (`\0`).
- `frontmatter` values must be scalar (string, number, boolean, array of scalars). No nested objects beyond depth 2 to avoid YAML bombs.
- Frontmatter is validated before `gray-matter.stringify` to mitigate "LLM writes malformed frontmatter" risk.

### 9.7 Deletion Safety

- Default behavior: **move to `.trash/`** inside the vault (not a boolean `confirm` parameter — that's security theater).
- `permanent: true` flag for hard delete (rare, intentional use).
- All delete operations (both trash and permanent) are audit-logged.
- No `confirm` boolean parameter — the LLM will always pass `confirm: true`, making it meaningless.

### 9.8 Audit Logging

All security-relevant events are logged to stderr for forensic review:

| Event | Log Level | Fields |
|-------|-----------|--------|
| Path traversal attempt | `warn` | `path, vaultRoot, resolved, error` |
| Deny-list rejection | `warn` | `path, deniedSegment` |
| Symlink rejection | `warn` | `path` |
| File delete (trash) | `info` | `path, destination` |
| File delete (permanent) | `warn` | `path` |
| File write / create / update | `info` | `path, operation` |
| File move | `info` | `from, to` |
| Read-only mode violation | `warn` | `tool, path` |
| Extension rejection | `warn` | `path, extension` |

---

## 10. Caching Strategy

### 10.1 Phase 1: Basic File-Tree Cache

Even Phase 1 needs a cache to make search viable on large vaults. Scanning every file on every search is O(n) with filesystem I/O — unacceptable for 1k+ notes.

**Cache structure:**
```ts
// src/cache.ts
interface FileEntry {
  path: string;           // Relative path within vault
  absolutePath: string;   // Absolute path on disk
  mtime: number;          // Last modified time (ms since epoch)
  size: number;           // File size in bytes
  tags: string[];         // Extracted tags (from frontmatter + inline #tags)
}

interface VaultCache {
  files: Map<string, FileEntry>;  // Keyed by relative path
  tagIndex: Map<string, Set<string>>;  // Tag → Set of relative paths
  lastScan: number;               // Timestamp of last full scan
}
```

**Startup:**
1. Recursively scan vault directory (respecting extension allowlist and deny-list).
2. For each `.md` file: stat for mtime/size, extract tags (frontmatter `tags:` + inline `#tag`).
3. Build `files` map and `tagIndex`.

**Invalidation:**
- On `vault_create` → add entry to cache.
- On `vault_update`, `vault_append` → update mtime, re-extract tags.
- On `vault_delete`, `vault_move` → remove/add entries, update tag index.

**Usage:**
- `vault_search` → filter from cache (no filesystem scan needed).
- `vault_list` → list from cache.
- `vault_tags` (Phase 2) → read from `tagIndex`.

### 10.2 Phase 3: Watcher-Based Cache

When `chokidar` is added in Phase 3:
- Watch for file system changes.
- Invalidate cache entries on `add`, `change`, `unlink` events.
- Full rebuild on `addDir`, `unlinkDir`.

---

## 11. Logging Specification

### 11.1 Log Levels

| Level | When Used |
|-------|-----------|
| `debug` | Detailed internal state (cache hits/misses, path resolution steps). Enabled by `--verbose` flag. |
| `info` | Tool calls, startup/readiness, write operations, cache invalidations. |
| `warn` | Security events (path guard rejections, symlink rejections, read-only violations), permanent deletes. |
| `error` | Unhandled errors, filesystem failures, MCP protocol errors. |

### 11.2 Log Schema

Every log entry is structured JSON written to stderr:

```json
{
  "level": 30,
  "time": 1747392000000,
  "tool": "vault_read",
  "duration": 12,
  "path": "projects/idea.md",
  "msg": "tool call completed"
}
```

**Fields:**

| Field | Required | Description |
|-------|----------|-------------|
| `level` | Yes | Pino numeric level (10=trace, 20=debug, 30=info, 40=warn, 50=error, 60=fatal) |
| `time` | Yes | ISO timestamp (epoch ms) |
| `msg` | Yes | Human-readable message |
| `tool` | Conditional | Tool name (for tool call logs) |
| `duration` | Conditional | Duration in ms (for tool call logs) |
| `error` | Conditional | Error message (for error/warn logs) |
| `path` | Conditional | File path involved (for security/tool logs) |

### 11.3 What Gets Logged

| Event | Level | Always? |
|-------|-------|---------|
| Every tool call (start + end) | `info` | Yes |
| Tool call duration | `info` | Yes |
| Path guard rejection | `warn` | Yes |
| Deny-list rejection | `warn` | Yes |
| Symlink rejection | `warn` | Yes |
| Delete operation (trash) | `info` | Yes |
| Delete operation (permanent) | `warn` | Yes |
| Write / create / update operation | `info` | Yes |
| Read-only violation attempt | `warn` | Yes |
| Cache invalidation | `debug` | Only with `--verbose` |
| Cache hit/miss | `debug` | Only with `--verbose` |
| Startup / readiness | `info` | Yes |
| Graceful shutdown | `info` | Yes |

### 11.4 Implementation

```ts
// src/logger.ts
import pino from "pino";

export const logger = pino({
  name: "memory-vault-bridge",
  level: process.env.LOG_LEVEL ?? "info",
  transport: process.env.NODE_ENV === "development"
    ? { target: "pino-pretty", options: { colorize: true } }
    : undefined,
});
```

---

## 12. Graceful Shutdown

### 12.1 Signal Handlers

```ts
// src/index.ts (excerpt)
let inFlight = 0;
const shutdownRequested = { value: false };

function gracefulShutdown(signal: string): void {
  logger.info({ signal }, "Shutdown requested, draining in-flight requests");
  shutdownRequested.value = true;

  const drainTimeout = setTimeout(() => {
    logger.warn("Drain timeout exceeded, forcing exit");
    process.exit(1);
  }, 5000);

  // Wait for in-flight requests to complete
  const checkDrain = setInterval(() => {
    if (inFlight === 0) {
      clearInterval(checkDrain);
      clearTimeout(drainTimeout);
      logger.info("All in-flight requests completed, exiting");
      process.exit(0);
    }
  }, 100);
}

process.on("SIGTERM", () => gracefulShutdown("SIGTERM"));
process.on("SIGINT", () => gracefulShutdown("SIGINT"));
```

### 12.2 In-Flight Tracking

Each tool handler increments `inFlight` on entry and decrements on exit (in a `finally` block). New requests are rejected after `shutdownRequested.value` is true.

---

## 13. Error Handling Strategy

### 13.1 Error Taxonomy

```ts
// src/errors.ts
export class VaultError extends Error {
  constructor(
    message: string,
    public readonly code: string,
    public readonly statusCode: number = 500
  ) {
    super(message);
    this.name = "VaultError";
  }
}

export class PathTraversalError extends VaultError {
  constructor(message: string = "Path traversal detected") {
    super(message, "PATH_TRAVERSAL", 403);
    this.name = "PathTraversalError";
  }
}

export class FileNotFoundError extends VaultError {
  constructor(path: string) {
    super(`File not found: ${path}`, "FILE_NOT_FOUND", 404);
    this.name = "FileNotFoundError";
  }
}

export class PermissionError extends VaultError {
  constructor(message: string = "Permission denied") {
    super(message, "PERMISSION_DENIED", 403);
    this.name = "PermissionError";
  }
}

export class ValidationError extends VaultError {
  constructor(message: string) {
    super(message, "VALIDATION_ERROR", 400);
    this.name = "ValidationError";
  }
}

export class ConcurrencyError extends VaultError {
  constructor(message: string = "Concurrent modification conflict") {
    super(message, "CONCURRENCY_ERROR", 409);
    this.name = "ConcurrencyError";
  }
}
```

### 13.2 Error Response Mapping

| Error Type | MCP Response | Behavior |
|------------|-------------|----------|
| `PathTraversalError` | `{ isError: true, content: [{ type: "text", text: "Access denied: path is outside the vault" }] }` | Never expose resolved path details to the client. |
| `FileNotFoundError` | `{ isError: true, content: [{ type: "text", text: "File not found: {path}" }] }` | Safe to include the requested path. |
| `PermissionError` | `{ isError: true, content: [{ type: "text", text: "Permission denied: {reason}" }] }` | Includes reason (read-only mode, fs permission). |
| `ValidationError` | `{ isError: true, content: [{ type: "text", text: "Validation error: {details}" }] }` | Includes what failed (extension, null byte, etc.). |
| `ConcurrencyError` | `{ isError: true, content: [{ type: "text", text: "Concurrent modification conflict, please retry" }] }` | Client should retry. |
| Zod parse failure | `{ isError: true, content: [{ type: "text", text: "Invalid arguments: {zodError.message}" }] }` | SDK handles this automatically. |
| Unexpected error | `{ isError: true, content: [{ type: "text", text: "Internal error" }] }` | Log full error to stderr, return generic message to client. Never expose stack traces. |

### 13.3 Every Tool Must Have Defined Error Behavior

| Tool | FileNotFoundError | PathTraversalError | PermissionError | ValidationError | ConcurrencyError |
|------|-------------------|--------------------|-----------------|-----------------|------------------|
| `vault_read` | `isError: true` | `isError: true` | `isError: true` | N/A | N/A |
| `vault_create` | N/A | `isError: true` | `isError: true` (readonly) | `isError: true` (ext, exists) | N/A |
| `vault_update` | `isError: true` (if !createIfNotExists) | `isError: true` | `isError: true` (readonly) | `isError: true` (ext, fm) | `isError: true` |
| `vault_append` | `isError: true` | `isError: true` | `isError: true` (readonly) | `isError: true` | `isError: true` |
| `vault_delete` | `isError: true` | `isError: true` | `isError: true` (readonly) | `isError: true` | N/A |
| `vault_search` | N/A | `isError: true` (dir) | `isError: true` | `isError: true` (limit) | N/A |
| `vault_list` | N/A | `isError: true` (dir) | `isError: true` | N/A | N/A |
| `vault_move` | `isError: true` (from) | `isError: true` | `isError: true` (readonly) | `isError: true` (ext, dest exists) | `isError: true` |
| `vault_exists` | N/A (returns exists:false) | `isError: true` | `isError: true` | N/A | N/A |
| `vault_batch_read` | Per-entry `exists:false` | Per-entry `isError: true` | Per-entry | Per-entry | N/A |

---

## 14. Concurrency Model

### 14.1 MCP SDK Request Serialization

The MCP SDK serializes incoming requests per the MCP specification — each `tools/call` request is processed sequentially by the SDK's internal message handler. This means for a single client (OpenCode), there is no concurrent access concern at the protocol level.

### 14.2 Same-File Concurrent Access

If multiple MCP clients connect to the same server (unlikely in Phase 1, possible in Phase 3), or if external processes modify files while the server is operating, same-file concurrent access is possible.

**Phase 1 mitigation:** The fd-first TOCTOU pattern (§9.4) handles the race between check and read. For writes, use `fs.promises.writeFile` with exclusive flags where appropriate.

**Phase 2+ mitigation:** If concurrent access becomes a concern, add a simple per-path operation queue:

```ts
// src/engine/queue.ts
const locks = new Map<string, Promise<void>>();

async function withFileLock<T>(filePath: string, fn: () => Promise<T>): Promise<T> {
  // Wait for any existing operation on this file
  const existing = locks.get(filePath) ?? Promise.resolve();
  const ourTurn = existing.then(() => undefined);
  locks.set(filePath, ourTurn.then(() => fn()).catch(() => {}));

  await ourTurn;
  const result = await fn();
  // Clean up if we're the last operation
  if (locks.get(filePath) === ourTurn) {
    locks.delete(filePath);
  }
  return result;
}
```

### 14.3 ConcurrencyError

If two operations genuinely conflict (e.g., both trying to create the same file), the second one receives a `ConcurrencyError` with `isError: true`.

---

## 15. Health / Readiness Validation

### 15.1 Startup Validation

The server validates its environment before accepting MCP requests:

1. **Vault path exists** — `fs.access(path, R_OK)`.
2. **Vault path is a directory** — `fs.stat(path).isDirectory()`.
3. **Vault path is readable** — `fs.access(path, R_OK)`.
4. **Vault contains `.obsidian/` or `.md` files** — scan to depth 2.
5. **Vault path is writable** (unless `--readonly`) — `fs.access(path, W_OK)`.

If any check fails → exit with clear error message to stderr.

### 15.2 Readiness Signal

After validation passes, log readiness to stderr:

```json
{
  "level": 30,
  "time": 1747392000000,
  "msg": "Memory Vault Bridge ready",
  "vaultPath": "/path/to/vault",
  "fileCount": 142,
  "readonly": false,
  "extensions": [".md", ".markdown", ".txt"]
}
```

---

## 16. Audit Logging

### 16.1 Audit Log Scope

All security-relevant events are logged to stderr as structured JSON (via `pino`). These logs are suitable for forensic review.

**Logged events:**
- Path guard rejections (traversal, deny-list, symlink)
- Delete operations (both trash and permanent)
- Write operations (create, update, append)
- Move operations
- Read-only mode violations
- Extension validation failures

### 16.2 Audit Log Format

```json
{
  "level": 40,
  "time": 1747392000000,
  "msg": "path guard rejection",
  "event": "path_guard_rejection",
  "tool": "vault_read",
  "requestedPath": "../.ssh/id_rsa",
  "resolvedPath": "/home/user/.ssh/id_rsa",
  "vaultRoot": "/home/user/vault"
}
```

> **Note:** `resolvedPath` is logged for forensic review but NEVER returned to the MCP client.

---

## 17. Testing Strategy

### 17.1 Unit Tests (Vitest)

| Module | Test Coverage | Details |
|--------|---------------|---------|
| `pathGuard.ts` | **80% line coverage target** | Path traversal attempts (double dots, symlinks, absolute paths, null bytes, UNC paths, overlong encodings, case-insensitive on Windows). **Property-based tests with `fast-check`:** random strings, Unicode, mixed separators, Windows paths. |
| `parser.ts` | 60% overall target | Parse files with/without frontmatter, malformed YAML, empty files. |
| `search.ts` | 60% overall target | Empty query, no matches, case-insensitive match, limit behavior, tag filter, directory filter. |
| `tags.ts` | 60% overall target | Extract inline `#tag`, frontmatter `tags: [...]`, mixed. |
| `backlinks.ts` | 60% overall target | Parse `[[WikiLink]]`, `[[Wiki Link\|Alias]]`, ignore code blocks. |
| `daily.ts` | 60% overall target | Date formatting, leap year, existing vs new note. |
| `cache.ts` | 60% overall target | Cache build, invalidation on create/update/delete, tag index. |
| `errors.ts` | 60% overall target | Error taxonomy, inheritance, code/message. |

### 17.2 Property-Based Testing with `fast-check`

```ts
// tests/security.test.ts (excerpt)
import fc from "fast-check";
import { resolveVaultPath } from "../src/security/pathGuard.js";

describe("pathGuard property-based tests", () => {
  fc.assert(
    fc.property(
      fc.string({ minLength: 1, maxLength: 200 }).filter(s => !s.includes("\0")),
      (userPath) => {
        // resolveVaultPath should never throw a non-VaultError
        // and should never return a path outside the vault
        try {
          const result = resolveVaultPath(vaultRoot, userPath);
          assert(result.startsWith(vaultRoot) || result === vaultRoot);
        } catch (e) {
          assert(e instanceof VaultError);
        }
      }
    ),
    { numRuns: 1000 }
  );
});
```

**Property-based test cases for pathGuard:**
- Random strings (any printable ASCII + Unicode)
- Mixed path separators (`/` and `\`)
- Windows-style paths (`C:\`, `\\?\`, `\\SERVER\`)
- Paths with spaces, emoji, CJK characters
- Paths with multiple consecutive dots
- Paths with URL-encoded characters

### 17.3 Windows-Specific Test Cases

| Test Case | Expected Behavior |
|-----------|-------------------|
| `vault_read({ path: "Projects/IDEA.md" })` on vault with `projects/idea.md` | Case-insensitive match on Windows |
| `vault_read({ path: "folder\\note.md" })` | Backslash handled as separator |
| `vault_read({ path: "\\\\server\\share\\file" })` | UNC path rejected |
| `vault_read({ path: "a".repeat(300) + ".md" })` | Long path (>260 chars) handled or rejected gracefully |
| `vault_read({ path: "folder with spaces/note.md" })` | Spaces in path handled correctly |

### 17.4 Integration Tests

- Spawn the MCP server as a child process.
- Send JSON-RPC 2.0 messages over `stdin`.
- Assert on `stdout` responses.
- Test each tool end-to-end against a temporary vault in `os.tmpdir()` (not `/tmp` — portable across platforms).
- Test graceful shutdown signal handling.
- Test startup validation (valid vault, invalid vault, missing vault).

**Mock Vault for Integration:**
```
fixtures/vault/
├── .obsidian/
│   └── app.json
├── daily/
├── projects/
│   └── idea.md
├── templates/
│   └── daily.md
├── index.md
└── .memory-vault-bridge.json
```

### 17.5 Security Tests

- Attempt `vault_read({ path: "../../../etc/passwd" })` → expect boundary rejection.
- Attempt `vault_create({ path: "../../../evil.sh", content: "..." })` → expect boundary + extension rejection.
- Attempt `vault_delete({ path: "index.md" })` → expect move to trash (not hard delete).
- Attempt `vault_delete({ path: "index.md", permanent: false })` → expect move to trash.
- Attempt `vault_read({ path: ".obsidian/app.json" })` → expect deny-list rejection.
- Attempt `vault_read({ path: ".git/config" })` → expect deny-list rejection.
- Attempt `vault_create({ path: "note.canvas", content: "{}" })` → expect canvas rejection.

### 17.6 Concurrent Access Test

- Two concurrent `vault_update` calls on the same file.
- Expect both to succeed (last-write-wins) or one to get `ConcurrencyError`.
- Verify no data corruption.

### 17.7 Large Vault Performance Test

- Generate 1000+ files in a temp vault.
- Measure startup scan time (target: <2s for 1k files).
- Measure `vault_search` time (target: <100ms for cached search).
- Measure `vault_list` time (target: <50ms for cached list).

### 17.8 Gray-Matter Round-Trip Fidelity Test

```ts
describe("gray-matter round-trip", () => {
  const cases = [
    { frontmatter: { tags: ["a", "b"], date: "2026-05-16" }, body: "# Test" },
    { frontmatter: { nested: { key: "value" } }, body: "Complex FM" },
    { frontmatter: { multiline: "line1\nline2" }, body: "Multiline" },
  ];

  for (const { frontmatter, body } of cases) {
    it(`round-trips ${JSON.stringify(frontmatter)}`, () => {
      const stringified = matter.stringify(body, frontmatter);
      const reparsed = matter(stringified);
      expect(reparsed.data).toEqual(frontmatter);
      expect(reparsed.content.trim()).toEqual(body.trim());
    });
  }
});
```

---

## 18. Deployment / Distribution

### 18.1 `package.json` Fields

```json
{
  "name": "memory-vault-bridge",
  "version": "0.1.0",
  "description": "MCP server bridging Obsidian vaults into OpenCode as a persistent memory layer",
  "main": "dist/index.cjs",
  "module": "dist/index.js",
  "types": "dist/index.d.ts",
  "bin": {
    "memory-vault-bridge": "dist/index.cjs"
  },
  "engines": {
    "node": ">=18.0.0"
  },
  "files": [
    "dist/",
    "README.md",
    "LICENSE",
    "CHANGELOG.md"
  ],
  "scripts": {
    "build": "tsup",
    "dev": "tsup --watch",
    "test": "vitest run",
    "test:watch": "vitest",
    "lint": "biome check src/",
    "prepublishOnly": "npm run build && npm run test"
  },
  "keywords": ["mcp", "obsidian", "vault", "memory", "opencode"],
  "license": "MIT",
  "repository": {
    "type": "git",
    "url": "https://github.com/user/memory-vault-bridge"
  }
}
```

### 18.2 Versioning Strategy

- `0.x` during Phase 1 and Phase 2 development (breaking changes allowed).
- `1.0.0` when Phase 2 is complete and stable.
- Follow SemVer after `1.0.0`.

### 18.3 npm Publish

```bash
# Dry-run first to verify package contents
npm pack --dry-run

# Publish
npm publish --access public
```

### 18.4 npx Usage (Zero Install)

```bash
npx memory-vault-bridge /path/to/vault
```

**Pros:**
- No global install needed.
- Always runs the latest version (unless pinned).

**Cons:**
- Slight startup delay on first run (npm fetch).
- Requires internet on first use (or cached).

### 18.5 Global Install (Optional)

```bash
npm install -g memory-vault-bridge
memory-vault-bridge /path/to/vault
```

### 18.6 Local Development Workflow

```bash
# Clone and setup
git clone https://github.com/user/memory-vault-bridge.git
cd memory-vault-bridge
npm install

# Build and link globally
npm run build
npm link

# Now you can run it locally
memory-vault-bridge /path/to/vault

# Watch mode for development
npm run dev
```

### 18.7 GitHub Actions CI (Phase 1)

```yaml
# .github/workflows/ci.yml
name: CI
on:
  push:
    branches: [main]
  pull_request:
    branches: [main]

jobs:
  test:
    strategy:
      matrix:
        os: [ubuntu-latest, windows-latest, macos-latest]
        node: [18, 20]
    runs-on: ${{ matrix.os }}
    steps:
      - uses: actions/checkout@v4
      - uses: actions/setup-node@v4
        with:
          node-version: ${{ matrix.node }}
      - run: npm ci
      - run: npm run build
      - run: npm run lint
      - run: npm test
```

### 18.8 OpenCode Marketplace (Future)

If OpenCode ever offers an MCP server marketplace, the package should follow their manifest format and be discoverable.

---

## 19. Risks & Mitigations

| Risk | Impact | Likelihood | Mitigation |
|------|--------|------------|------------|
| **Obsidian format drift** | Medium | Low | Stick to standard Markdown + YAML frontmatter. Avoid Obsidian-specific syntax (e.g., Dataview, Canvas) in core engine. |
| **Large vault performance** | High | Medium | Phase 1 uses file-tree cache (scan on startup, invalidate on write). Phase 2 adds `chokidar` watcher. Phase 3 adds index persistence (SQLite or JSON). |
| **Path traversal bug** | Critical | Low | Extensive unit tests + `pathGuard` with realpath comparison. Property-based testing with `fast-check`. **Security audit after Phase 1** (not Phase 3). |
| **Symlink attack** | Critical | Low | **Phase 1:** `fs.lstat` before every operation — reject symlinks outright. `fs.realpath` + boundary re-check as defense-in-depth. |
| **TOCTOU race condition** | High | Low | fd-first pattern: open fd → fstat → validate real path → read from fd. Documented in §9.4. |
| **YAML frontmatter corruption** | High | Medium | Use `gray-matter` for round-trip (parse → stringify). Round-trip fidelity test (§17.8). **Validate frontmatter before stringify** to catch malformed data from LLM. |
| **LLM writes malformed frontmatter** | High | Medium | Validate frontmatter structure before `gray-matter.stringify`. Reject non-serializable values. Test round-trip fidelity. |
| **MCP spec changes** | Low | Low | Pin `@modelcontextprotocol/server` to a specific minor version. Follow official changelog. |
| **Windows path issues** | Medium | Medium | Use `path.join`, `path.resolve`, and `path.sep` everywhere. Case-insensitive comparison on Windows. Test CI on `windows-latest` runner. Explicit UNC path rejection. |
| **Vault path contains special characters (spaces, Unicode, emoji)** | Medium | Medium | Use `path.normalize` consistently. Test matrix includes spaces, Unicode, emoji, CJK paths. |
| **File system full / permission denied** | Medium | Low | `vault_create`, `vault_update`, `vault_append` catch `ENOSPC` and `EACCES` → return `PermissionError` with `isError: true`. Document error handling for write failures. |
| **Obsidian Canvas files (.canvas)** | Low | Low | Explicitly reject `.canvas` in extension allowlist. Do not silently ignore — return `ValidationError` explaining canvas is unsupported. Future: handle as JSON in Phase 3. |
| **No Obsidian app feedback** | Low | Medium | Acceptable trade-off for Phase 1. Phase 3 optionally bridges to Obsidian Local REST API for live sync. |
| **User misconfigures vault path** | Medium | High | Validate vault path on startup (must exist, must be directory, must be readable, must contain `.obsidian/` or `.md` files). Print helpful error. Exit with code 1. |
| **Concurrent file access** | Medium | Low | MCP SDK serializes requests per spec. For multi-client or external modifications: fd-first TOCTOU pattern, `ConcurrencyError` for true conflicts. Per-path operation queue available for Phase 2. |
| **Dotfile / config directory access** | High | Low | Explicit deny-list in `pathGuard`: `.obsidian/`, `.git/`, `.env`, dotfiles with sensitive prefixes. Audit log all rejections. |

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

## Appendix C: Obsidian-Specific Awareness

### C.1 `.obsidian/` Folder Detection

The `.obsidian/` folder is the canonical indicator that a directory is an Obsidian vault. The server:

1. **Startup validation:** Checks for `.obsidian/` to confirm the vault is valid.
2. **Deny-list:** Blocks all access to `.obsidian/` via `pathGuard` (config files may contain secrets, workspace metadata, plugin data).

### C.2 Canvas File Awareness

- `.canvas` files are JSON files used by Obsidian's Canvas feature.
- They are NOT markdown and cannot be parsed with `gray-matter`.
- **Phase 1:** Explicitly reject in extension validation with clear error message.
- **Phase 3:** Optionally handle as JSON (read-only, no frontmatter).

### C.3 WikiLink Alias Resolution (Phase 2)

- `[[WikiLink|Alias]]` syntax: the target note is `WikiLink`, the display text is `Alias`.
- The `vault_backlinks` tool (Phase 2) resolves aliases: when scanning for backlinks, extract only the target (`WikiLink`), not the alias text.
- Return `aliases` map: `{ "Alias": "WikiLink" }` so the LLM understands the link relationship.

### C.4 Embed Flagging

- `![[image.png]]` and `![[other-note]]` are Obsidian embed syntax.
- `vault_read` scans the body for `![[...]]` patterns and includes them in the `embeds` response field.
- This allows the LLM to understand what a note embeds without parsing the body itself.

---

*End of Plan*
