# AWAKENED — Technical Architecture Document

> A Rust-powered CLI framework combining jcode's speed with Claude Code's extensibility.

**Version**: 0.1.0  
**Date**: 2026-05-15  
**Status**: Draft

---

## 1. System Overview

### 1.1 High-Level Architecture

```
┌─────────────────────────────────────────────────────────────────┐
│                        AWAKENED CLI                              │
├─────────────────────────────────────────────────────────────────┤
│                                                                  │
│  ┌──────────┐  ┌──────────┐  ┌──────────┐  ┌──────────────┐   │
│  │  TUI     │  │   CLI    │  │  Server  │  │   Plugins    │   │
│  │ ratatui  │  │  clap    │  │  tokio   │  │  WASM/Native │   │
│  └────┬─────┘  └────┬─────┘  └────┬─────┘  └──────┬───────┘   │
│       │              │             │               │            │
│       └──────────────┼─────────────┼───────────────┘            │
│                      │             │                            │
│  ┌───────────────────▼─────────────▼──────────────────────┐    │
│  │                  awakened-core                          │    │
│  │  ┌─────────────┐  ┌─────────────┐  ┌───────────────┐  │    │
│  │  │ Agent Loop  │  │ Tool Router │  │ Skill Engine  │  │    │
│  │  │ run_turn()  │  │ dispatch()  │  │ activate()    │  │    │
│  │  └─────────────┘  └─────────────┘  └───────────────┘  │    │
│  └────────────────────────┬──────────────────────────────┘    │
│                           │                                    │
│  ┌────────────────────────┼──────────────────────────────┐    │
│  │           Cross-Cutting Concerns                       │    │
│  │  ┌──────────┐  ┌──────────┐  ┌──────────┐            │    │
│  │  │ Memory   │  │  Config  │  │  Agents  │            │    │
│  │  │ ONNX     │  │  TOML    │  │ tokio    │            │    │
│  │  └──────────┘  └──────────┘  └──────────┘            │    │
│  └───────────────────────────────────────────────────────┘    │
│                                                                  │
│  ┌──────────────────────────────────────────────────────┐      │
│  │              External Integrations                    │      │
│  │  LLM APIs  │  MCP Servers  │  Git  │  Shell  │ FS   │      │
│  └──────────────────────────────────────────────────────┘      │
└─────────────────────────────────────────────────────────────────┘
```

### 1.2 Core Design Principles

| Principle | Description |
|-----------|-------------|
| **Speed-first** | Sub-100ms cold start, sub-millisecond TUI render |
| **Zero-cost abstractions** | No runtime overhead for unused features |
| **Composable** | Skills, agents, and tools compose without coupling |
| **Safe by default** | Memory-safe, permission-gated tool execution |
| **Extensible** | Plugin system with WASM sandboxing |
| **Unix philosophy** | Small, focused crates with clean boundaries |

### 1.3 Performance Targets

| Metric | Target | Measurement |
|--------|--------|-------------|
| Cold start | < 100ms | `hyperfine 'awakened --version'` |
| TUI render | < 1ms/frame | ratatui benchmark |
| Memory idle | < 30MB RSS | `/proc/self/status` |
| Tool dispatch | < 5ms latency | tokio channel throughput |
| Binary size | < 15MB (stripped) | `cargo build --release` |
| Skill load | < 50ms (hot) | SKILL.md parse + validate |

---

## 2. Module Structure

### 2.1 Cargo Workspace Layout

```
awakened/
├── Cargo.toml                    # Workspace root
├── awakened-core/                # Agent runtime, turn loop
├── awakened-server/              # Client connections, sessions
├── awakened-tui/                 # Terminal UI (ratatui)
├── awakened-skills/              # Skill system (SKILL.md)
├── awakened-agents/              # Sub-agent orchestration
├── awakened-tools/               # Tool registry + execution
├── awakened-plugins/             # Plugin system + marketplace
├── awakened-memory/              # Semantic memory + embeddings
├── awakened-config/              # Configuration management
├── awakened-protocol/            # Wire protocol definitions
├── awakened-cli/                 # CLI entrypoint (clap)
└── awakened-test-utils/          # Shared test fixtures
```

### 2.2 Crate Responsibilities

| Crate | Responsibility | Key Dependencies |
|-------|---------------|------------------|
| `awakened-core` | Agent loop, tool orchestration, session state | tokio, serde, tracing |
| `awakened-server` | Unix socket server, client multiplexing | tokio, serde_json, uuid |
| `awakened-tui` | Terminal UI, rendering, input handling | ratatui, crossterm, tui-input |
| `awakened-skills` | SKILL.md parsing, hot-reload, activation | serde_yaml, notify, glob |
| `awakened-agents` | Sub-agent spawn, communication, chaining | tokio, serde, uuid |
| `awakened-tools` | Tool registry, permission checks, execution | serde, regex, which |
| `awakened-plugins` | Plugin registry, WASM runtime, policy | wasmtime, serde, sha2 |
| `awakened-memory` | Embeddings, semantic search, persistence | ndarray, ort, serde, sqlite |
| `awakened-config` | TOML config, env detection, validation | serde, toml, etcetera |
| `awakened-protocol` | Message types, serialization, versioning | serde, serde_json |
| `awakened-cli` | Argument parsing, command dispatch | clap, tracing-subscriber |

### 2.3 Dependency Graph

```
                    awakened-cli
                         │
         ┌───────────────┼───────────────┐
         ▼               ▼               ▼
   awakened-tui    awakened-core    awakened-server
         │               │               │
         │      ┌────────┼────────┐      │
         │      ▼        ▼        ▼      │
         │  awakened- awakened- awakened-│
         │   skills    agents   tools    │
         │      │        │        │      │
         └──────┼────────┼────────┼──────┘
                ▼        ▼        ▼
         awakened-memory   awakened-plugins
                │               │
                └───────┬───────┘
                        ▼
                awakened-config
                        │
                        ▼
                awakened-protocol
```

### 2.4 Workspace `Cargo.toml`

```toml
[workspace]
members = [
    "awakened-core",
    "awakened-server",
    "awakened-tui",
    "awakened-skills",
    "awakened-agents",
    "awakened-tools",
    "awakened-plugins",
    "awakened-memory",
    "awakened-config",
    "awakened-protocol",
    "awakened-cli",
    "awakened-test-utils",
]
resolver = "2"

[workspace.package]
version = "0.1.0"
edition = "2024"
rust-version = "1.85"
license = "MIT"

[workspace.dependencies]
tokio = { version = "1", features = ["full", "tracing"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter"] }
ratatui = { version = "0.29", features = ["crossterm"] }
crossterm = "0.28"
clap = { version = "4", features = ["derive", "env"] }
uuid = { version = "1", features = ["v4", "serde"] }
ndarray = "0.16"
ort = { version = "2", features = ["download-binaries"] }
wasmtime = "28"
toml = "0.8"
glob = "0.3"
notify = "7"
regex = "1"
which = "7"
sha2 = "0.10"
rusqlite = { version = "0.32", features = ["bundled"] }
etcetera = "0.8"
once_cell = "1"

[profile.release]
lto = "fat"
codegen-units = 1
opt-level = "z"
strip = true
panic = "abort"
```

---

## 3. Core Components

### 3.1 awakened-core: Agent Runtime

The heart of AWAKENED — manages the agent turn loop, tool execution, and session state.

#### 3.1.1 Agent Loop

```rust
// awakened-core/src/agent.rs

use tokio::sync::mpsc;
use serde::{Serialize, Deserialize};

/// The main agent turn loop — processes one user request end-to-end.
pub struct AgentRuntime {
    session: Session,
    tool_registry: ToolRegistry,
    skill_engine: SkillEngine,
    memory: MemoryStore,
    config: Arc<Config>,
    event_tx: mpsc::UnboundedSender<AgentEvent>,
    event_rx: mpsc::UnboundedReceiver<AgentEvent>,
}

/// A single turn: user input → LLM → tool calls → response → repeat
pub async fn run_turn(
    &mut self,
    input: UserInput,
) -> Result<TurnResult, AgentError> {
    // 1. Activate relevant skills
    let active_skills = self.skill_engine.activate(&input, &self.session)?;

    // 2. Build system prompt with skill context
    let prompt = self.build_prompt(&input, &active_skills)?;

    // 3. Call LLM
    let response = self.llm.chat(prompt).await?;

    // 4. Execute tool calls
    let mut results = Vec::new();
    for tool_call in response.tool_calls {
        let result = self.execute_tool(tool_call).await?;
        results.push(result);
    }

    // 5. Store in memory
    self.memory.store(TurnRecord {
        input: input.clone(),
        response: response.clone(),
        tool_results: results.clone(),
        timestamp: Utc::now(),
    }).await?;

    // 6. Emit events
    self.event_tx.send(AgentEvent::TurnComplete {
        input, response, results,
    })?;

    Ok(TurnResult { response, tool_results: results })
}
```

#### 3.1.2 Session State

```rust
// awakened-core/src/session.rs

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub id: SessionId,
    pub cwd: PathBuf,
    pub messages: Vec<Message>,
    pub active_skills: Vec<SkillRef>,
    pub active_agents: Vec<AgentHandle>,
    pub tool_permissions: PermissionSet,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Session {
    pub fn new(cwd: PathBuf) -> Self {
        Self {
            id: SessionId::new(),
            cwd,
            messages: Vec::new(),
            active_skills: Vec::new(),
            active_agents: Vec::new(),
            tool_permissions: PermissionSet::default(),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        }
    }

    pub fn push_message(&mut self, msg: Message) {
        self.messages.push(msg);
        self.updated_at = Utc::now();
    }
}
```

#### 3.1.3 Tool Execution Pipeline

```rust
// awakened-core/src/tool_executor.rs

pub struct ToolExecutor {
    registry: Arc<ToolRegistry>,
    permissions: Arc<PermissionSet>,
    sandbox: Option<SandboxConfig>,
}

impl ToolExecutor {
    pub async fn execute(
        &self,
        call: ToolCall,
    ) -> Result<ToolResult, ToolError> {
        // 1. Validate tool exists
        let tool = self.registry.get(&call.name)
            .ok_or(ToolError::NotFound(call.name.clone()))?;

        // 2. Check permissions
        self.permissions.check(&call, &tool)?;

        // 3. Validate arguments
        let args = tool.validate_args(&call.arguments)?;

        // 4. Execute (with timeout)
        let timeout = tool.timeout().unwrap_or(Duration::from_secs(30));
        let result = tokio::time::timeout(
            timeout,
            tool.execute(args, &self.sandbox)
        ).await??;

        // 5. Sanitize output
        Ok(result.sanitize())
    }
}
```

---

### 3.2 awakened-server: Client Connections

Manages Unix socket connections, session persistence, and the server-side protocol.

#### 3.2.1 Server

```rust
// awakened-server/src/server.rs

use tokio::net::UnixListener;
use awakened_protocol::{Message, Request, Response};

pub struct Server {
    listener: UnixListener,
    session_manager: SessionManager,
    agent_runtime: Arc<Mutex<AgentRuntime>>,
    connections: HashMap<ConnectionId, ConnectionHandler>,
}

impl Server {
    pub async fn bind(path: &Path) -> Result<Self, ServerError> {
        // Remove stale socket
        if path.exists() {
            std::fs::remove_file(path)?;
        }

        let listener = UnixListener::bind(path)?;
        Ok(Self {
            listener,
            session_manager: SessionManager::new(),
            agent_runtime: Arc::new(Mutex::new(AgentRuntime::new()?)),
            connections: HashMap::new(),
        })
    }

    pub async fn serve(&mut self) -> Result<(), ServerError> {
        loop {
            let (stream, _) = self.listener.accept().await?;
            let conn_id = ConnectionId::new();

            let handler = ConnectionHandler::new(
                stream,
                conn_id,
                self.session_manager.clone(),
                self.agent_runtime.clone(),
            );

            self.connections.insert(conn_id, handler.clone());
            tokio::spawn(handler.run());
        }
    }
}
```

#### 3.2.2 Session Manager

```rust
// awakened-server/src/session_manager.rs

pub struct SessionManager {
    sessions: Arc<DashMap<SessionId, Session>>,
    storage: Arc<SessionStorage>,
}

impl SessionManager {
    pub fn create(&self, cwd: PathBuf) -> SessionId {
        let session = Session::new(cwd);
        let id = session.id;
        self.sessions.insert(id, session);
        id
    }

    pub fn get(&self, id: &SessionId) -> Option<Session> {
        self.sessions.get(id).map(|r| r.value().clone())
    }

    pub async fn persist(&self, id: &SessionId) -> Result<(), StorageError> {
        if let Some(session) = self.get(id) {
            self.storage.save(&session).await?;
        }
        Ok(())
    }

    pub async fn restore(&self, id: &SessionId) -> Result<Session, StorageError> {
        let session = self.storage.load(id).await?;
        self.sessions.insert(*id, session.clone());
        Ok(session)
    }
}
```

---

### 3.3 awakened-tui: Terminal UI

Ratatui-based terminal interface with two-column layout and sidebar navigation.

#### 3.3.1 Application State

```rust
// awakened-tui/src/app.rs

use ratatui::Frame;
use tui_input::Input;

pub struct App {
    pub state: AppState,
    pub input: Input,
    pub messages: Vec<DisplayMessage>,
    pub sidebar: SidebarState,
    pub active_panel: Panel,
    pub scroll_offset: usize,
    pub status: StatusLine,
    pub tick_rate: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Panel {
    Chat,
    Sidebar,
    ToolOutput,
    Plan,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AppState {
    Idle,
    Thinking,
    ToolExecuting,
    Error,
    Exiting,
}
```

#### 3.3.2 Layout

```rust
// awakened-tui/src/layout.rs

use ratatui::layout::{Constraint, Direction, Layout, Rect};

pub fn main_layout(area: Rect) -> (Rect, Rect) {
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(75),  // Main chat panel
            Constraint::Percentage(25),  // Sidebar
        ])
        .split(area);
    (chunks[0], chunks[1])
}

pub fn chat_layout(area: Rect) -> (Rect, Rect, Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(1),           // Header / status
            Constraint::Percentage(80),   // Messages
            Constraint::Min(3),           // Input box
        ])
        .split(area);
    (chunks[0], chunks[1], chunks[2])
}
```

#### 3.3.3 Render Loop

```rust
// awakened-tui/src/render.rs

impl App {
    pub fn render(&self, frame: &mut Frame) {
        let (main, sidebar) = main_layout(frame.area());

        // Main panel
        self.render_main(frame, main);

        // Sidebar
        self.render_sidebar(frame, sidebar);

        // Status bar
        self.render_status(frame);
    }

    fn render_main(&self, frame: &mut Frame, area: Rect) {
        let (header, messages, input) = chat_layout(area);

        frame.render_widget(self.header_widget(), header);
        frame.render_widget(self.messages_widget(), messages);
        frame.render_widget(self.input_widget(), input);
    }
}
```

#### 3.3.4 Event Handling

```rust
// awakened-tui/src/events.rs

use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};

pub struct EventHandler {
    pub tick_rate: Duration,
}

impl EventHandler {
    pub async fn next(&self) -> Result<Event, EventError> {
        loop {
            tokio::select! {
                _ = tokio::time::sleep(self.tick_rate) => {
                    return Ok(Event::Resize(0, 0)); // Tick
                }
                Ok(event) = tokio::task::spawn_blocking(crossterm::event::read) => {
                    return Ok(event?);
                }
            }
        }
    }
}

impl App {
    pub fn handle_key(&mut self, key: KeyEvent) -> Result<AppAction, AppError> {
        match (self.active_panel, key.code) {
            (Panel::Chat, KeyCode::Enter) => {
                let input = self.input.value().to_string();
                self.input.reset();
                Ok(AppAction::SubmitMessage(input))
            }
            (Panel::Chat, KeyCode::Esc) => {
                Ok(AppAction::SwitchPanel(Panel::Sidebar))
            }
            (Panel::Sidebar, KeyCode::Char('q')) => {
                Ok(AppAction::Exit)
            }
            (Panel::Chat, KeyCode::Char(c)) => {
                self.input.handle_event(&Event::Key(key));
                Ok(AppAction::None)
            }
            _ => Ok(AppAction::None),
        }
    }
}
```

---

### 3.4 awakened-skills: Skill System

Parses SKILL.md files, manages hot-reload, and auto-activates skills based on context.

#### 3.4.1 Skill Definition

```rust
// awakened-skills/src/skill.rs

use serde::{Deserialize, Serialize};

/// Parsed SKILL.md metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Skill {
    pub id: SkillId,
    pub name: String,
    pub version: SemVer,
    pub description: String,
    pub trigger: TriggerPattern,
    pub workflow: Workflow,
    pub tools: Vec<ToolRef>,
    pub dependencies: Vec<SkillRef>,
    pub location: PathBuf,
    pub hash: String, // For hot-reload detection
}

/// How a skill gets activated
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TriggerPattern {
    /// Explicit command: /skill-name
    Command(String),
    /// Keyword matching in user input
    Keywords(Vec<String>),
    /// File extension detection
    Extensions(Vec<String>),
    /// Regex pattern on input
    Regex(String),
    /// Always active
    Always,
}

/// Skill workflow steps
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Workflow {
    pub steps: Vec<WorkflowStep>,
    pub on_complete: Option<OnCompleteAction>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum WorkflowStep {
    ToolCall { tool: String, args: serde_json::Value },
    Prompt { template: String },
    Condition { check: String, then: Box<WorkflowStep>, else_: Box<WorkflowStep> },
    Loop { over: String, body: Box<WorkflowStep> },
}
```

#### 3.4.2 Skill Engine

```rust
// awakened-skills/src/engine.rs

use notify::RecursiveMode;
use std::sync::Arc;

pub struct SkillEngine {
    registry: Arc<RwLock<SkillRegistry>>,
    watcher: Option<notify::RecommendedWatcher>,
    activation_cache: LruCache<String, Vec<SkillRef>>,
}

impl SkillEngine {
    pub fn new(config: &Config) -> Result<Self, SkillError> {
        let registry = SkillRegistry::load(&config.skill_dirs)?;
        let mut engine = Self {
            registry: Arc::new(RwLock::new(registry)),
            watcher: None,
            activation_cache: LruCache::new(NonZeroUsize::new(256).unwrap()),
        };

        // Set up hot-reload if enabled
        if config.skills.hot_reload {
            engine.setup_watcher(&config.skill_dirs)?;
        }

        Ok(engine)
    }

    /// Find skills matching the current input context
    pub fn activate(
        &self,
        input: &UserInput,
        session: &Session,
    ) -> Result<Vec<SkillRef>, SkillError> {
        // Check cache first
        let cache_key = self.cache_key(input, session);
        if let Some(cached) = self.activation_cache.get(&cache_key) {
            return Ok(cached.clone());
        }

        let registry = self.registry.read().unwrap();
        let mut activated = Vec::new();

        for skill in registry.iter() {
            if self.matches(skill, input, session) {
                activated.push(skill.id.clone());
            }
        }

        // Resolve dependencies
        let resolved = registry.resolve_dependencies(&activated)?;

        // Cache result
        self.activation_cache
            .put(cache_key, resolved.clone());

        Ok(resolved)
    }

    fn matches(&self, skill: &Skill, input: &UserInput, session: &Session) -> bool {
        match &skill.trigger {
            TriggerPattern::Command(cmd) => {
                input.text.starts_with(&format!("/{}", cmd))
            }
            TriggerPattern::Keywords(kws) => {
                kws.iter().any(|kw| input.text.contains(kw))
            }
            TriggerPattern::Extensions(exts) => {
                session.cwd.extension()
                    .map(|e| exts.contains(&e.to_string_lossy().to_string()))
                    .unwrap_or(false)
            }
            TriggerPattern::Regex(pat) => {
                Regex::new(pat).map(|r| r.is_match(&input.text)).unwrap_or(false)
            }
            TriggerPattern::Always => true,
        }
    }
}
```

#### 3.4.3 Hot-Reload Watcher

```rust
// awakened-skills/src/watcher.rs

impl SkillEngine {
    fn setup_watcher(&mut self, dirs: &[PathBuf]) -> Result<(), SkillError> {
        let registry = self.registry.clone();
        let cache = self.activation_cache.clone();

        let mut watcher = notify::recommended_watcher(
            move |res: Result<notify::Event, _>| {
                if let Ok(event) = res {
                    for path in event.paths {
                        if path.extension().map_or(false, |e| e == "md") {
                            // Reload skill file
                            if let Ok(skill) = Skill::load(&path) {
                                let mut reg = registry.write().unwrap();
                                reg.upsert(skill);
                                cache.clear(); // Invalidate cache
                            }
                        }
                    }
                }
            }
        )?;

        for dir in dirs {
            watcher.watch(dir, RecursiveMode::Recursive)?;
        }

        self.watcher = Some(watcher);
        Ok(())
    }
}
```

---

### 3.5 awakened-agents: Sub-Agent Orchestration

Manages spawning, communication, and chaining of sub-agents.

#### 3.5.1 Agent Types

```rust
// awakened-agents/src/agent.rs

use tokio::sync::oneshot;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AgentType {
    /// General purpose research/planning
    General,
    /// Code modifications (1-2 files)
    Builder,
    /// Investigation/search
    Investigator,
    /// Code review
    Reviewer,
}

/// Handle to a running sub-agent
pub struct AgentHandle {
    pub id: AgentId,
    pub agent_type: AgentType,
    pub status: AgentStatus,
    pub result_tx: oneshot::Sender<AgentResult>,
    pub result_rx: oneshot::Receiver<AgentResult>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AgentStatus {
    Pending,
    Running,
    Completed,
    Failed(AgentError),
    Cancelled,
}

/// Sub-agent task specification
#[derive(Debug, Clone)]
pub struct AgentTask {
    pub agent_type: AgentType,
    pub goal: String,
    pub context: AgentContext,
    pub constraints: Vec<Constraint>,
    pub timeout: Duration,
}

#[derive(Debug, Clone)]
pub struct AgentContext {
    pub cwd: PathBuf,
    pub files: Vec<PathBuf>,
    pub variables: HashMap<String, String>,
    pub parent_session: SessionId,
}
```

#### 3.5.2 Orchestrator

```rust
// awakened-agents/src/orchestrator.rs

pub struct AgentOrchestrator {
    runtime: Arc<AgentRuntime>,
    active_agents: HashMap<AgentId, AgentHandle>,
    queue: VecDeque<AgentTask>,
    max_concurrent: usize,
}

impl AgentOrchestrator {
    pub fn new(runtime: Arc<AgentRuntime>, max_concurrent: usize) -> Self {
        Self {
            runtime,
            active_agents: HashMap::new(),
            queue: VecDeque::new(),
            max_concurrent,
        }
    }

    /// Spawn a sub-agent for the given task
    pub async fn spawn(&mut self, task: AgentTask) -> Result<AgentId, AgentError> {
        if self.active_agents.len() >= self.max_concurrent {
            self.queue.push_back(task);
            return Ok(AgentId::queued());
        }

        let id = AgentId::new();
        let (tx, rx) = oneshot::channel();

        let handle = AgentHandle {
            id,
            agent_type: task.agent_type,
            status: AgentStatus::Running,
            result_tx: tx,
            result_rx: rx,
        };

        // Clone for spawned task
        let runtime = self.runtime.clone();
        let task_clone = task.clone();

        tokio::spawn(async move {
            let result = Self::execute_agent(runtime, task_clone).await;
            let _ = tx.send(result);
        });

        self.active_agents.insert(id, handle);
        Ok(id)
    }

    /// Chain multiple agents sequentially
    pub async fn chain(
        &mut self,
        tasks: Vec<AgentTask>,
    ) -> Result<Vec<AgentResult>, AgentError> {
        let mut results = Vec::new();
        let mut context = tasks.first()
            .map(|t| t.context.clone())
            .unwrap_or_default();

        for task in tasks {
            let mut task = task;
            task.context = context.clone();

            let result = self.spawn(task).await?;
            let handle = self.active_agents.get(&result).unwrap();
            let agent_result = handle.result_rx.await?;

            // Pass output to next agent's context
            context.variables.extend(agent_result.variables.clone());
            results.push(agent_result);
        }

        Ok(results)
    }

    async fn execute_agent(
        runtime: Arc<AgentRuntime>,
        task: AgentTask,
    ) -> AgentResult {
        match task.agent_type {
            AgentType::General => Self::run_general(runtime, task).await,
            AgentType::Builder => Self::run_builder(runtime, task).await,
            AgentType::Investigator => Self::run_investigator(runtime, task).await,
            AgentType::Reviewer => Self::run_reviewer(runtime, task).await,
        }
    }
}
```

---

### 3.6 awakened-tools: Unified Tool Interface

Registry and execution interface for all tools (local + API).

#### 3.6.1 Tool Trait

```rust
// awakened-tools/src/tool.rs

use async_trait::async_trait;
use serde_json::Value;

#[async_trait]
pub trait Tool: Send + Sync + std::fmt::Debug {
    fn name(&self) -> &str;
    fn description(&self) -> &str;
    fn parameters(&self) -> &ToolParameters;

    /// Execute the tool with validated arguments
    async fn execute(
        &self,
        args: ToolArguments,
        sandbox: &Option<SandboxConfig>,
    ) -> Result<ToolResult, ToolError>;

    /// Tool execution timeout (default: 30s)
    fn timeout(&self) -> Option<Duration> {
        None
    }

    /// Permission level required
    fn permission_level(&self) -> PermissionLevel {
        PermissionLevel::Read
    }
}

/// Tool parameter schema for LLM consumption
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolParameters {
    pub schema: serde_json::Value, // JSON Schema
    pub required: Vec<String>,
}

/// Validated tool arguments
#[derive(Debug, Clone)]
pub struct ToolArguments {
    pub values: HashMap<String, Value>,
}

/// Tool execution result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolResult {
    pub success: bool,
    pub output: String,
    pub error: Option<String>,
    pub metadata: HashMap<String, Value>,
}

impl ToolResult {
    pub fn sanitize(self) -> Self {
        // Strip ANSI codes, limit output size, redact secrets
        Self {
            output: sanitize_output(&self.output, MAX_OUTPUT_SIZE),
            ..self
        }
    }
}
```

#### 3.6.2 Tool Registry

```rust
// awakened-tools/src/registry.rs

pub struct ToolRegistry {
    tools: HashMap<String, Box<dyn Tool>>,
    categories: HashMap<String, Vec<String>>,
}

impl ToolRegistry {
    pub fn new() -> Self {
        let mut registry = Self {
            tools: HashMap::new(),
            categories: HashMap::new(),
        };

        // Register built-in tools
        registry.register(Box::new(ReadTool::new()));
        registry.register(Box::new(WriteTool::new()));
        registry.register(Box::new(EditTool::new()));
        registry.register(Box::new(BashTool::new()));
        registry.register(Box::new(GrepTool::new()));
        registry.register(Box::new(GlobTool::new()));
        registry.register(Box::new(WebSearchTool::new()));
        registry.register(Box::new(BrowserTool::new()));
        // ... 30+ tools

        registry
    }

    pub fn register(&mut self, tool: Box<dyn Tool>) {
        let name = tool.name().to_string();
        let category = tool.category().to_string();
        self.tools.insert(name.clone(), tool);
        self.categories
            .entry(category)
            .or_default()
            .push(name);
    }

    pub fn get(&self, name: &str) -> Option<&dyn Tool> {
        self.tools.get(name).map(|t| t.as_ref())
    }

    /// Generate tool definitions for LLM API
    pub fn tool_definitions(&self) -> Vec<ToolDefinition> {
        self.tools.values()
            .map(|t| ToolDefinition {
                name: t.name().to_string(),
                description: t.description().to_string(),
                parameters: t.parameters().clone(),
            })
            .collect()
    }
}
```

#### 3.6.3 Built-in Tools

| Tool | Category | Permission | Description |
|------|----------|------------|-------------|
| `read` | File | Read | Read file contents |
| `write` | File | Write | Write file contents |
| `edit` | File | Write | Exact string replacement |
| `bash` | Shell | Execute | Run shell commands |
| `grep` | Search | Read | Regex file search |
| `glob` | Search | Read | Glob file search |
| `websearch` | API | Network | Web search |
| `browser` | API | Network | Browser automation |
| `skill` | System | Read | Load skill definitions |
| `task` | System | Execute | Spawn sub-agent |

---

### 3.7 awakened-plugins: Plugin System

WASM-based plugin sandboxing with marketplace and policy enforcement.

#### 3.7.1 Plugin Registry

```rust
// awakened-plugins/src/registry.rs

use wasmtime::{Engine, Store, Linker};

pub struct PluginRegistry {
    engine: wasmtime::Engine,
    plugins: HashMap<PluginId, Plugin>,
    policy: PolicyEngine,
    marketplace: Option<MarketplaceClient>,
}

pub struct Plugin {
    pub id: PluginId,
    pub name: String,
    pub version: SemVer,
    pub manifest: PluginManifest,
    pub module: wasmtime::Module,
    pub hash: String,
    pub status: PluginStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginManifest {
    pub name: String,
    pub version: String,
    pub description: String,
    pub author: String,
    pub permissions: Vec<Permission>,
    pub hooks: Vec<PluginHook>,
    pub dependencies: Vec<Dependency>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PluginHook {
    OnMessage,    // Called before LLM prompt
    OnToolCall,   // Called before tool execution
    OnResponse,   // Called after LLM response
    OnStartup,    // Called on plugin load
    OnShutdown,   // Called on plugin unload
}
```

#### 3.7.2 Policy Engine

```rust
// awakened-plugins/src/policy.rs

pub struct PolicyEngine {
    rules: Vec<PolicyRule>,
    blocklist: HashSet<String>,
    allowlist: Option<HashSet<String>>,
}

#[derive(Debug, Clone)]
pub struct PolicyRule {
    pub id: RuleId,
    pub plugin: Option<PluginId>, // None = global
    pub resource: ResourcePattern,
    pub action: Action,
    pub effect: Effect, // Allow | Deny
    pub condition: Option<Condition>,
}

impl PolicyEngine {
    pub fn check(
        &self,
        plugin: &PluginId,
        resource: &Resource,
        action: &Action,
    ) -> Result<(), PolicyError> {
        // Check blocklist first
        if self.blocklist.contains(&plugin.to_string()) {
            return Err(PolicyError::Blocked(plugin.clone()));
        }

        // Check allowlist if configured
        if let Some(allowlist) = &self.allowlist {
            if !allowlist.contains(&plugin.to_string()) {
                return Err(PolicyError::NotAllowed(plugin.clone()));
            }
        }

        // Evaluate rules (most specific wins)
        let matching_rules = self.rules.iter()
            .filter(|r| r.matches(plugin, resource, action))
            .collect::<Vec<_>>();

        if matching_rules.iter().any(|r| r.effect == Effect::Deny) {
            return Err(PolicyError::Denied(resource.clone(), action.clone()));
        }

        Ok(())
    }
}
```

#### 3.7.3 WASM Plugin Execution

```rust
// awakened-plugins/src/runtime.rs

pub struct PluginRuntime {
    engine: wasmtime::Engine,
    linker: wasmtime::Linker<PluginContext>,
}

impl PluginRuntime {
    pub fn new() -> Result<Self, PluginError> {
        let mut config = wasmtime::Config::new();
        config.cranelift_opt_level(wasmtime::OptLevel::SpeedAndSize);
        config.consume_fuel(true); // Prevent infinite loops

        let engine = wasmtime::Engine::new(&config)?;
        let mut linker = wasmtime::Linker::new(&engine);

        // Expose host functions to plugins
        linker.func_wrap("awakened", "log", |caller: Caller<'_, PluginContext>, level: i32, msg_ptr: i32, msg_len: i32| {
            // Plugin logging
        })?;

        linker.func_wrap("awakened", "call_tool", |caller: Caller<'_, PluginContext>, tool_ptr: i32, tool_len: i32| {
            // Plugin can call tools (subject to policy)
        })?;

        Ok(Self { engine, linker })
    }

    pub async fn execute_hook(
        &self,
        plugin: &Plugin,
        hook: &PluginHook,
        input: &[u8],
    ) -> Result<Vec<u8>, PluginError> {
        let mut store = wasmtime::Store::new(
            &self.engine,
            PluginContext::new(plugin.id.clone()),
        );

        // Set fuel limit (prevent runaway plugins)
        store.set_fuel(10_000_000)?;

        let instance = self.linker.instantiate(&mut store, &plugin.module)?;
        let hook_fn = instance.get_typed_func::<(i32, i32), (i32, i32)>(
            &mut store,
            hook.export_name(),
        )?;

        // Allocate input in WASM memory
        let (ptr, len) = self.allocate_input(&mut store, &instance, input)?;

        // Execute hook
        let (result_ptr, result_len) = hook_fn.call(&mut store, (ptr, len))?;

        // Read result from WASM memory
        let result = self.read_output(&mut store, &instance, result_ptr, result_len)?;

        Ok(result)
    }
}
```

---

### 3.8 awakened-memory: Persistent Memory

Multi-layer memory with ONNX embeddings, semantic vectors, and cosine similarity.

#### 3.8.1 Memory Store

```rust
// awakened-memory/src/store.rs

use ndarray::Array1;
use ort::Session;

pub struct MemoryStore {
    embedding_model: Arc<Session>,
    vector_db: VectorDatabase,
    conversation_log: ConversationLog,
    config: MemoryConfig,
}

/// A single memory entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryEntry {
    pub id: MemoryId,
    pub content: String,
    pub embedding: Vec<f32>, // 384-dim (all-MiniLM-L6-v2)
    pub metadata: MemoryMetadata,
    pub created_at: DateTime<Utc>,
    pub access_count: u64,
    pub last_accessed: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryMetadata {
    pub source: MemorySource,
    pub session_id: SessionId,
    pub turn_id: Option<TurnId>,
    pub importance: f32, // 0.0 - 1.0
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MemorySource {
    Conversation,
    File,
    Skill,
    UserNote,
    System,
}
```

#### 3.8.2 Embedding Engine

```rust
// awakened-memory/src/embedding.rs

pub struct EmbeddingEngine {
    session: ort::Session,
    tokenizer: Tokenizer,
    dim: usize, // 384 for all-MiniLM-L6-v2
}

impl EmbeddingEngine {
    pub fn new(model_path: &Path) -> Result<Self, MemoryError> {
        let session = ort::Session::builder()?
            .with_intra_threads(num_cpus::get())?
            .commit_from_file(model_path)?;

        let tokenizer = Tokenizer::from_file(model_path.join("tokenizer.json"))?;

        Ok(Self {
            session,
            tokenizer,
            dim: 384,
        })
    }

    pub fn embed(&self, text: &str) -> Result<Array1<f32>, MemoryError> {
        // Tokenize
        let tokens = self.tokenizer.encode(text, true)?;

        // Prepare ONNX inputs
        let input_ids = tokens.get_ids().to_vec();
        let attention_mask = tokens.get_attention_mask().to_vec();
        let token_type_ids = tokens.get_type_ids().to_vec();

        // Run inference
        let outputs = self.session.run(ort::inputs![
            "input_ids" => Array1::from(input_ids),
            "attention_mask" => Array1::from(attention_mask),
            "token_type_ids" => Array1::from(token_type_ids),
        ]?)?;

        // Extract embedding (mean pooling)
        let embeddings = outputs["token_embeddings"].try_extract_tensor::<f32>()?;
        let pooled = self.mean_pool(&embeddings, &attention_mask);

        // Normalize
        Ok(self.normalize(&pooled))
    }

    pub fn similarity(&self, a: &Array1<f32>, b: &Array1<f32>) -> f32 {
        // Cosine similarity
        let dot = a.dot(b);
        let norm_a = a.dot(a).sqrt();
        let norm_b = b.dot(b).sqrt();
        dot / (norm_a * norm_b)
    }
}
```

#### 3.8.3 Vector Database

```rust
// awakened-memory/src/vector_db.rs

use rusqlite::{Connection, params};

pub struct VectorDatabase {
    conn: Connection,
    index: HnswIndex, // Approximate nearest neighbor
}

impl VectorDatabase {
    pub fn new(db_path: &Path) -> Result<Self, MemoryError> {
        let conn = Connection::open(db_path.join("memory.db"))?;

        // Create tables
        conn.execute_batch("
            CREATE TABLE IF NOT EXISTS memories (
                id TEXT PRIMARY KEY,
                content TEXT NOT NULL,
                metadata TEXT NOT NULL,
                created_at TEXT NOT NULL,
                access_count INTEGER DEFAULT 0,
                last_accessed TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS embeddings (
                memory_id TEXT PRIMARY KEY REFERENCES memories(id),
                vector BLOB NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_memories_created ON memories(created_at);
            CREATE INDEX IF NOT EXISTS idx_memories_source ON memories(metadata);
        ")?;

        Ok(Self {
            conn,
            index: HnswIndex::new(384, 16)?,
        })
    }

    pub async fn store(&mut self, entry: MemoryEntry) -> Result<(), MemoryError> {
        let tx = self.conn.transaction()?;

        tx.execute(
            "INSERT OR REPLACE INTO memories (id, content, metadata, created_at, access_count, last_accessed)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                entry.id.to_string(),
                entry.content,
                serde_json::to_string(&entry.metadata)?,
                entry.created_at.to_rfc3339(),
                entry.access_count,
                entry.last_accessed.to_rfc3339(),
            ],
        )?;

        // Store embedding as binary blob
        let embedding_bytes = entry.embedding.iter()
            .flat_map(|f| f.to_le_bytes())
            .collect::<Vec<u8>>();

        tx.execute(
            "INSERT OR REPLACE INTO embeddings (memory_id, vector) VALUES (?1, ?2)",
            params![entry.id.to_string(), embedding_bytes],
        )?;

        tx.commit()?;

        // Add to HNSW index
        self.index.add(entry.id, &entry.embedding)?;

        Ok(())
    }

    pub fn search(
        &self,
        query_embedding: &Array1<f32>,
        limit: usize,
        threshold: f32,
    ) -> Result<Vec<(MemoryId, f32)>, MemoryError> {
        // HNSW approximate search
        let candidates = self.index.search(query_embedding, limit * 2)?;

        // Re-rank with exact cosine similarity
        let mut results: Vec<(MemoryId, f32)> = Vec::new();
        for (id, _) in candidates {
            let stored = self.get_embedding(&id)?;
            let sim = self.cosine_similarity(query_embedding, &stored);
            if sim >= threshold {
                results.push((id, sim));
            }
        }

        // Sort by similarity, take top-k
        results.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        Ok(results.into_iter().take(limit).collect())
    }
}
```

---

### 3.9 awakened-config: Configuration Management

TOML-based configuration with auto-detection and validation.

#### 3.9.1 Configuration Structure

```rust
// awakened-config/src/config.rs

use serde::{Deserialize, Serialize};
use once_cell::sync::OnceCell;

/// Global config singleton (initialized once, read many)
static CONFIG: OnceCell<Config> = OnceCell::new();

pub fn get_config() -> &'static Config {
    CONFIG.get().expect("Config not initialized")
}

pub fn init_config(config: Config) -> Result<(), ConfigError> {
    CONFIG.set(config).map_err(|_| ConfigError::AlreadyInitialized)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub llm: LlmConfig,
    pub skills: SkillsConfig,
    pub agents: AgentsConfig,
    pub plugins: PluginsConfig,
    pub memory: MemoryConfig,
    pub tui: TuiConfig,
    pub server: ServerConfig,
    pub tools: ToolsConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmConfig {
    pub provider: LlmProvider,
    pub model: String,
    pub api_key: Option<SecretString>,
    pub base_url: Option<Url>,
    pub temperature: f32,
    pub max_tokens: usize,
    pub timeout: Duration,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum LlmProvider {
    OpenAI,
    Anthropic,
    Ollama,
    Custom(Url),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillsConfig {
    pub dirs: Vec<PathBuf>,
    pub hot_reload: bool,
    pub auto_activate: bool,
    pub cache_size: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentsConfig {
    pub max_concurrent: usize,
    pub default_timeout: Duration,
    pub chain_limit: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TuiConfig {
    pub theme: Theme,
    pub tick_rate: Duration,
    pub show_sidebar: bool,
    pub sidebar_width: u16,
    pub max_history: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    pub socket_path: PathBuf,
    pub session_dir: PathBuf,
    pub max_connections: usize,
}
```

#### 3.9.2 Config Loader

```rust
// awakened-config/src/loader.rs

pub struct ConfigLoader;

impl ConfigLoader {
    pub fn load() -> Result<Config, ConfigError> {
        // Priority: CLI args > env vars > project config > global config > defaults

        let global = Self::load_global()?;
        let project = Self::load_project()?;
        let env = Self::load_env()?;

        // Merge with precedence
        let mut config = global.merge(project)?;
        config = config.merge(env)?;

        // Auto-detect
        config = config.auto_detect()?;

        // Validate
        config.validate()?;

        Ok(config)
    }

    fn load_global() -> Result<Config, ConfigError> {
        let path = etcetera::home_dir()?
            .join(".config")
            .join("awakened")
            .join("config.toml");

        if path.exists() {
            let content = std::fs::read_to_string(&path)?;
            Ok(toml::from_str(&content)?)
        } else {
            Ok(Config::default())
        }
    }

    fn load_project() -> Result<Config, ConfigError> {
        let path = PathBuf::from(".awakened/config.toml");
        if path.exists() {
            let content = std::fs::read_to_string(&path)?;
            Ok(toml::from_str(&content)?)
        } else {
            Ok(Config::default())
        }
    }

    fn load_env() -> Result<Config, ConfigError> {
        let mut config = Config::default();

        if let Ok(key) = std::env::var("AWAKENED_API_KEY") {
            config.llm.api_key = Some(SecretString::from(key));
        }

        if let Ok(model) = std::env::var("AWAKENED_MODEL") {
            config.llm.model = model;
        }

        if let Ok(provider) = std::env::var("AWAKENED_PROVIDER") {
            config.llm.provider = match provider.as_str() {
                "openai" => LlmProvider::OpenAI,
                "anthropic" => LlmProvider::Anthropic,
                "ollama" => LlmProvider::Ollama,
                _ => LlmProvider::Custom(Url::parse(&provider)?),
            };
        }

        Ok(config)
    }
}
```

---

### 3.10 awakened-protocol: Wire Protocol

Message types for client-server communication over Unix sockets.

#### 3.10.1 Message Format

```rust
// awakened-protocol/src/message.rs

use serde::{Deserialize, Serialize};

/// Newline-delimited JSON message over Unix socket
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Message {
    Request(Request),
    Response(Response),
    Event(ServerEvent),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Request {
    pub id: RequestId,
    pub session_id: Option<SessionId>,
    pub payload: RequestPayload,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "method", rename_all = "snake_case")]
pub enum RequestPayload {
    Chat {
        message: String,
        context: Option<ChatContext>,
    },
    CreateSession {
        cwd: PathBuf,
    },
    SwitchSession {
        session_id: SessionId,
    },
    ListSessions,
    GetSession {
        session_id: SessionId,
    },
    Cancel,
    SkillList,
    SkillActivate {
        skill_id: String,
    },
    AgentSpawn {
        task: AgentTask,
    },
    AgentStatus {
        agent_id: AgentId,
    },
    PluginList,
    PluginInstall {
        name: String,
        version: Option<String>,
    },
    ConfigGet {
        key: String,
    },
    ConfigSet {
        key: String,
        value: serde_json::Value,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Response {
    pub id: RequestId,
    pub payload: ResponsePayload,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ResponsePayload {
    Success {
        data: serde_json::Value,
    },
    Error {
        code: ErrorCode,
        message: String,
        details: Option<serde_json::Value>,
    },
}

/// Server-pushed events (streaming)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum ServerEvent {
    SessionCreated { session_id: SessionId },
    MessageDelta { delta: String },
    ToolCallStart { tool: String, args: serde_json::Value },
    ToolCallComplete { tool: String, result: ToolResult },
    Thinking { status: String },
    TurnComplete {
        response: String,
        tool_calls: usize,
        duration_ms: u64,
    },
    Error { code: ErrorCode, message: String },
    AgentSpawned { agent_id: AgentId, agent_type: AgentType },
    AgentComplete { agent_id: AgentId, result: AgentResult },
    SkillActivated { skill_id: String },
    PluginLoaded { plugin_id: String },
}
```

#### 3.10.2 Protocol Version

```rust
// awakened-protocol/src/version.rs

pub const PROTOCOL_VERSION: u32 = 1;
pub const PROTOCOL_NAME: &str = "awakened-v1";

/// Handshake message sent on connection
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Handshake {
    pub protocol: String,
    pub version: u32,
    pub client_id: String,
    pub capabilities: Vec<String>,
}

impl Handshake {
    pub fn new(client_id: String) -> Self {
        Self {
            protocol: PROTOCOL_NAME.to_string(),
            version: PROTOCOL_VERSION,
            client_id,
            capabilities: vec![
                "streaming".to_string(),
                "sessions".to_string(),
                "skills".to_string(),
                "agents".to_string(),
                "plugins".to_string(),
            ],
        }
    }

    pub fn validate(&self) -> Result<(), ProtocolError> {
        if self.protocol != PROTOCOL_NAME {
            return Err(ProtocolError::InvalidProtocol(self.protocol.clone()));
        }
        if self.version != PROTOCOL_VERSION {
            return Err(ProtocolError::VersionMismatch {
                expected: PROTOCOL_VERSION,
                got: self.version,
            });
        }
        Ok(())
    }
}
```

---

## 4. Data Flow

### 4.1 User Request Flow

```
User Input
    │
    ▼
┌─────────────────┐
│   awakened-tui   │  ← Keyboard input, render output
│   (ratatui)      │
└────────┬────────┘
         │ UserInput { text, context }
         ▼
┌─────────────────┐
│ awakened-server  │  ← Unix socket, session lookup
│  (connection)    │
└────────┬────────┘
         │ Request { session_id, payload: Chat }
         ▼
┌─────────────────┐
│ awakened-core    │  ← run_turn()
│  (agent loop)    │
└────────┬────────┘
         │
    ┌────┴────┐
    ▼         ▼
┌───────┐ ┌──────────┐
│Skills │ │  Memory   │  ← Activate skills, retrieve context
│Engine │ │  Store    │
└───┬───┘ └────┬─────┘
    │          │
    ▼          ▼
┌─────────────────┐
│  LLM Provider   │  ← Build prompt, call API
│  (OpenAI/etc)   │
└────────┬────────┘
         │ Response { tool_calls[], text }
         ▼
┌─────────────────┐
│  Tool Executor  │  ← Dispatch tools in parallel
│  (registry)     │
└────────┬────────┘
         │ ToolResult[]
         ▼
┌─────────────────┐
│  Memory Store   │  ← Persist turn record
│  (embeddings)   │
└────────┬────────┘
         │
         ▼
┌─────────────────┐
│ awakened-server  │  ← Stream events back
│  (connection)    │
└────────┬────────┘
         │ ServerEvent[] (streaming)
         ▼
┌─────────────────┐
│   awakened-tui   │  ← Render response
│   (ratatui)      │
└─────────────────┘
```

### 4.2 Tool Dispatch Pipeline

```
LLM Tool Call
    │
    ▼
┌──────────────┐
│ ToolRegistry │ ← Lookup tool by name
└──────┬───────┘
       │
       ▼
┌──────────────┐
│ PermissionSet│ ← Check: allowed? (ask/allow/deny)
└──────┬───────┘
       │
       ▼
┌──────────────┐
│  Validator   │ ← Validate args against JSON Schema
└──────┬───────┘
       │
       ▼
┌──────────────┐
│  Executor    │ ← Run tool (with timeout)
└──────┬───────┘
       │
       ▼
┌──────────────┐
│  Sanitizer   │ ← Strip ANSI, limit size, redact
└──────┬───────┘
       │
       ▼
┌──────────────┐
│   Result     │ ← Return to LLM for next turn
└──────────────┘
```

### 4.3 Agent Spawn/Communication Model

```
Parent Agent
    │
    │ spawn(AgentTask)
    ▼
┌──────────────────┐
│ Orchestrator     │ ← Check concurrency limit
│                  │    Queue if at capacity
└────────┬─────────┘
         │
         ▼
┌──────────────────┐
│ tokio::spawn()   │ ← Isolated async task
│                  │    oneshot::channel for result
└────────┬─────────┘
         │
    ┌────┴────┐
    ▼         ▼
┌───────┐ ┌──────────┐
│Agent  │ │ Context   │ ← cwd, files, variables
│Runtime│ │ inherited │    from parent session
└───┬───┘ └──────────┘
    │
    ▼
┌──────────────────┐
│ run_turn()       │ ← Same loop as parent
│ (isolated)       │    separate session state
└────────┬─────────┘
         │
         ▼
┌──────────────────┐
│ oneshot::send()  │ ← Result back to parent
└──────────────────┘
```

### 4.4 Skill Activation Flow

```
User Input: "add error handling to the Rust module"
    │
    ▼
┌──────────────────┐
│ SkillEngine      │
│ .activate()      │
└────────┬─────────┘
         │
    ┌────┴────────────────────┐
    ▼                         ▼
┌──────────┐          ┌──────────────┐
│ Keyword  │          │  Extension   │
│ Match    │          │  Detection   │
│ "error"  │          │  ".rs"       │
│ "Rust"   │          │              │
└────┬─────┘          └──────┬───────┘
     │                       │
     ▼                       ▼
┌──────────────────────────────────┐
│  Matched Skills:                 │
│  - m06-error-handling (keyword)  │
│  - rust-router (keyword)         │
│  - coding-guidelines (extension) │
└────────┬─────────────────────────┘
         │
         ▼
┌──────────────────┐
│ Resolve          │ ← Load dependencies
│ Dependencies     │    (topological sort)
└────────┬─────────┘
         │
         ▼
┌──────────────────┐
│ Inject into      │ ← Skill context added
│ System Prompt    │    to LLM prompt
└──────────────────┘
```

---

## 5. Protocol Design

### 5.1 Unix Socket Message Format

Messages are newline-delimited JSON (NDJSON) over Unix domain sockets:

```
{"type":"request","id":"req-001","session_id":"sess-abc","payload":{"method":"chat","message":"hello"}}\n
{"type":"event","event":"thinking","status":"processing"}\n
{"type":"event","event":"message_delta","delta":"Hello"}\n
{"type":"event","event":"message_delta","delta":"!"}\n
{"type":"event","event":"turn_complete","response":"Hello!","tool_calls":0,"duration_ms":1234}\n
{"type":"response","id":"req-001","payload":{"status":"success","data":{}}}\n
```

### 5.2 Connection Lifecycle

```
Client                          Server
  │                               │
  │─── Connect (Unix socket) ────▶│
  │                               │
  │─── Handshake ────────────────▶│  { protocol, version, capabilities }
  │◀── Handshake ACK ────────────│  { protocol, version, accepted }
  │                               │
  │─── CreateSession ────────────▶│
  │◀── SessionCreated ───────────│  { session_id }
  │                               │
  │─── Chat { message } ─────────▶│
  │◀── Thinking ─────────────────│  (streaming event)
  │◀── MessageDelta ─────────────│  (streaming event)
  │◀── ToolCallStart ────────────│  (streaming event)
  │◀── ToolCallComplete ─────────│  (streaming event)
  │◀── TurnComplete ─────────────│  (streaming event)
  │◀── Response { success } ─────│
  │                               │
  │─── Chat { message } ─────────▶│  (next turn)
  │◀── ... ──────────────────────│
  │                               │
  │─── Disconnect ───────────────▶│
  │                               │  Session persists to disk
```

### 5.3 Session Lifecycle

```
                    ┌──────────────┐
                    │   Created    │  ← create_session(cwd)
                    └──────┬───────┘
                           │
                    ┌──────▼───────┐
                    │    Active    │  ← chat(), tool calls
                    └──────┬───────┘
                           │
              ┌────────────┼────────────┐
              │            │            │
       ┌──────▼──────┐ ┌───▼────┐ ┌────▼─────┐
       │  Persisted  │ │Paused  │ │ Cancelled│
       │ (to disk)   │ │        │ │          │
       └──────┬──────┘ └───┬────┘ └────┬─────┘
              │            │           │
       ┌──────▼──────┐ ┌───▼────┐ ┌────▼─────┐
       │   Restored  │ │Resumed │ │  Closed  │
       │ (from disk) │ │        │ │          │
       └─────────────┘ └────────┘ └──────────┘
```

### 5.4 Error Codes

```rust
// awakened-protocol/src/errors.rs

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    // Protocol errors
    InvalidRequest,
    VersionMismatch,
    AuthenticationFailed,

    // Session errors
    SessionNotFound,
    SessionLocked,
    SessionExpired,

    // Tool errors
    ToolNotFound,
    ToolPermissionDenied,
    ToolTimeout,
    ToolExecutionFailed,

    // Agent errors
    AgentNotFound,
    AgentLimitReached,
    AgentTimeout,

    // Skill errors
    SkillNotFound,
    SkillLoadFailed,
    SkillDependencyMissing,

    // Plugin errors
    PluginNotFound,
    PluginInstallFailed,
    PluginPolicyViolation,

    // System errors
    InternalError,
    RateLimited,
    LlmProviderError,
    ConfigError,
}
```

---

## 6. Performance Strategy

### 6.1 Startup Time Optimization

| Technique | Implementation | Expected Gain |
|-----------|---------------|---------------|
| Lazy initialization | `OnceCell` for config, models | 40ms → 5ms |
| Binary size | LTO + opt-level="z" + strip | 45MB → 12MB |
| Fast path | Skip TUI if `--json` flag | 60ms → 15ms |
| Pre-warm | Background model load after first response | Perceptual: 0ms |
| Minimal deps | Avoid heavy crates in hot path | 20ms → 5ms |

```rust
// awakened-cli/src/main.rs

fn main() -> Result<(), Box<dyn Error>> {
    let start = Instant::now();

    // 1. Parse CLI args (fast path)
    let args = CliArgs::parse();

    // 2. Load config (lazy)
    let config = ConfigLoader::load()?;

    // 3. Initialize tracing (only if requested)
    if args.verbose {
        init_tracing(&args.log_level)?;
    }

    // 4. Start server + TUI
    if args.tui {
        run_tui(config)?;
    } else if args.server {
        run_server(config)?;
    } else {
        run_cli(config, args)?;
    }

    tracing::info!("Startup complete in {:?}", start.elapsed());
    Ok(())
}
```

### 6.2 Memory Management

```rust
// Memory budget per component
const MEMORY_BUDGET: MemoryBudget = MemoryBudget {
    tui_render:     2 * 1024 * 1024,  // 2MB
    agent_runtime:  8 * 1024 * 1024,  // 8MB
    memory_store:  16 * 1024 * 1024,  // 16MB (embeddings cache)
    tool_output:    4 * 1024 * 1024,  // 4MB (max per tool)
    plugin_runtime: 8 * 1024 * 1024,  // 8MB (WASM)
    total:         38 * 1024 * 1024,  // 38MB target
};

// LRU cache for embeddings
struct EmbeddingCache {
    cache: LruCache<String, Array1<f32>>,
    max_memory: usize,
}

impl EmbeddingCache {
    fn get_or_compute(&mut self, text: &str, engine: &EmbeddingEngine) -> Array1<f32> {
        if let Some(embedding) = self.cache.get(text) {
            return embedding.clone();
        }

        let embedding = engine.embed(text).unwrap();
        self.cache.put(text.to_string(), embedding.clone());
        embedding
    }
}
```

### 6.3 Async Patterns

```rust
// Parallel tool execution
async fn execute_tools_parallel(
    executor: &ToolExecutor,
    calls: Vec<ToolCall>,
) -> Vec<ToolResult> {
    let futures: Vec<_> = calls
        .into_iter()
        .map(|call| {
            let executor = executor.clone();
            tokio::spawn(async move {
                executor.execute(call).await
            })
        })
        .collect();

    // Wait for all, collect results
    join_all(futures)
        .await
        .into_iter()
        .filter_map(|r| r.ok())
        .filter_map(|r| r.ok())
        .collect()
}

// Streaming LLM response
async fn stream_ll_response(
    provider: &LlmProvider,
    prompt: &str,
    event_tx: &mpsc::UnboundedSender<ServerEvent>,
) -> Result<String, LlmError> {
    let mut stream = provider.chat_stream(prompt).await?;
    let mut full_response = String::new();

    while let Some(chunk) = stream.next().await {
        let delta = chunk?.delta;
        full_response.push_str(&delta);

        // Push to TUI immediately
        event_tx.send(ServerEvent::MessageDelta { delta })?;
    }

    Ok(full_response)
}
```

### 6.4 Parallel Execution Model

```
                    ┌─────────────┐
                    │  User Input │
                    └──────┬──────┘
                           │
                    ┌──────▼──────┐
                    │ Skill Match │ (sequential, fast)
                    └──────┬──────┘
                           │
                    ┌──────▼──────┐
                    │  LLM Call   │ (async, streaming)
                    └──────┬──────┘
                           │
              ┌────────────┼────────────┐
              ▼            ▼            ▼
        ┌──────────┐ ┌──────────┐ ┌──────────┐
        │ Tool A   │ │ Tool B   │ │ Tool C   │ (parallel)
        │ (read)   │ │ (grep)   │ │ (bash)   │
        └────┬─────┘ └────┬─────┘ └────┬─────┘
             │            │            │
             └────────────┼────────────┘
                          ▼
                   ┌─────────────┐
                   │  Aggregate  │ (sequential)
                   └──────┬──────┘
                          │
                   ┌──────▼──────┐
                   │  LLM Call   │ (async, with tool results)
                   └──────┬──────┘
                          │
                   ┌──────▼──────┐
                   │  Response   │ (streaming to TUI)
                   └─────────────┘
```

---

## 7. Cross-Platform Support

### 7.1 Platform Matrix

| Feature | Linux | macOS | Windows (WSL) | Windows (native) |
|---------|-------|-------|---------------|------------------|
| Unix socket | ✅ | ✅ | ✅ | ❌ (named pipes) |
| TUI (ratatui) | ✅ | ✅ | ✅ | ✅ |
| Shell commands | bash | zsh/bash | bash (WSL) | powershell/cmd |
| File paths | `/home/` | `/Users/` | `/home/` (WSL) | `C:\Users\` |
| ONNX runtime | ✅ | ✅ | ✅ | ✅ |
| WASM plugins | ✅ | ✅ | ✅ | ✅ |
| Config dir | `~/.config/` | `~/.config/` | `~/.config/` | `%APPDATA%` |

### 7.2 Platform Abstraction

```rust
// awakened-config/src/platform.rs

#[cfg(unix)]
pub fn get_socket_path() -> PathBuf {
    let dir = std::env::var("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/tmp"));
    dir.join("awakened.sock")
}

#[cfg(windows)]
pub fn get_socket_path() -> PathBuf {
    PathBuf::from(r"\\.\pipe\awakened")
}

#[cfg(unix)]
pub fn get_config_dir() -> PathBuf {
    etcetera::choose_base_strategy()
        .map(|s| s.config_dir.join("awakened"))
        .unwrap_or_else(|_| PathBuf::from(".awakened"))
}

#[cfg(windows)]
pub fn get_config_dir() -> PathBuf {
    etcetera::choose_base_strategy()
        .map(|s| s.config_dir.join("awakened"))
        .unwrap_or_else(|_| PathBuf::from(".awakened"))
}

/// Detect shell for command execution
pub fn detect_shell() -> ShellConfig {
    if cfg!(windows) {
        if std::env::var("WSL_DISTRO_NAME").is_ok() {
            ShellConfig::new("bash", &["-c"])
        } else {
            ShellConfig::new("powershell", &["-Command"])
        }
    } else {
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string());
        ShellConfig::new(&shell, &["-c"])
    }
}
```

### 7.3 Terminal Capability Detection

```rust
// awakened-tui/src/capabilities.rs

pub struct TerminalCapabilities {
    pub true_color: bool,
    pub unicode: bool,
    pub hyperlinks: bool,
    pub kitty_graphics: bool,
    pub sixel: bool,
    pub width: u16,
    pub height: u16,
}

impl TerminalCapabilities {
    pub fn detect() -> Self {
        let term = std::env::var("TERM").unwrap_or_default();
        let colorterm = std::env::var("COLORTERM").unwrap_or_default();

        Self {
            true_color: colorterm.contains("truecolor") || colorterm.contains("24bit"),
            unicode: !term.contains("linux"), // Linux console has limited Unicode
            hyperlinks: !term.contains("dumb"),
            kitty_graphics: term.contains("xterm-kitty"),
            sixel: term.contains("sixel"),
            width: terminal_size::terminal_size()
                .map(|(w, _)| w.0)
                .unwrap_or(80),
            height: terminal_size::terminal_size()
                .map(|(_, h)| h.0)
                .unwrap_or(24),
        }
    }

    /// Degrade gracefully for limited terminals
    pub fn degrade(&self) -> DegradedConfig {
        DegradedConfig {
            use_unicode: self.unicode,
            use_color: self.true_color,
            use_borders: true, // Always supported
            use_graphics: self.kitty_graphics || self.sixel,
        }
    }
}
```

### 7.4 Graceful Degradation

```rust
// awakened-tui/src/degradation.rs

pub struct DegradedConfig {
    pub use_unicode: bool,
    pub use_color: bool,
    pub use_borders: bool,
    pub use_graphics: bool,
}

impl DegradedConfig {
    /// Border characters based on capability
    pub fn border_set(&self) -> ratatui::symbols::border::Set {
        if self.use_unicode {
            ratatui::symbols::border::DOUBLE
        } else {
            ratatui::symbols::border::PLAIN
        }
    }

    /// Fallback for true-color terminals
    pub fn theme(&self) -> Theme {
        if self.use_color {
            Theme::full()
        } else {
            Theme::monochrome()
        }
    }
}
```

---

## 8. Security Model

### 8.1 Plugin Sandboxing

```
┌─────────────────────────────────────────────┐
│              WASM Sandbox                    │
│                                             │
│  ┌───────────────────────────────────────┐  │
│  │  Fuel Limit (10M units)               │  │
│  │  Memory Limit (128MB)                 │  │
│  │  No syscalls                          │  │
│  │  No file access (direct)              │  │
│  │  No network access (direct)           │  │
│  └───────────────────────────────────────┘  │
│                                             │
│  Host Functions (policy-gated):             │
│  - awakened::log()                          │
│  - awakened::call_tool()                    │
│  - awakened::read_memory()                  │
│  - awakened::write_memory()                 │
│  - awakened::get_config()                   │
└─────────────────────────────────────────────┘
```

```rust
// awakened-plugins/src/sandbox.rs

pub struct SandboxConfig {
    pub max_fuel: u64,
    pub max_memory: usize,
    pub allowed_hosts: Vec<String>,
    pub max_wall_time: Duration,
}

impl SandboxConfig {
    pub fn restrictive() -> Self {
        Self {
            max_fuel: 10_000_000,
            max_memory: 128 * 1024 * 1024, // 128MB
            allowed_hosts: Vec::new(),
            max_wall_time: Duration::from_secs(30),
        }
    }

    pub fn permissive() -> Self {
        Self {
            max_fuel: u64::MAX,
            max_memory: 1024 * 1024 * 1024, // 1GB
            allowed_hosts: vec!["*".to_string()],
            max_wall_time: Duration::from_secs(300),
        }
    }
}
```

### 8.2 Tool Permission System

```rust
// awakened-tools/src/permissions.rs

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionSet {
    pub rules: Vec<PermissionRule>,
    pub default_policy: DefaultPolicy,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PermissionLevel {
    Read,      // File read, search
    Write,     // File write, edit
    Execute,   // Shell commands
    Network,   // HTTP requests, web search
    Dangerous, // rm -rf, sudo, etc.
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PermissionAction {
    Allow,
    Deny,
    Ask,       // Prompt user
    AllowOnce, // Allow for this session only
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionRule {
    pub tool: String,
    pub pattern: Option<String>, // e.g., "*.rs" for file tools
    pub action: PermissionAction,
}

impl PermissionSet {
    pub fn check(&self, call: &ToolCall, tool: &dyn Tool) -> Result<(), PermissionError> {
        let level = tool.permission_level();

        // Check for explicit deny
        for rule in &self.rules {
            if rule.tool == call.name {
                if let Some(ref pattern) = rule.pattern {
                    if self.matches_pattern(call, pattern) {
                        return match rule.action {
                            PermissionAction::Allow => Ok(()),
                            PermissionAction::Deny => Err(PermissionError::Denied),
                            PermissionAction::Ask => Err(PermissionError::NeedsApproval),
                            PermissionAction::AllowOnce => Ok(()),
                        };
                    }
                }
            }
        }

        // Default policy
        match self.default_policy {
            DefaultPolicy::Allow => Ok(()),
            DefaultPolicy::Deny => Err(PermissionError::Denied),
            DefaultPolicy::Ask => {
                if level == PermissionLevel::Read {
                    Ok(()) // Auto-allow reads
                } else {
                    Err(PermissionError::NeedsApproval)
                }
            }
        }
    }
}
```

### 8.3 Secret Handling

```rust
// awakened-config/src/secrets.rs

use zeroize::Zeroize;
use secrecy::{Secret, ExposeSecret};

/// Secure string that zeroizes on drop
pub struct ApiKey(Secret<String>);

impl ApiKey {
    pub fn from_env(var: &str) -> Option<Self> {
        std::env::var(var).ok().map(|s| Self(Secret::new(s)))
    }

    pub fn expose(&self) -> &str {
        self.0.expose_secret()
    }
}

/// Redact secrets from output
pub fn redact_secrets(output: &str) -> String {
    let patterns = [
        (Regex::new(r"sk-[a-zA-Z0-9]{40,}").unwrap(), "sk-***"),
        (Regex::new(r"ghp_[a-zA-Z0-9]{36,}").unwrap(), "ghp_***"),
        (Regex::new(r"-----BEGIN.*KEY-----").unwrap(), "***KEY***"),
    ];

    let mut result = output.to_string();
    for (pattern, replacement) in patterns {
        result = pattern.replace_all(&result, replacement).to_string();
    }
    result
}

/// Secret scanner for tool output
pub struct SecretScanner {
    patterns: Vec<Regex>,
}

impl SecretScanner {
    pub fn new() -> Self {
        Self {
            patterns: vec![
                // AWS keys
                Regex::new(r"AKIA[0-9A-Z]{16}").unwrap(),
                // Generic API keys
                Regex::new(r"(?i)api[_-]?key\s*[=:]\s*['\"][a-zA-Z0-9]{20,}['\"]").unwrap(),
                // Private keys
                Regex::new(r"-----BEGIN (RSA |EC |DSA )?PRIVATE KEY-----").unwrap(),
                // Passwords
                Regex::new(r"(?i)password\s*[=:]\s*['\"][^'\"]{8,}['\"]").unwrap(),
            ],
        }
    }

    pub fn scan(&self, text: &str) -> Vec<SecretMatch> {
        self.patterns.iter()
            .flat_map(|p| p.find_iter(text))
            .map(|m| SecretMatch {
                pattern: m.as_str().to_string(),
                start: m.start(),
                end: m.end(),
            })
            .collect()
    }
}
```

### 8.4 Security Checklist

| Area | Control | Implementation |
|------|---------|----------------|
| Plugin execution | WASM sandbox | wasmtime fuel + memory limits |
| Tool permissions | Rule-based | Allow/Deny/Ask per tool |
| Secret exposure | Pattern scanning | Regex-based redaction |
| Network access | Policy-gated | Plugin cannot directly access network |
| File access | Path validation | No traversal outside cwd |
| Shell commands | Allowlist | Configurable command allowlist |
| Session isolation | Per-session state | No cross-session data leakage |
| Config secrets | zeroize | API keys zeroed on drop |
| Plugin signatures | SHA-256 hash | Verify plugin integrity |
| Rate limiting | Token bucket | Per-session LLM call limits |

---

## Appendix A: Key Type Definitions

```rust
// awakened-protocol/src/types.rs

use uuid::Uuid;
use serde::{Deserialize, Serialize};

macro_rules! newtype_id {
    ($name:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub struct $name(Uuid);

        impl $name {
            pub fn new() -> Self {
                Self(Uuid::new_v4())
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "{}", self.0)
            }
        }

        impl std::str::FromStr for $name {
            type Err = uuid::Error;
            fn from_str(s: &str) -> Result<Self, Self::Err> {
                Ok(Self(Uuid::parse_str(s)?))
            }
        }
    };
}

newtype_id!(SessionId);
newtype_id!(RequestId);
newtype_id!(TurnId);
newtype_id!(AgentId);
newtype_id!(SkillId);
newtype_id!(PluginId);
newtype_id!(MemoryId);
newtype_id!(ToolId);
newtype_id!(ConnectionId);
newtype_id!(RuleId);
```

---

## Appendix B: Error Handling Strategy

```rust
// awakened-core/src/errors.rs

use thiserror::Error;

#[derive(Error, Debug)]
pub enum AwakenedError {
    #[error("Agent error: {0}")]
    Agent(#[from] AgentError),

    #[error("Tool error: {0}")]
    Tool(#[from] ToolError),

    #[error("Session error: {0}")]
    Session(#[from] SessionError),

    #[error("Skill error: {0}")]
    Skill(#[from] SkillError),

    #[error("Plugin error: {0}")]
    Plugin(#[from] PluginError),

    #[error("Memory error: {0}")]
    Memory(#[from] MemoryError),

    #[error("Config error: {0}")]
    Config(#[from] ConfigError),

    #[error("Protocol error: {0}")]
    Protocol(#[from] ProtocolError),

    #[error("LLM provider error: {0}")]
    Llm(#[from] LlmError),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

/// All errors are convertible to protocol error codes
impl From<AwakenedError> for ErrorCode {
    fn from(err: AwakenedError) -> Self {
        match err {
            AwakenedError::Tool(ToolError::NotFound(_)) => ErrorCode::ToolNotFound,
            AwakenedError::Tool(ToolError::PermissionDenied) => ErrorCode::ToolPermissionDenied,
            AwakenedError::Tool(ToolError::Timeout) => ErrorCode::ToolTimeout,
            AwakenedError::Session(SessionError::NotFound) => ErrorCode::SessionNotFound,
            AwakenedError::Plugin(PluginError::PolicyViolation) => ErrorCode::PluginPolicyViolation,
            _ => ErrorCode::InternalError,
        }
    }
}
```

---

## Appendix C: Build Configuration

```toml
# Cargo.toml (root)

[profile.release]
lto = "fat"
codegen-units = 1
opt-level = "z"
strip = true
panic = "abort"

[profile.release-small]
inherits = "release"
opt-level = "z"
lto = "fat"
codegen-units = 1
strip = true

[profile.dev]
opt-level = 1
debug = true

# Feature flags per crate
[workspace.dependencies.awakened-tui]
path = "awakened-tui"
features = ["crossterm"]

[workspace.dependencies.awakened-memory]
path = "awakened-memory"
features = ["onnx"]  # Can disable for minimal builds

[workspace.dependencies.awakened-plugins]
path = "awakened-plugins"
features = ["wasmtime"]  # Can disable for no-plugin builds
```

---

## Appendix D: Testing Strategy

```
awakened/
├── tests/
│   ├── integration/
│   │   ├── agent_loop.rs        # Full turn cycle
│   │   ├── tool_execution.rs    # Tool dispatch pipeline
│   │   ├── session_lifecycle.rs # Create, persist, restore
│   │   └── plugin_sandbox.rs    # WASM isolation
│   └── e2e/
│       ├── cli.rs               # CLI argument parsing
│       └── tui.rs               # TUI rendering (headless)
└── each-crate/
    └── tests/                   # Unit tests per crate
```

```rust
// Example: Integration test for agent loop

#[tokio::test]
async fn test_full_turn_cycle() {
    let config = TestConfig::minimal();
    let mut runtime = AgentRuntime::new(&config).await;

    let input = UserInput {
        text: "What files are in the current directory?".to_string(),
        context: ChatContext::default(),
    };

    let result = runtime.run_turn(input).await.unwrap();

    assert!(!result.response.is_empty());
    assert!(result.tool_results.iter().any(|r| r.name == "bash"));
}
```

---

*Document Version: 0.1.0*  
*Last Updated: 2026-05-15*  
*Author: Senior Rust Systems Architect*
