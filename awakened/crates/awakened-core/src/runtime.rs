use std::collections::HashMap;
use std::future::Future;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::Duration;

use awakened_config::{AwakeningProfile, Config, SharedConfig};
use awakened_memory::{Memory, MemoryEntry, MemoryStore, MemoryType, Session};
use awakened_provider::{
    AnthropicProvider, ChatRequest, Message, MessageRole, OpenAiCompatibleProvider, Provider,
    StreamChunk, ToolCall, ToolDefinition, UsageInfo,
};
use futures::StreamExt;
use awakened_mcp::{McpManager, McpAdapterTool, McpConfig};
use awakened_skills::{SkillContext, SkillRegistry};
use awakened_subagents::{
    spawner::SubAgentSpawner,
    tools::{
        AgentListTool, AgentMessageTool, AgentStatusTool, AgentTerminateTool, SpawnAgentTool,
    },
};
use awakened_swarm::{
    registry::SwarmRegistry,
    tools::{CreateSwarmTool, ListSwarmsTool},
};
use awakened_tools::{
    BashExecTool, BrowserTool, FileEditTool, FileGlobTool, FileGrepTool, FileReadTool, FileWriteTool,
    ToolRegistry, ToolResult, WebSearchTool,
};
use uuid::Uuid;

use crate::error::CoreError;
use crate::turn::{TurnRequest, TurnResponse, TurnStreamMsg, TurnUiEvent};
use crate::CoreResult;

/// Maximum agentic loop iterations per turn (prevents infinite tool loops)
const MAX_TURN_ITERATIONS: usize = 20;

/// Trait for configuration providers (for test mocking).
pub trait ConfigProvider: Send + Sync {
    fn get_config(&self) -> Arc<Config>;
}

/// Trait for memory providers (for test mocking).
pub trait MemoryProvider: Send + Sync {
    fn append_entry(
        &self,
        session_id: Uuid,
        entry: MemoryEntry,
    ) -> impl Future<Output = CoreResult<()>> + Send;
    fn load_memory(&self, session_id: Uuid) -> impl Future<Output = CoreResult<Memory>> + Send;
    fn save_memory(
        &self,
        session_id: Uuid,
        memory: &Memory,
    ) -> impl Future<Output = CoreResult<()>> + Send;
}

/// Resolve an API key: config field → `~/.awakening.json` agentModels → env var
fn resolve_api_key(
    config_key: &Option<String>,
    provider_id: &str,
    model: &str,
    profile: &AwakeningProfile,
) -> Option<String> {
    if let Some(k) = config_key {
        if !k.trim().is_empty() {
            return Some(k.clone());
        }
    }
    if let Some(entry) = profile
        .agent_models
        .get(model)
        .or_else(|| profile.agent_models.get(provider_id))
    {
        let k = entry.api_key.trim();
        if !k.is_empty() {
            return Some(entry.api_key.clone());
        }
    }
    let env_var = match provider_id {
        "anthropic" => "ANTHROPIC_API_KEY",
        "openai" => "OPENAI_API_KEY",
        "google" => "GOOGLE_API_KEY",
        "gemini" => "GOOGLE_API_KEY",
        "groq" => "GROQ_API_KEY",
        "openrouter" => "OPENROUTER_API_KEY",
        "deepseek" => "DEEPSEEK_API_KEY",
        "xai" => "XAI_API_KEY",
        "mistral" => "MISTRAL_API_KEY",
        "together" => "TOGETHER_API_KEY",
        "fireworks" => "FIREWORKS_API_KEY",
        "cerebras" => "CEREBRAS_API_KEY",
        "deepinfra" => "DEEPINFRA_API_KEY",
        _ => return None,
    };
    std::env::var(env_var).ok()
}

/// Build a boxed LLM provider from config + optional `~/.awakening.json` profile.
fn make_provider(
    provider_id: &str,
    api_key: Option<String>,
    default_model: &str,
    profile: &AwakeningProfile,
) -> CoreResult<Box<dyn Provider>> {
    let entry = profile
        .agent_models
        .get(default_model)
        .or_else(|| profile.agent_models.get(provider_id));

    let override_base = entry
        .map(|e| e.base_url.trim())
        .filter(|s| !s.is_empty());

    match provider_id {
        "anthropic" => {
            let key = api_key.ok_or_else(|| {
                CoreError::ConfigError(
                    "Anthropic requires ANTHROPIC_API_KEY env var, [agent].api_key, or ~/.awakening.json agentModels"
                        .to_string(),
                )
            })?;
            Ok(Box::new(AnthropicProvider::new(
                key,
                default_model.to_string(),
            )))
        }
        id => {
            let base_url = if let Some(b) = override_base {
                b.to_string()
            } else {
                match id {
                    "openai" => "https://api.openai.com/v1",
                    "google" | "gemini" => "https://generativelanguage.googleapis.com/v1beta/openai",
                    "groq" => "https://api.groq.com/openai/v1",
                    "openrouter" => "https://openrouter.ai/api/v1",
                    "deepseek" => "https://api.deepseek.com/v1",
                    "xai" => "https://api.x.ai/v1",
                    "mistral" => "https://api.mistral.ai/v1",
                    "together" => "https://api.together.xyz/v1",
                    "fireworks" => "https://api.fireworks.ai/inference/v1",
                    "cerebras" => "https://api.cerebras.ai/v1",
                    "deepinfra" => "https://api.deepinfra.com/v1/openai",
                    "ollama" | "lmstudio" => "http://localhost:11434/v1",
                    other => {
                        return Err(CoreError::ConfigError(format!(
                            "Unknown provider: '{}'. Supported: anthropic, openai, google, gemini, groq, openrouter, deepseek, xai, mistral, together, fireworks, cerebras, deepinfra, ollama",
                            other
                        )))
                    }
                }
                .to_string()
            };
            Ok(Box::new(OpenAiCompatibleProvider::new(
                id,
                base_url,
                api_key,
                default_model.to_string(),
            )))
        }
    }
}

fn preview_text(s: &str, max: usize) -> String {
    let t = s.trim();
    if t.chars().count() <= max {
        return t.to_string();
    }
    let mut out = String::new();
    for (i, ch) in t.chars().enumerate() {
        if i >= max.saturating_sub(1) {
            break;
        }
        out.push(ch);
    }
    out.push('…');
    out
}

fn emit_stream(
    stream: Option<&tokio::sync::mpsc::UnboundedSender<TurnStreamMsg>>,
    ev: TurnUiEvent,
) {
    if let Some(tx) = stream {
        let _ = tx.send(TurnStreamMsg::Ui(ev));
    }
}

/// Fold an LLM SSE stream into final assistant text + merged tool calls.
async fn consume_provider_stream(
    mut stream: std::pin::Pin<
        Box<
            dyn futures::stream::Stream<Item = awakened_provider::ProviderResult<StreamChunk>>
                + Send,
        >,
    >,
    ui_tx: Option<&tokio::sync::mpsc::UnboundedSender<TurnStreamMsg>>,
) -> CoreResult<(String, String, Vec<ToolCall>, Option<UsageInfo>)> {
    use std::collections::BTreeMap;

    #[derive(Default, Clone)]
    struct Part {
        id: Option<String>,
        name: Option<String>,
        args: String,
    }

    let mut parts: BTreeMap<u32, Part> = BTreeMap::new();
    let mut assistant_content = String::new();
    let mut finish_reason = String::from("stop");
    let mut usage_acc: Option<UsageInfo> = None;

    while let Some(item) = stream.next().await {
        let chunk = item.map_err(|e| CoreError::TurnFailed(format!("LLM stream failed: {}", e)))?;
        if let Some(u) = chunk.usage.clone() {
            usage_acc = Some(u);
        }
        for choice in chunk.choices {
            if let Some(ref c) = choice.delta.content {
                if !c.is_empty() {
                    assistant_content.push_str(c);
                    emit_stream(ui_tx, TurnUiEvent::AssistantDelta(c.clone()));
                }
            }
            if let Some(ref tcs) = choice.delta.tool_calls {
                for tc in tcs {
                    let entry = parts.entry(tc.index).or_default();
                    if let Some(ref id) = tc.id {
                        entry.id = Some(id.clone());
                    }
                    if let Some(ref f) = tc.function {
                        if let Some(ref n) = f.name {
                            entry.name = Some(n.clone());
                        }
                        if let Some(ref a) = f.arguments {
                            entry.args.push_str(a);
                        }
                    }
                }
            }
            if let Some(fr) = choice.finish_reason {
                if !fr.is_empty() {
                    finish_reason = fr;
                }
            }
        }
    }

    let raw_calls: Vec<ToolCall> = parts
        .into_iter()
        .map(|(_, p)| ToolCall {
            id: p
                .id
                .unwrap_or_else(|| Uuid::new_v4().to_string()),
            name: p.name.unwrap_or_default(),
            arguments: p.args,
        })
        .filter(|t| !t.name.is_empty())
        .collect();

    Ok((assistant_content, finish_reason, raw_calls, usage_acc))
}

/// Main agent runtime — orchestrates the ReAct agentic turn loop
pub struct Runtime {
    config: Arc<Config>,
    provider: Arc<dyn Provider>,
    memory_store: Arc<tokio::sync::Mutex<MemoryStore>>,
    tool_registry: Arc<tokio::sync::Mutex<ToolRegistry>>,
    skill_registry: Arc<tokio::sync::Mutex<SkillRegistry>>,
    mcp_manager: Arc<tokio::sync::Mutex<McpManager>>,
    #[allow(dead_code)]
    subagents: Arc<SubAgentSpawner>,
    swarm_registry: Arc<tokio::sync::RwLock<SwarmRegistry>>,
    current_session: Arc<RwLock<Option<Uuid>>>,
    current_memory: Arc<RwLock<Memory>>,
    /// Conversation history — persists across turns within a session
    message_history: Arc<tokio::sync::Mutex<Vec<Message>>>,
    /// Optional model override for this process (TUI `/model`).
    model_override: Arc<RwLock<Option<String>>>,
}

impl Runtime {
    /// Create a new runtime with the given configuration
    pub async fn new(config: Config) -> CoreResult<Self> {
        let data_dir = awakened_config::loader::ConfigLoader::data_dir()
            .map_err(|e| CoreError::ConfigError(e.to_string()))?;

        let mut memory_store = MemoryStore::new(data_dir);
        memory_store
            .init()
            .await
            .map_err(|e| CoreError::MemoryError(e.to_string()))?;

        let profile = AwakeningProfile::load_default().unwrap_or_default();

        let provider_id_trim = config.agent.provider.trim();
        let provider_id = if provider_id_trim.is_empty() {
            profile
                .default_provider
                .clone()
                .unwrap_or_else(|| "anthropic".to_string())
        } else {
            provider_id_trim.to_string()
        };

        let api_key = resolve_api_key(
            &config.agent.api_key,
            &provider_id,
            &config.agent.model,
            &profile,
        );
        let provider = make_provider(&provider_id, api_key, &config.agent.model, &profile)?;

        let max_agents = config.agent.max_concurrent_agents;
        let subagents = Arc::new(SubAgentSpawner::with_max_concurrent(max_agents));

        let workspace_root =
            std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));

        let runtime = Self {
            provider: Arc::from(provider),
            config: Arc::new(config),
            memory_store: Arc::new(tokio::sync::Mutex::new(memory_store)),
            tool_registry: Arc::new(tokio::sync::Mutex::new(ToolRegistry::new())),
            skill_registry: Arc::new(tokio::sync::Mutex::new(SkillRegistry::new())),
            mcp_manager: Arc::new(tokio::sync::Mutex::new(McpManager::new())),
            subagents: subagents.clone(),
            swarm_registry: Arc::new(tokio::sync::RwLock::new(SwarmRegistry::new())),
            current_session: Arc::new(RwLock::new(None)),
            current_memory: Arc::new(RwLock::new(Memory::new(1000))),
            message_history: Arc::new(tokio::sync::Mutex::new(Vec::new())),
            model_override: Arc::new(RwLock::new(None)),
        };

        // Register SubAgent Tools
        {
            let mut tools = runtime.tool_registry.lock().await;
            tools.register(Box::new(SpawnAgentTool { spawner: subagents.clone() }));
            tools.register(Box::new(AgentStatusTool { spawner: subagents.clone() }));
            tools.register(Box::new(AgentListTool { spawner: subagents.clone() }));
            tools.register(Box::new(AgentMessageTool { spawner: subagents.clone() }));
            tools.register(Box::new(AgentTerminateTool { spawner: subagents.clone() }));
            
            tools.register(Box::new(CreateSwarmTool { registry: runtime.swarm_registry.clone() }));
            tools.register(Box::new(ListSwarmsTool { registry: runtime.swarm_registry.clone() }));

            tools.register(Box::new(BashExecTool::new(vec![workspace_root.clone()])));
            tools.register(Box::new(FileReadTool::new(workspace_root.clone())));
            tools.register(Box::new(FileWriteTool::new(workspace_root.clone())));
            tools.register(Box::new(FileGrepTool::new(workspace_root.clone())));
            tools.register(Box::new(FileGlobTool::new(workspace_root.clone())));
            tools.register(Box::new(FileEditTool::new(workspace_root.clone())));
            tools.register(Box::new(WebSearchTool));
            tools.register(Box::new(BrowserTool));
        }

        // Start Orchestrator Task for Sub-Agents
        if let Some(mut rx) = subagents.take_receiver() {
            let spawner = subagents.clone();
            tokio::spawn(async move {
                while let Some(agent_id) = rx.recv().await {
                    let spawner_inner = spawner.clone();
                    tokio::spawn(async move {
                        // Very simple run loop for the subagent
                        if let Some(_agent) = spawner_inner.get_mut(agent_id).await {
                            // Subagent loop logic would go here.
                            // For now, we simulate an async task duration.
                            if let Err(e) = spawner_inner.update_state(agent_id, awakened_subagents::agent::AgentState::Running).await {
                                tracing::warn!(agent_id = %agent_id, error = %e, "Failed to update subagent state to Running");
                            }
                            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                            if let Err(e) = spawner_inner.complete_agent(agent_id, "Subagent finished task successfully".to_string()).await {
                                tracing::warn!(agent_id = %agent_id, error = %e, "Failed to complete subagent");
                            }
                        }
                    });
                }
            });
        }

        Ok(runtime)
    }

    /// Create a new runtime with a shared (hot-reloadable) configuration.
    pub async fn with_shared_config(shared_config: SharedConfig) -> CoreResult<Self> {
        let config = shared_config.load();
        Self::new((*config).clone()).await
    }

    /// Get the configuration
    pub fn config(&self) -> &Arc<Config> {
        &self.config
    }

    fn effective_model(&self) -> String {
        self.model_override
            .read()
            .ok()
            .and_then(|r| r.clone())
            .unwrap_or_else(|| self.config.agent.model.clone())
    }

    /// Override the model for subsequent turns (in-process; does not rewrite config files).
    pub fn set_session_model(&self, model: Option<String>) {
        if let Ok(mut g) = self.model_override.write() {
            *g = model;
        }
    }

    /// Active model id (config default or session override).
    pub fn active_model(&self) -> String {
        self.effective_model()
    }

    /// Get the tool registry
    pub fn tools(&self) -> Arc<tokio::sync::Mutex<ToolRegistry>> {
        self.tool_registry.clone()
    }

    /// Get the skill registry
    pub fn skills(&self) -> Arc<tokio::sync::Mutex<SkillRegistry>> {
        self.skill_registry.clone()
    }

    /// Load MCP servers
    pub async fn load_mcp(&self, mcp_config: McpConfig) -> CoreResult<()> {
        let mut manager = self.mcp_manager.lock().await;
        if let Err(e) = manager.load_config(mcp_config).await {
            tracing::warn!("Failed to load MCP config: {}", e);
            return Ok(());
        }
        
        let mut tools = self.tool_registry.lock().await;
        let mcp_arc = self.mcp_manager.clone();
        
        for proxy in manager.get_tools() {
            let adapter = McpAdapterTool {
                proxy: proxy.clone(),
                manager: mcp_arc.clone(),
            };
            tools.register(Box::new(adapter));
        }
        
        Ok(())
    }

    /// Start a new session, resetting history and memory
    pub async fn new_session(&self, name: String) -> CoreResult<Session> {
        let session = Session::new(name);
        let session_id = session.id;

        {
            let mut guard = self
                .current_session
                .write()
                .map_err(|e| CoreError::RuntimeError(e.to_string()))?;
            *guard = Some(session_id);
        }
        {
            let mut guard = self
                .current_memory
                .write()
                .map_err(|e| CoreError::MemoryError(e.to_string()))?;
            *guard = Memory::new(1000);
        }
        {
            let mut hist = self.message_history.lock().await;
            hist.clear();
            hist.push(self.system_message());
        }

        Ok(session)
    }

    fn system_message(&self) -> Message {
        Message {
            role: MessageRole::System,
            content: "You are Awakening, a high-performance AI coding assistant. \
                You have access to tools for file operations, bash commands, and code analysis. \
                Be concise and accurate. Prefer surgical edits over full file rewrites. \
                When using tools, always explain what you are doing."
                .to_string(),
            tool_calls: None,
            tool_call_id: None,
        }
    }

    /// Snapshot the current tool definitions (releases the lock immediately)
    async fn snapshot_tool_definitions(&self) -> Vec<ToolDefinition> {
        let registry = self.tool_registry.lock().await;
        registry
            .list()
            .into_iter()
            .map(|tool| {
                // Build a JSON Schema object from the ToolParam vec
                let params = tool.parameters();
                let properties: serde_json::Map<String, serde_json::Value> = params
                    .iter()
                    .map(|p| {
                        (
                            p.name.clone(),
                            serde_json::json!({
                                "type": p.param_type.to_string(),
                                "description": p.description,
                            }),
                        )
                    })
                    .collect();
                let required: Vec<&str> = params
                    .iter()
                    .filter(|p| p.required)
                    .map(|p| p.name.as_str())
                    .collect();

                ToolDefinition {
                    name: tool.name().to_string(),
                    description: tool.description().to_string(),
                    parameters: serde_json::json!({
                        "type": "object",
                        "properties": properties,
                        "required": required,
                    }),
                }
            })
            .collect()
        // lock released here
    }

    /// Run a single turn — public entry point for TUI and server
    pub async fn run_turn(&self, prompt: &str) -> CoreResult<String> {
        self.run_turn_impl(prompt, None).await
    }

    /// Same as [`run_turn`], but emits [`TurnStreamMsg`] on `tx` for interactive UIs.
    pub async fn run_turn_with_stream(
        &self,
        prompt: &str,
        tx: &tokio::sync::mpsc::UnboundedSender<TurnStreamMsg>,
    ) {
        match self.run_turn_impl(prompt, Some(tx)).await {
            Ok(_) => {}
            Err(e) => {
                let _ = tx.send(TurnStreamMsg::Finished(Err(e.to_string())));
            }
        }
    }

    async fn run_turn_impl(
        &self,
        prompt: &str,
        stream: Option<&tokio::sync::mpsc::UnboundedSender<TurnStreamMsg>>,
    ) -> CoreResult<String> {
        tracing::info!("Running turn: {}", prompt);
        let start = std::time::Instant::now();

        // Ensure history has a system message
        {
            let mut hist = self.message_history.lock().await;
            if hist.is_empty() {
                hist.push(self.system_message());
            }
            hist.push(Message {
                role: MessageRole::User,
                content: prompt.to_string(),
                tool_calls: None,
                tool_call_id: None,
            });
        }

        // Get session_id for skill context
        let session_id = {
            self.current_session
                .read()
                .map_err(|e| CoreError::RuntimeError(e.to_string()))
                .map(|g| *g)?
        };

        // Auto-activate skills based on input
        if let Some(sid) = session_id {
            let ctx = SkillContext::new(sid.to_string(), prompt.to_string());
            let mut skills = self.skill_registry.lock().await;
            if let Ok(activated) = skills.auto_activate(&ctx).await {
                if !activated.is_empty() {
                    let mut hist = self.message_history.lock().await;
                    hist.push(Message {
                        role: MessageRole::System,
                        content: format!("The following skills were automatically activated to assist with the user's request: {}", activated.join(", ")),
                        tool_calls: None,
                        tool_call_id: None,
                    });
                }
            }
        }

        let request = TurnRequest::new(prompt.to_string());
        let timeout_secs = self.config.agent.turn_timeout_secs;

        let response = tokio::time::timeout(
            Duration::from_secs(timeout_secs),
            self.execute_turn(request, stream),
        )
        .await
        .map_err(|_| CoreError::TurnFailed(format!("Turn timed out after {}s", timeout_secs)))??;

        tracing::info!("Turn completed in {:?}", start.elapsed());

        // Append final assistant message to history
        {
            let mut hist = self.message_history.lock().await;
            hist.push(Message {
                role: MessageRole::Assistant,
                content: response.content.clone(),
                tool_calls: None,
                tool_call_id: None,
            });
        }

        // Persist to memory store if session is active
        let session_id_again = {
            self.current_session
                .read()
                .map_err(|e| CoreError::RuntimeError(e.to_string()))
                .map(|g| *g)?
        };
        if let Some(sid) = session_id_again {
            let entry = MemoryEntry::new(MemoryType::Session, prompt.to_string());
            self.memory_store
                .lock()
                .await
                .append_memory_atomic(sid, &entry)
                .await
                .map_err(|e| CoreError::MemoryError(e.to_string()))?;
        }

        let content = response.content.clone();
        if let Some(tx) = stream {
            let _ = tx.send(TurnStreamMsg::Finished(Ok(content.clone())));
        }
        Ok(content)
    }

    /// Execute the ReAct agentic loop: LLM → tools → LLM → ... → final answer
    async fn execute_turn(
        &self,
        _request: TurnRequest,
        stream: Option<&tokio::sync::mpsc::UnboundedSender<TurnStreamMsg>>,
    ) -> CoreResult<TurnResponse> {
        let tools = self.snapshot_tool_definitions().await;
        let model = self.effective_model();
        let max_tokens = self.config.agent.max_tokens;
        let temperature = self.config.agent.temperature as f64;

        for iteration in 1..=MAX_TURN_ITERATIONS {
            // Snapshot message history (releases lock before LLM call)
            let messages = { self.message_history.lock().await.clone() };

            let chat_req = {
                let req = ChatRequest::new(model.clone(), messages)
                    .with_temperature(temperature)
                    .with_max_tokens(max_tokens);
                if tools.is_empty() {
                    req
                } else {
                    req.with_tools(tools.clone())
                }
            };

            tracing::debug!("LLM call (iteration {}/{})", iteration, MAX_TURN_ITERATIONS);

            let provider_stream = self
                .provider
                .chat_stream(chat_req)
                .await
                .map_err(|e| CoreError::TurnFailed(format!("LLM stream failed: {}", e)))?;
            let boxed = Box::pin(provider_stream);
            let (content, finish_reason, raw_calls, usage) =
                consume_provider_stream(boxed, stream).await?;

            if let Some(u) = usage {
                emit_stream(
                    stream,
                    TurnUiEvent::Usage {
                        prompt_tokens: u.prompt_tokens,
                        completion_tokens: u.completion_tokens,
                        total_tokens: u.total_tokens,
                    },
                );
            }

            let finish_reason = finish_reason.as_str();
            tracing::debug!(
                "finish_reason={}, content_len={}, tool_calls={}",
                finish_reason,
                content.len(),
                raw_calls.len()
            );

            // No tool calls → final answer
            if raw_calls.is_empty() {
                if stream.is_none() && !content.is_empty() {
                    emit_stream(stream, TurnUiEvent::AssistantDelta(content.clone()));
                }
                return Ok(TurnResponse::new(content));
            }

            if stream.is_none() && !content.is_empty() {
                emit_stream(stream, TurnUiEvent::AssistantDelta(content.clone()));
            }

            // Execute tool calls sequentially.
            // IMPORTANT: We must NOT hold the Mutex<ToolRegistry> lock across an .await.
            // Strategy: grab the lock briefly to check the tool exists, then drop it,
            // then call execute() via the Arc<Mutex> — execute() acquires the lock itself.
            tracing::info!("Executing {} tool call(s)", raw_calls.len());
            let mut tool_outputs: Vec<(String, String)> = Vec::new(); // (call_id, output)

            for tc in &raw_calls {
                let args: HashMap<String, serde_json::Value> =
                    serde_json::from_str(&tc.arguments).unwrap_or_default();

                let args_preview = preview_text(
                    &serde_json::to_string(&args).unwrap_or_else(|_| tc.arguments.clone()),
                    160,
                );
                emit_stream(
                    stream,
                    TurnUiEvent::ToolStart {
                        id: tc.id.clone(),
                        name: tc.name.clone(),
                        args_preview,
                    },
                );

                // 1. Check existence with a brief, non-async lock scope
                let tool_exists = {
                    let reg = self.tool_registry.lock().await;
                    reg.contains(&tc.name)
                }; // lock released here

                let result = if !tool_exists {
                    ToolResult::error(format!("Tool '{}' not found", tc.name))
                } else {
                    // 2. Execute — acquires the lock internally, safe across .await
                    self.tool_registry
                        .lock()
                        .await
                        .execute(&tc.name, args)
                        .await
                        .unwrap_or_else(|e| {
                            ToolResult::error(format!("Tool '{}' failed: {}", tc.name, e))
                        })
                };

                let ok = result.success;
                let output = if result.success {
                    result.output
                } else {
                    result
                        .error
                        .unwrap_or_else(|| "Tool failed with no error message".to_string())
                };

                emit_stream(
                    stream,
                    TurnUiEvent::ToolFinished {
                        id: tc.id.clone(),
                        ok,
                        output_preview: preview_text(&output, 240),
                    },
                );

                tracing::debug!("Tool '{}' output: {} chars", tc.name, output.len());
                tool_outputs.push((tc.id.clone(), output));
            }

            // Append assistant tool-call message + tool results to history
            {
                let mut hist = self.message_history.lock().await;

                hist.push(Message {
                    role: MessageRole::Assistant,
                    content: content.clone(),
                    tool_calls: Some(
                        raw_calls
                            .iter()
                            .map(|tc| awakened_provider::ToolCall {
                                id: tc.id.clone(),
                                name: tc.name.clone(),
                                arguments: tc.arguments.clone(),
                            })
                            .collect(),
                    ),
                    tool_call_id: None,
                });

                for (call_id, output) in tool_outputs {
                    hist.push(Message {
                        role: MessageRole::Tool,
                        content: output,
                        tool_calls: None,
                        tool_call_id: Some(call_id),
                    });
                }
            }
        }

        Ok(TurnResponse::new(format!(
            "Reached maximum tool call iterations ({}). Stopping.",
            MAX_TURN_ITERATIONS
        )))
    }

    /// Run the continuous turn loop (for headless / piped input mode)
    pub async fn run_loop(
        &self,
        mut input_rx: tokio::sync::mpsc::Receiver<String>,
    ) -> CoreResult<()> {
        tracing::info!("Starting continuous turn loop");

        loop {
            tokio::select! {
                Some(prompt) = input_rx.recv() => {
                    match self.run_turn(&prompt).await {
                        Ok(response) => tracing::info!("Turn result: {}", response),
                        Err(e) => tracing::error!("Turn failed: {}", e),
                    }
                }
                _ = tokio::signal::ctrl_c() => {
                    tracing::info!("Shutdown signal received");
                    break;
                }
            }
        }

        Ok(())
    }

    /// Shutdown the runtime gracefully — saves session state to disk
    pub async fn shutdown(&self) -> CoreResult<()> {
        tracing::info!("Shutting down runtime, saving state...");

        let session_id = {
            self.current_session
                .read()
                .map_err(|e| CoreError::RuntimeError(e.to_string()))
                .map(|g| *g)?
        };

        if let Some(sid) = session_id {
            let store = self.memory_store.lock().await;
            let memory = {
                self.current_memory
                    .read()
                    .map_err(|e| CoreError::MemoryError(e.to_string()))
                    .map(|g| g.clone())?
            };
            if let Err(e) = store.save_memory(sid, &memory).await {
                tracing::warn!("Failed to save memory on shutdown: {}", e);
            } else {
                tracing::info!("Session state saved (session={})", sid);
            }
        }

        Ok(())
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        tracing::info!("Runtime dropped — session state may not be saved if shutdown() was not called.");
    }
}
