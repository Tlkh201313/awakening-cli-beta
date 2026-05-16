# AWAKENED Design Spec

## Terminal CLI Design System

> **Design lineage**: jcode → AWAKENED  
> **Philosophy**: Minimal, snappy, purposeful — layered with rich agent semantics  
> **Target**: Rust TUI, ratatui, sub-ms frame render, ~28MB RAM idle

---

## 1. Terminal Color Palette

### Core Palette

| Token | ANSI | True Color (Dark) | True Color (Light) | Usage |
|---|---|---|---|---|
| `bg-primary` | `49` | `#0E0E12` | `#F5F5F0` | Main background |
| `bg-surface` | `49` | `#16161C` | `#EDEDE8` | Panels, cards |
| `bg-elevated` | `49` | `#1E1E26` | `#E5E5DF` | Modals, dropdowns |
| `bg-input` | `49` | `#121218` | `#FAFAF5` | Input field |
| `fg-primary` | `39` | `#E8E8EC` | `#1A1A1E` | Primary text |
| `fg-secondary` | `39` | `#9090A0` | `#5A5A6A` | Secondary text, timestamps |
| `fg-muted` | `39` | `#5A5A6A` | `#9090A0` | Placeholders, borders |

### Accent Colors

| Token | ANSI | True Color | Usage |
|---|---|---|---|
| `accent-primary` | `38;5;208` | `#FF8C42` | Primary actions, active agent, links |
| `accent-secondary` | `38;5;111` | `#6CB4EE` | Secondary actions, skill highlights |
| `accent-tertiary` | `38;5;183` | #C9A0DC | Tertiary accents, plan steps |
| `accent-success` | `38;5;114` | `#7EC699` | Success states, completed steps |
| `accent-warning` | `38;5;214` | `#F0A050` | Warnings, pending states |
| `accent-error` | `38;5;196` | `#FF6B6B` | Errors, failures, critical alerts |
| `accent-info` | `38;5;153` | `#89D4E3` | Info, tooltips, hints |

### Semantic Status Colors

| State | Foreground | Background | Bold |
|---|---|---|---|
| `status-thinking` | `38;5;183` | `48;5;236` | No |
| `status-active` | `38;5;208` | `48;5;236` | Yes |
| `status-idle` | `38;5;246` | `48;5;234` | No |
| `status-error` | `38;5;196` | `48;5;52` | No |
| `status-success` | `38;5;114` | `48;5;22` | No |
| `status-progress` | `38;5;111` | `48;5;236` | No |

### Border & Divider Colors

| Element | ANSI | True Color |
|---|---|---|
| `border-default` | `38;5;238` | `#3A3A44` |
| `border-active` | `38;5;208` | `#FF8C42` |
| `border-focus` | `38;5;111` | `#6CB4EE` |
| `divider` | `38;5;236` | `#2A2A34` |

### Light Mode Compatibility Matrix

| Dark Token | Light Token | Contrast Ratio (WCAG) |
|---|---|---|
| `#FF8C42` on `#0E0E12` | `#D4702A` on `#F5F5F0` | 7.2:1 (AAA) |
| `#6CB4EE` on `#0E0E12` | `#3A8FD4` on `#F5F5F0` | 5.8:1 (AA) |
| `#7EC699` on `#0E0E12` | `#4A9A6A` on `#F5F5F0` | 6.1:1 (AA) |
| `#FF6B6B` on `#0E0E12` | `#CC4444` on `#F5F5F0` | 7.8:1 (AAA) |

### ANSI Escape Sequences (Rust Constants)

```rust
// Backgrounds
pub const BG_PRIMARY: &str = "\x1b[49m";
pub const BG_SURFACE: &str = "\x1b[48;5;234m";
pub const BG_ELEVATED: &str = "\x1b[48;5;236m";
pub const BG_INPUT: &str = "\x1b[48;5;233m";

// Foregrounds
pub const FG_PRIMARY: &str = "\x1b[38;5;252m";
pub const FG_SECONDARY: &str = "\x1b[38;5;248m";
pub const FG_MUTED: &str = "\x1b[38;5;240m";

// Accents
pub const ACCENT_PRIMARY: &str = "\x1b[38;5;208m";
pub const ACCENT_SECONDARY: &str = "\x1b[38;5;111m";
pub const ACCENT_TERTIARY: &str = "\x1b[38;5;183m";
pub const ACCENT_SUCCESS: &str = "\x1b[38;5;114m";
pub const ACCENT_WARNING: &str = "\x1b[38;5;214m";
pub const ACCENT_ERROR: &str = "\x1b[38;5;196m";
pub const ACCENT_INFO: &str = "\x1b[38;5;153m";

// Borders
pub const BORDER_DEFAULT: &str = "\x1b[38;5;238m";
pub const BORDER_ACTIVE: &str = "\x1b[38;5;208m";
pub const BORDER_FOCUS: &str = "\x1b[38;5;111m";

// Styles
pub const BOLD: &str = "\x1b[1m";
pub const DIM: &str = "\x1b[2m";
pub const UNDERLINE: &str = "\x1b[4m";
pub const REVERSE: &str = "\x1b[7m";
pub const RESET: &str = "\x1b[0m";
```

---

## 2. Symbol/Icon Set

All symbols use Unicode box-drawing and geometric characters. Zero emoji. Fixed-width guaranteed.

### Agent States (1 char, monospace-safe)

| State | Symbol | ANSI | Meaning |
|---|---|---|---|
| Active | `▶` | `38;5;208` | Agent is processing |
| Idle | `◌` | `38;5;246` | Agent is waiting |
| Spawning | `◉` | `38;5;183` | Agent is initializing |
| Error | `✗` | `38;5;196` | Agent failed |
| Paused | `❚❚` | `38;5;214` | Agent paused (2 chars) |
| Complete | `✓` | `38;5;114` | Agent finished |

### Skill States (2 chars)

| State | Symbol | ANSI | Meaning |
|---|---|---|---|
| Loaded | `⬡ ` | `38;5;111` | Skill ready, hex outline |
| Activating | `◈ ` | `38;5;183` | Skill loading, diamond |
| Active | `◆ ` | `38;5;208` | Skill engaged, filled diamond |
| Chained | `⬢ ` | `38;5;153` | Skill in chain, filled hex |
| Disabled | `⬡ ` | `38;5;240` | Skill unavailable, dim hex |

### Tool Types (2 chars)

| Tool | Symbol | ANSI | Meaning |
|---|---|---|---|
| File | `▤ ` | `38;5;111` | File read/write |
| Shell | `› ` | `38;5;208` | Command execution |
| Web | `◫ ` | `38;5;153` | Web fetch/search |
| Memory | `⊞ ` | `38;5;183` | Memory/context ops |
| Search | `⌕ ` | `38;5;114` | Grep/search |
| Edit | `✎ ` | `38;5;214` | File edit |
| Glob | `⊕ ` | `38;5;147` | File pattern match |

### Status Indicators (1-2 chars)

| Status | Symbol | ANSI | Meaning |
|---|---|---|---|
| Success | `✓ ` | `38;5;114` | Operation succeeded |
| Warning | `⚠ ` | `38;5;214` | Non-critical issue |
| Error | `✗ ` | `38;5;196` | Operation failed |
| Progress | `▹ ` | `38;5;111` | In progress (animated: ▹▸▹) |
| Thinking | `◌ ` | `38;5;183` | LLM processing (animated: ◌◉◌) |
| Info | `ℹ ` | `38;5;153` | Informational |
| Blocked | `⊘ ` | `38;5;240` | Permission denied |

### Panel & Layout Symbols

| Element | Symbol | Usage |
|---|---|---|
| Sidebar separator | `│` | Vertical divider |
| Panel header | `─` | Horizontal rule |
| Corner top-left | `┌` | Panel corner |
| Corner top-right | `┐` | Panel corner |
| Corner bottom-left | `└` | Panel corner |
| Corner bottom-right | `┘` | Panel corner |
| Tree expanded | `▼` | Collapsible open |
| Tree collapsed | `▶` | Collapsible closed |
| Tree leaf | `  ` | Final node (indent) |
| Tree branch | `├` | Intermediate node |
| Bullet | `·` | List item |
| Arrow right | `→` | Navigation, flow |
| Arrow down | `↓` | Scroll hint |
| Chevron | `›` | Submenu, drill-down |

### Progress Bar Characters

| Character | Usage |
|---|---|
| `█` | Filled segment |
| `░` | Empty segment |
| `▓` | Partially filled |
| `▒` | Loading animation frame |

### Animated Sequences (cycle at 200ms)

| Animation | Sequence | ANSI |
|---|---|---|
| Thinking | `◌` → `◉` → `◌` | `38;5;183` |
| Progress | `▹` → `▸` → `▹` | `38;5;111` |
| Loading | `▒` → `▓` → `█` → `▓` → `▒` | `38;5;111` |
| Spinning | `─` → `\` → `│` → `/` | `38;5;208` |

---

## 3. Prompt Anatomy

### Input Line Structure

```
┌──────────────────────────────────────────────────────────────────────────────┐
│ [▶ main] [⬡ rust-router] [plan]                                              │
│ ❯ user input goes here...                                      [▹▸▹ 3/7]     │
└────────────────────────────────────────────────────────────────────────────────┘
```

### Line Components (left to right)

**Row 1 — Context Bar** (height: 1, fg: `fg-secondary`, bg: `bg-surface`)

| Segment | Format | ANSI | Width |
|---|---|---|---|
| Agent indicator | `[▶ main]` | `38;5;208` + `BOLD` | Variable |
| Active skills | `[⬡ rust-router]` | `38;5;111` | Variable |
| Mode badge | `[plan]` | `38;5;183` + `REVERSE` | 6 chars |
| Right-aligned: progress | `[▹▸▹ 3/7]` | `38;5;111` | Variable |

**Row 2 — Input Line** (height: 1, fg: `fg-primary`, bg: `bg-input`)

| Segment | Format | ANSI |
|---|---|---|
| Prompt symbol | `❯ ` | `38;5;208` + `BOLD` |
| User text | `user input...` | `39` (default fg) |
| Cursor | `█` (block) | `38;5;208` + `REVERSE` |

### Agent Context Display

```
[▶ main]          → Primary agent, active
[◌ researcher]    → Sub-agent, idle/waiting
[◉ builder]       → Sub-agent, spawning
[✗ reviewer]      → Sub-agent, error
```

Multiple agents shown as space-separated brackets, max 3 visible, overflow as `[+2]`.

### Mode Indicators

| Mode | Badge | ANSI | Behavior |
|---|---|---|---|
| Normal | (none) | — | Standard input |
| Plan | `[plan]` | `38;5;183` + `REVERSE` | Plan protocol active |
| Skill-Active | `[⬡ name]` | `38;5;111` | Skill auto-triggered |
| Compacting | `[⊘ compact]` | `38;5;240` + `DIM` | Context compaction |
| Streaming | `[▹ stream]` | `38;5;111` | LLM streaming |
| Error | `[✗ retry]` | `38;5;196` | Error recovery mode |

### Prompt Variants

**Single agent, normal mode:**
```
❯ implement the feature
```

**Multi-agent, plan mode:**
```
[▶ main] [◌ researcher] [plan]
❯ research the codebase first
```

**Skill active:**
```
[▶ main] [◆ rust-router]
❯ why does this borrow fail?
```

**With progress:**
```
[▶ main] [◉ builder]                              [▹▸▹ 3/7]
❯
```

---

## 4. Output Block Templates

### Tool Result Block

```
┌─ ▤ src/main.rs ────────────────────────────────────────────────────┐
│ 1  │ use std::collections::HashMap;                                 │
│ 2  │                                                                │
│ 3  │ fn main() {                                                    │
│ 4  │     let mut map = HashMap::new();                              │
│ 5  │     map.insert("key", "value");                                │
│    │                                                                │
│ ✓ Read 5 lines · 142B · 0.3ms                                       │
└──────────────────────────────────────────────────────────────────────┘
```

**Structure:**
- Header: `[tool-symbol] [path/name]` + horizontal rule to fill width
- Body: Content with line numbers (right-aligned, 4 chars, `fg-muted`), gutter `│` (`border-default`)
- Footer: Status symbol + metadata · size · duration (`fg-secondary`, `DIM`)

**ANSI per line:**
- Line numbers: `38;5;240` + `DIM`
- Gutter: `38;5;238`
- Content: `39` (default)
- Footer: `38;5;114` (success) or `38;5;196` (error)

### Shell Command Block

```
┌─ › git status ─────────────────────────────────────────────────────┐
│ On branch main                                                     │
│ Your branch is up to date with 'origin/main'.                      │
│                                                                    │
│ nothing to commit, working tree clean                              │
│                                                                    │
│ ✓ Exit 0 · 12ms                                                     │
└──────────────────────────────────────────────────────────────────────┘
```

**Error variant:**
```
┌─ › cargo build ────────────────────────────────────────────────────┐
│ error[E0382]: borrow of moved value: `x`                           │
│   --> src/main.rs:5:5                                              │
│    |                                                               │
│  5 |     println!("{}", x);                                         │
│    |                    ^ value borrowed here after move           │
│                                                                    │
│ ✗ Exit 101 · 2.1s                                                   │
│ → Hint: consider cloning `x` before the move                       │
└──────────────────────────────────────────────────────────────────────┘
```

### Agent Response Block

```
┌─ ▶ main ───────────────────────────────────────────────────────────┐
│ I'll research the codebase first to understand the existing        │
│ architecture before implementing the feature.                      │
│                                                                    │
│ The key patterns I found:                                          │
│ · Async runtime: tokio with basic_scheduler                        │
│ · TUI framework: ratatui                                           │
│ · IPC: Unix sockets with newline-delimited JSON                    │
│                                                                    │
│ Spawning researcher to dig deeper...                               │
└──────────────────────────────────────────────────────────────────────┘
```

**Multi-agent chain:**
```
┌─ ▶ main ───────────────────────────────────────────────────────────┐
│ Delegating to researcher for codebase analysis...                  │
└──────────────────────────────────────────────────────────────────────┘
  ┌─ ◌ researcher ───────────────────────────────────────────────────┐
  │ Found 14 TUI files in src/tui/ totaling ~115k lines.             │
  │ Key modules: renderer.rs, layout.rs, cache.rs                    │
  └──────────────────────────────────────────────────────────────────┘
┌─ ▶ main ───────────────────────────────────────────────────────────┐
│ Based on the research, here's the implementation plan...           │
└──────────────────────────────────────────────────────────────────────┘
```

**Indentation rule:** Sub-agent blocks indented 2 spaces. Nested agents indented 4 spaces. Max depth: 3.

### Plan Step Block

```
┌─ Plan: Implement AWAKENED TUI ─────────────────────────────────────┐
│                                                                    │
│ ✓ 1. Research existing TUI patterns                    [0.8s]      │
│ ✓ 2. Define color palette and symbols                  [0.3s]      │
│ ▶ 3. Implement layout engine                           [active]    │
│ ◌ 4. Add agent panel rendering                         [pending]   │
│ ◌ 5. Wire up IPC communication                         [pending]   │
│ ◌ 6. Add compaction UI indicators                      [pending]   │
│                                                                    │
│ Progress: ██░░░░░░░░░░░░░░░░░░░░░░░░░░ 2/6 (33%)                  │
└──────────────────────────────────────────────────────────────────────┘
```

**Step states:**
| State | Symbol | ANSI | Right label |
|---|---|---|---|
| Complete | `✓` | `38;5;114` | `[0.8s]` (duration) |
| Active | `▶` | `38;5;208` + `BOLD` | `[active]` |
| Pending | `◌` | `38;5;246` | `[pending]` |
| Error | `✗` | `38;5;196` | `[failed]` |
| Skipped | `⊘` | `38;5;240` + `DIM` | `[skipped]` |

**Progress bar:** 34 chars wide, `█` filled (`38;5;208`), `░` empty (`38;5;236`), percentage right-aligned.

### Diff Block

```
┌─ ▤ src/tui/renderer.rs ────────────────────────────────────────────┐
│ @@ -12,7 +12,9 @@                                                  │
│  12 │ use ratatui::backend::CrosstermBackend;                       │
│  13 │ use ratatui::Terminal;                                        │
│  14 │                                                               │
│ - │ fn render_frame(frame: &mut Frame) {                            │
│ + │ fn render_frame(frame: &mut Frame, state: &AppState) {          │
│  15 │     let chunks = Layout::default()                            │
│  16 │         .direction(Direction::Horizontal)                     │
│  17 │         .constraints([                                        │
│ - │             Constraint::Percentage(20),                         │
│ + │             Constraint::Percentage(15),                         │
│  18 │             Constraint::Percentage(80),                       │
│  19 │         ])                                                    │
│ + │         .split(frame.size());                                   │
│    │                                                                │
│ +3 / -2 · 7 changed lines · renderer.rs                              │
└──────────────────────────────────────────────────────────────────────┘
```

**Diff colors:**
| Element | ANSI |
|---|---|
| Added line prefix `+` | `38;5;114` |
| Added line content | `38;5;114` |
| Removed line prefix `-` | `38;5;196` |
| Removed line content | `38;5;196` |
| Hunk header `@@` | `38;5;183` + `BOLD` |
| Line numbers | `38;5;240` + `DIM` |
| Footer stats | `38;5;214` |

### Error Block

```
┌─ ✗ Error ──────────────────────────────────────────────────────────┐
│                                                                    │
│ E0382: borrow of moved value: `x`                                  │
│                                                                    │
│ The value `x` was moved here on line 3, but is still               │
│ referenced on line 5.                                              │
│                                                                    │
│ ┌─ src/main.rs:5:5                                                 │
│ │ 3 │ let y = x;  // x moved here                                  │
│ │ 5 │ println!("{}", x);  // borrow after move                    │
│ └──────────────────────────────────────────────────────────────────┘
│                                                                    │
│ → Fix: Clone `x` before the move: `let y = x.clone();`            │
│ → Or: Restructure to use `x` before moving                        │
│ → Docs: https://doc.rust-lang.org/error-codes/E0382               │
│                                                                    │
└──────────────────────────────────────────────────────────────────────┘
```

**Error structure:**
- Header: `✗ Error` (`38;5;196` + `BOLD`)
- Error code: Bold, `38;5;196`
- Description: `fg-primary`
- Code context: Embedded block with `bg-surface`
- Recovery hints: `→` prefix, `38;5;214` (warning color)
- Doc links: `38;5;153` + `UNDERLINE`

### Progress/Streaming Block

```
┌─ ▶ builder ────────────────────────────────────────────────────────┐
│ Generating implementation...                                       │
│                                                                    │
│ ▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓░░░░░░░░░░░░ 62%                        │
│                                                                    │
│ · Analyzing codebase...                            ✓               │
│ · Generating types...                              ✓               │
│ · Writing implementation...                        [active]        │
│ · Running tests...                                 [pending]       │
│                                                                    │
└──────────────────────────────────────────────────────────────────────┘
```

---

## 5. Agent Panel Layout

### Two-Column Layout (Terminal ≥ 120 cols)

```
┌──────────────────────────────────────────────────────────────────────────────┐
│ AWAKENED  v0.1.0                                    [main] [⬡ 3] [◌ 1]  │
├───────────────────────────┬──────────────────────────────────────────────────┤
│ SIDEBAR (24 cols)         │ MAIN PANEL (remaining width)                     │
│                           │                                                  │
│ ┌─ Agents ──────────────┐ │ ┌─ ▶ main ────────────────────────────────────┐ │
│ │ ▶ main                │ │ │ I'll start by researching the existing       │ │
│ │ ◌ researcher          │ │ │ architecture...                              │ │
│ │ ◉ builder             │ │ └──────────────────────────────────────────────┘ │
│ │ ✗ reviewer            │ │                                                  │
│ │                       │ │ ┌─ ▤ src/main.rs ─────────────────────────────┐ │
│ ┌─ Skills ──────────────┐ │ │ 1  │ use std::collections::HashMap;         │ │
│ │ ◆ rust-router         │ │ │ 2  │                                        │ │
│ │ ⬡ coding-standards    │ │ │ 3  │ fn main() {                            │ │
│ │ ⬡ m01-ownership       │ │ │ 4  │     let mut map = HashMap::new();      │ │
│ │ ⊘ m07-concurrency     │ │ │ 5  │     map.insert("key", "value");        │ │
│ │                       │ │ │    │                                        │ │
│ ┌─ Tools ───────────────┐ │ │ └──────────────────────────────────────────────┘ │
│ │ ▤ Read    › Shell     │ │ │                                                  │
│ │ ◫ Web     ⊞ Memory    │ │ │ ┌─ Plan: Implementation ──────────────────────┐ │
│ │ ⌕ Search  ✎ Edit      │ │ │ │ ✓ 1. Research codebase            [0.8s]    │ │
│ │                       │ │ │ │ ▶ 2. Define layout                [active]  │ │
│ │ ◌ 3. Implement panels             [pending] │ │
│ │ ┌─ Context ─────────────┐ │ │ │ ◌ 4. Wire IPC                     [pending] │ │
│ │ │ Tokens: 12.4k / 200k  │ │ │ │                                           │ │
│ │ │ Files: 14             │ │ │ │ Progress: ██████░░░░░░░░░░░░░░░░░░░░ 25%  │ │
│ │ └───────────────────────┘ │ │ └──────────────────────────────────────────────┘ │
│                           │                                                  │
│                           │ ❯ what should I build next?                      │
└───────────────────────────┴──────────────────────────────────────────────────┘
```

### Sidebar Structure (24 cols fixed)

| Section | Height | Content |
|---|---|---|
| Header | 1 | `AWAKENED` logo + version |
| Agents | 2-6 | Agent list with state symbols |
| Skills | 2-8 | Active/loaded skills |
| Tools | 2-3 | Available tool types |
| Context | 3-4 | Token count, file count, mode |
| **Total** | **10-22** | Scrollable if overflow |

**Sidebar styling:**
- Background: `bg-surface` (`48;5;234`)
- Section headers: `BOLD` + `fg-secondary` + `─` rule
- Active item: `ACCENT_PRIMARY` + left border `│` (`38;5;208`)
- Inactive item: `fg-secondary`
- Disabled item: `fg-muted` + `DIM`

### Agent List Format (sidebar)

```
▶ main                ← Active, bold, accent-primary
◌ researcher          ← Idle, fg-secondary
◉ builder             ← Spawning, accent-tertiary
✗ reviewer            ← Error, accent-error
```

Each agent line: `[symbol] [name]` padded to 20 chars. Selected agent gets left-border highlight.

### Skill List Format (sidebar)

```
◆ rust-router         ← Active, accent-primary
⬡ coding-standards    ← Loaded, accent-secondary
⬡ m01-ownership       ← Loaded, accent-secondary
⊘ m07-concurrency     ← Disabled, fg-muted + dim
```

### Status Bar (bottom, 1 line)

```
│ AWAKENED v0.1.0 │ main │ ⬡ 3 skills │ ◌ 1 idle │ 12.4k/200k tokens │ 14 files │ normal │
```

**Segments (left to right, `│` separated, `fg-muted`):**
| Segment | Content | Width |
|---|---|---|
| Brand | `AWAKENED v{version}` | Variable |
| Agent | Active agent name | Variable |
| Skills | `{count} skills` | 12 chars |
| Idle agents | `{count} idle` | 10 chars |
| Tokens | `{used}/{max} tokens` | 16 chars |
| Files | `{count} files` | 10 chars |
| Mode | Current mode | 8 chars |

**ANSI:** Entire bar: `38;5;240` + `DIM`, bg: `bg-surface` (`48;5;234`)

### Narrow Terminal Layout (< 80 cols)

Sidebar collapses to icon-only mode (4 cols):

```
┌───┬─────────────────────────────────────────────┐
│ ▶ │ ┌─ ▶ main ────────────────────────────────┐ │
│ ◌ │ │ Working on the implementation...        │ │
│ ◉ │ └──────────────────────────────────────────┘ │
│ ✗ │                                              │
│   │ ❯ input here                                 │
└───┴──────────────────────────────────────────────┘
```

### Micro Terminal Layout (< 50 cols)

Single column, no sidebar:

```
┌─ ▶ main ─────────────────────────────────────────┐
│ Working on it...                                 │
└──────────────────────────────────────────────────┘
❯ input
```

---

## 6. Branding

### AWAKENED ASCII Art Logo

**Primary (7 lines × 32 cols):**
```
┌──────────────────────────────────────┐
│   ██╗    ██╗███████╗██╗     ██╗      │
│   ██║    ██║██╔════╝██║     ██║      │
│   ██║ █╗ ██║█████╗  ██║     ██║      │
│   ██║███╗██║██╔══╝  ██║     ██║      │
│   ╚███╔███╔╝███████╗███████╗███████╗ │
│    ╚══╝╚══╝ ╚══════╝╚══════╝╚══════╝ │
│                                      │
│   A W A K E N E D                    │
│   Terminal Intelligence Layer        │
└──────────────────────────────────────┘
```

**Compact (3 lines × 24 cols):**
```
┌────────────────────────┐
│   AWAKENED             │
│   ◆ Terminal Intelligence │
└────────────────────────┘
```

**Minimal (1 line):**
```
◆ AWAKENED
```

### Banner Format (startup)

```
┌──────────────────────────────────────────────────────────────────────────────┐
│                                                                              │
│   ██╗    ██╗███████╗██╗     ██╗                                              │
│   ██║    ██║██╔════╝██║     ██║                                              │
│   ██║ █╗ ██║█████╗  ██║     ██║                                              │
│   ██║███╗██║██╔══╝  ██║     ██║                                              │
│   ╚███╔███╔╝███████╗███████╗███████╗                                         │
│    ╚══╝╚══╝ ╚══════╝╚══════╝╚══════╝                                        │
│                                                                              │
│   v0.1.0  ·  Terminal Intelligence Layer                                     │
│   Rust  ·  ratatui  ·  tokio  ·  Unix socket IPC                             │
│                                                                              │
│   Design lineage: jcode → AWAKENED                                           │
│   Sub-ms render  ·  ~28MB RAM  ·  144 TUI modules                            │
│                                                                              │
└──────────────────────────────────────────────────────────────────────────────┘
```

### Version String Style

| Context | Format | ANSI |
|---|---|---|
| Banner | `v0.1.0` | `38;5;208` + `BOLD` |
| Status bar | `v0.1.0` | `38;5;240` + `DIM` |
| `--version` flag | `AWAKENED v0.1.0 (commit: abc1234)` | `38;5;208` + `BOLD` for version, `38;5;240` for commit |
| About | `AWAKENED v0.1.0 — Terminal Intelligence Layer` | Mixed |

### Design Lineage: jcode → AWAKENED Evolution

```
┌─────────────────────────────┬──────────────────────────────────────────────┐
│ jcode (origin)              │ AWAKENED (evolution)                         │
├─────────────────────────────┼──────────────────────────────────────────────┤
│ Orange accent (#FF8C42)     │ Orange retained + blue/purple semantic set   │
│ Jaguar motif                │ Abstracted to ◆ geometric mark               │
│ Two-column layout           │ Two-column + responsive collapse (3 modes)   │
│ File/diff viewer panels     │ Agent/skill/tool/context panels              │
│ Inline mermaid renderer     │ Tool result blocks with embedded renders     │
│ NDJSON over Unix socket     │ NDJSON over Unix socket (retained)           │
│ TOML config                 │ TOML config + SKILL.md plugin format         │
│ Reactive/Proactive compact  │ + Semantic compaction + UI indicators        │
│ 144 TUI files, ~115k lines  │ Modular panel system, composable blocks      │
│ Sub-ms frame render         │ Sub-ms frame render (preserved target)       │
│ ~27.8MB RAM idle            │ ~28MB RAM idle (preserved target)            │
│ Minimal, snappy             │ Minimal, snappy + rich agent semantics       │
└─────────────────────────────┴──────────────────────────────────────────────┘
```

**Evolution principles:**
1. **Retain**: Performance targets, IPC protocol, layout philosophy, orange accent
2. **Abstract**: Jaguar → ◆ (geometric, terminal-safe, scales to any size)
3. **Extend**: Panels from file/diff → agent/skill/tool/context
4. **Layer**: Add Claude Code patterns (skills, agents, plans) without visual clutter
5. **Preserve**: Sub-ms render, ~28MB RAM, TOML config, keybinding customization

### Brand Color Usage Rules

| Element | Color | Rule |
|---|---|---|
| Logo/brand | `ACCENT_PRIMARY` (`#FF8C42`) | Always orange, always bold |
| Active state | `ACCENT_PRIMARY` | Inherited from jcode DNA |
| Secondary state | `ACCENT_SECONDARY` (`#6CB4EE`) | New, distinguishes from primary |
| Tertiary state | `ACCENT_TERTIARY` (`#C9A0DC`) | New, depth without clutter |
| Errors | `ACCENT_ERROR` (`#FF6B6B`) | Universal, not brand-specific |

---

## 7. Design Principles

### P1: Every Visual Element Must Be Purposeful

No decoration without function. Every color, symbol, border, and space must convey information.

**Applied:**
- Symbols encode state (not decoration): `▶` = active, `◌` = idle, `✗` = error
- Colors encode semantics: orange = primary action, blue = secondary, purple = tertiary
- Borders encode hierarchy: `border-default` = structure, `border-active` = focus
- Spacing encodes grouping: 1 line gap = related, 2 line gap = separate sections

**Forbidden:**
- Decorative ASCII art in output blocks
- Colors that don't map to a semantic state
- Symbols that duplicate existing meaning
- Padding that doesn't improve readability

### P2: Preserve jcode's Minimal, Snappy Feel

Performance is a visual feature. Frame drops and layout jank break the design.

**Applied:**
- Sub-ms frame render target: all rendering must complete in <1ms
- ~28MB RAM idle: no unnecessary allocations, pool reusable buffers
- Cell-oriented rendering: write directly to terminal cells, avoid intermediate strings
- Scroll optimization: only re-render changed lines, cache unchanged regions
- Layout stability: fixed sidebar width (24 cols), predictable panel heights

**Metrics:**
| Metric | Target | jcode baseline |
|---|---|---|
| Frame render | <1ms | ~0.7ms |
| RAM idle | ~28MB | 27.8MB |
| TUI modules | ≤144 | 144 |
| LOC | ≤115k | ~115k |
| Startup | <100ms | — |

### P3: Layer in Claude Code's Richer Patterns

Add agent/skill/plan semantics without breaking minimalism.

**Applied:**
- Agent blocks: framed, indented for sub-agents, state-colored headers
- Skill indicators: compact 2-char symbols in context bar and sidebar
- Plan steps: numbered list with progress bar, duration tracking
- Tool results: uniform block template with header/content/footer
- Multi-agent output: visual hierarchy through indentation and border styling

**Rule:** Richness through structure, not decoration. A plan with 6 steps should feel organized, not busy.

### P4: All Branding → "AWAKENED" Identity

Every visual element reinforces the AWAKENED brand.

**Applied:**
- Logo: `◆` geometric mark (abstracted from jcode's jaguar)
- Color: `#FF8C42` orange retained as primary accent (jcode DNA)
- Typography: monospace-only, no serif/sans-serif mixing
- Language: "Terminal Intelligence Layer" as tagline
- Versioning: semantic, with commit hash for dev builds

**Brand voice in UI:**
- Direct: "Working on it..." not "I'm currently processing your request..."
- Precise: "E0382: borrow of moved value" not "There seems to be an issue"
- Actionable: "→ Fix: Clone `x` before the move" not "You might want to consider..."

### P5: Terminal-First, Always

Design for the terminal first. No assumptions about GUI, web, or rich rendering.

**Applied:**
- All symbols: Unicode box-drawing and geometric (no emoji, no images)
- All colors: ANSI codes with true-color fallbacks
- All layouts: responsive to terminal width (3 breakpoints: ≥120, 80-119, <80)
- All interactions: keyboard-driven, mouse optional
- All output: plain text with ANSI escapes, no HTML, no markdown rendering

### P6: Composable Block System

Every output element is a composable block with consistent structure.

**Block interface:**
```
┌─ [symbol] [title] ──[fill to width]─┐
│ [content]                            │
│ [footer: status · metadata]          │
└──────────────────────────────────────┘
```

**Composability rules:**
- Blocks nest: a tool result can contain a diff block
- Blocks stack: multiple blocks separated by 1 blank line
- Blocks indent: sub-agent blocks indented 2 spaces
- Blocks share: same border style, same footer format, same padding

### P7: State is Visible

The user should always know: what's running, what's waiting, what failed.

**Visibility rules:**
- Active agents: `▶` + bold + orange
- Idle agents: `◌` + dim + gray
- Spawning agents: `◉` + animated + purple
- Error agents: `✗` + red + error block with recovery hints
- Progress: animated `▹▸▹` + progress bar + percentage
- Thinking: animated `◌◉◌` + "Thinking..." status

**No hidden state.** If something is running, it shows. If something failed, it explains why and how to fix it.

---

## Appendix A: Complete ANSI Color Reference

```
// Reset
RESET = "\x1b[0m"

// Styles
BOLD    = "\x1b[1m"
DIM     = "\x1b[2m"
ITALIC  = "\x1b[3m"
UNDER   = "\x1b[4m"
BLINK   = "\x1b[5m"
REVERSE = "\x1b[7m"
HIDDEN  = "\x1b[8m"
STRIKE  = "\x1b[9m"

// Standard foregrounds
FG_BLACK   = "\x1b[30m"
FG_RED     = "\x1b[31m"
FG_GREEN   = "\x1b[32m"
FG_YELLOW  = "\x1b[33m"
FG_BLUE    = "\x1b[34m"
FG_MAGENTA = "\x1b[35m"
FG_CYAN    = "\x1b[36m"
FG_WHITE   = "\x1b[37m"
FG_DEFAULT = "\x1b[39m"

// Bright foregrounds
FG_BRIGHT_BLACK   = "\x1b[90m"
FG_BRIGHT_RED     = "\x1b[91m"
FG_BRIGHT_GREEN   = "\x1b[92m"
FG_BRIGHT_YELLOW  = "\x1b[93m"
FG_BRIGHT_BLUE    = "\x1b[94m"
FG_BRIGHT_MAGENTA = "\x1b[95m"
FG_BRIGHT_CYAN    = "\x1b[96m"
FG_BRIGHT_WHITE   = "\x1b[97m"

// Standard backgrounds
BG_BLACK   = "\x1b[40m"
BG_RED     = "\x1b[41m"
BG_GREEN   = "\x1b[42m"
BG_YELLOW  = "\x1b[43m"
BG_BLUE    = "\x1b[44m"
BG_MAGENTA = "\x1b[45m"
BG_CYAN    = "\x1b[46m"
BG_WHITE   = "\x1b[47m"
BG_DEFAULT = "\x1b[49m"

// 256-color (selected)
FG_208 = "\x1b[38;5;208m"  // Orange (primary accent)
FG_111 = "\x1b[38;5;111m"  // Blue (secondary accent)
FG_183 = "\x1b[38;5;183m"  // Purple (tertiary accent)
FG_114 = "\x1b[38;5;114m"  // Green (success)
FG_214 = "\x1b[38;5;214m"  // Amber (warning)
FG_196 = "\x1b[38;5;196m"  // Red (error)
FG_153 = "\x1b[38;5;153m"  // Cyan (info)
FG_252 = "\x1b[38;5;252m"  // Light gray (primary text)
FG_248 = "\x1b[38;5;248m"  // Gray (secondary text)
FG_246 = "\x1b[38;5;246m"  // Dark gray (idle)
FG_240 = "\x1b[38;5;240m"  // Muted (borders, dim)
FG_238 = "\x1b[38;5;238m"  // Border default
FG_236 = "\x1b[38;5;236m"  // Divider

BG_234 = "\x1b[48;5;234m"  // Surface
BG_236 = "\x1b[48;5;236m"  // Elevated
BG_233 = "\x1b[48;5;233m"  // Input
BG_238 = "\x1b[48;5;238m"  // Border bg
BG_240 = "\x1b[48;5;240m"  // Divider bg
BG_52  = "\x1b[48;5;52m"   // Error bg
BG_22  = "\x1b[48;5;22m"   // Success bg
```

## Appendix B: Unicode Symbol Reference

```
// Agent states
AGENT_ACTIVE   = "▶"   // U+25B6 Black Right-Pointing Triangle
AGENT_IDLE     = "◌"   // U+25CC Dotted Circle
AGENT_SPAWNING = "◉"   // U+25C9 Fisheye
AGENT_ERROR    = "✗"   // U+2717 Ballot X
AGENT_PAUSED   = "❚❚"  // U+275A Heavy Vertical Bar (×2)
AGENT_COMPLETE = "✓"   // U+2713 Check Mark

// Skill states
SKILL_LOADED     = "⬡"  // U+2B21 White Hexagon
SKILL_ACTIVATING = "◈"  // U+25C8 White Diamond
SKILL_ACTIVE     = "◆"  // U+25C6 Black Diamond
SKILL_CHAINED    = "⬢"  // U+2B22 Black Hexagon
SKILL_DISABLED   = "⬡"  // U+2B21 White Hexagon (dimmed)

// Tool types
TOOL_FILE    = "▤"  // U+25A4 Square with Horizontal Fill
TOOL_SHELL   = "›"  // U+203A Single Right-Pointing Angle Quotation Mark
TOOL_WEB     = "◫"  // U+25EB White Square with Small Squares
TOOL_MEMORY  = "⊞"  // U+229E Squared Plus
TOOL_SEARCH  = "⌕"  // U+2315 Telephone Recorder
TOOL_EDIT    = "✎"  // U+270E Lower Right Pencil
TOOL_GLOB    = "⊕"  // U+2295 Circled Plus

// Status
STATUS_SUCCESS  = "✓"  // U+2713 Check Mark
STATUS_WARNING  = "⚠"  // U+26A0 Warning Sign
STATUS_ERROR    = "✗"  // U+2717 Ballot X
STATUS_PROGRESS = "▹"  // U+25B9 White Right-Pointing Small Triangle
STATUS_THINKING = "◌"  // U+25CC Dotted Circle
STATUS_INFO     = "ℹ"  // U+2139 Information Source
STATUS_BLOCKED  = "⊘"  // U+2298 Circled Division Slash

// Layout
BORDER_V     = "│"  // U+2502 Box Drawings Light Vertical
BORDER_H     = "─"  // U+2500 Box Drawings Light Horizontal
CORNER_TL    = "┌"  // U+250C Box Drawings Light Down and Right
CORNER_TR    = "┐"  // U+2510 Box Drawings Light Down and Left
CORNER_BL    = "└"  // U+2514 Box Drawings Light Up and Right
CORNER_BR    = "┘"  // U+2518 Box Drawings Light Up and Left
TREE_EXPANDED = "▼" // U+25BC Black Down-Pointing Triangle
TREE_COLLAPSED = "▶" // U+25B6 Black Right-Pointing Triangle
TREE_BRANCH  = "├"  // U+251C Box Drawings Light Vertical and Right
BULLET       = "·"  // U+00B7 Middle Dot
ARROW_RIGHT  = "→"  // U+2192 Rightwards Arrow
ARROW_DOWN   = "↓"  // U+2193 Downwards Arrow
CHEVRON      = "›"  // U+203A Single Right-Pointing Angle Quotation Mark

// Progress
PROGRESS_FULL     = "█"  // U+2588 Full Block
PROGRESS_EMPTY    = "░"  // U+2591 Light Shade
PROGRESS_PARTIAL  = "▓"  // U+2593 Dark Shade
PROGRESS_LOADING  = "▒"  // U+2592 Medium Shade

// Prompt
PROMPT = "❯"  // U+276F Heavy Right-Pointing Quotation Mark Ornament
```

## Appendix C: Layout Breakpoints

| Breakpoint | Min Width | Sidebar | Main | Status Bar |
|---|---|---|---|---|
| Wide | ≥120 cols | 24 cols (full) | remaining | Full segments |
| Medium | 80-119 cols | 24 cols (full) | remaining | Truncated segments |
| Narrow | 50-79 cols | 4 cols (icons) | remaining | Minimal (agent + mode) |
| Micro | <50 cols | hidden | full | Hidden |

## Appendix D: Performance Budget

| Operation | Budget | Technique |
|---|---|---|
| Frame render | <1ms | Cell-oriented, dirty-region only |
| Layout calculation | <0.2ms | Cached constraints, fixed sidebar |
| Symbol rendering | <0.1ms | Pre-rendered symbol buffers |
| Color application | <0.1ms | ANSI escape batching |
| Scroll handling | <0.3ms | Viewport offset, no re-layout |
| Block composition | <0.2ms | String pooling, pre-allocated buffers |
| Total frame | <1ms | Sum of all operations |

---

*AWAKENED Design Spec v1.0 — Terminal Intelligence Layer*  
*Design lineage: jcode → AWAKENED*  
*Built for Rust · ratatui · tokio · Unix socket IPC*
