use std::future::Future;
use std::sync::{Arc, RwLock};
use std::time::Duration;

use awakened_config::{Config, SharedConfig};
use awakened_memory::{Memory, MemoryEntry, MemoryStore, MemoryType, Session};
use awakened_tools::ToolRegistry;
use uuid::Uuid;

use crate::error::CoreError;
use crate::turn::{TurnRequest, TurnResponse};
use crate::CoreResult;

/// Trait for configuration providers.
/// TODO: Wire up Runtime to accept Arc<dyn ConfigProvider> instead of concrete Config.
/// This would allow hot-reload via SharedConfig and test mocking.
pub trait ConfigProvider: Send + Sync {
    fn get_config(&self) -> Arc<Config>;
}

/// Trait for memory providers.
/// TODO: Wire up Runtime to accept Arc<dyn MemoryProvider> instead of concrete MemoryStore.
/// This would allow swapping storage backends and test mocking.
pub trait MemoryProvider: Send + Sync {
    fn append_entry(&self, session_id: Uuid, entry: MemoryEntry) -> impl Future<Output = CoreResult<()>> + Send;
    fn load_memory(&self, session_id: Uuid) -> impl Future<Output = CoreResult<Memory>> + Send;
    fn save_memory(&self, session_id: Uuid, memory: &Memory) -> impl Future<Output = CoreResult<()>> + Send;
}

/// Main agent runtime - orchestrates the turn loop
pub struct Runtime {
    config: Arc<Config>,
    memory_store: Arc<tokio::sync::Mutex<MemoryStore>>,
    tool_registry: Arc<tokio::sync::Mutex<ToolRegistry>>,
    current_session: Arc<RwLock<Option<Uuid>>>,
    current_memory: Arc<RwLock<Memory>>,
}

impl Runtime {
    /// Create a new runtime with the given configuration
    pub async fn new(config: Config) -> CoreResult<Self> {
        let data_dir = awakened_config::loader::ConfigLoader::data_dir()
            .map_err(|e| CoreError::ConfigError(e.to_string()))?;

        let mut memory_store = MemoryStore::new(data_dir);
        memory_store.init().await.map_err(|e| CoreError::MemoryError(e.to_string()))?;

        let config = Arc::new(config);

        Ok(Self {
            config,
            memory_store: Arc::new(tokio::sync::Mutex::new(memory_store)),
            tool_registry: Arc::new(tokio::sync::Mutex::new(ToolRegistry::new())),
            current_session: Arc::new(RwLock::new(None)),
            current_memory: Arc::new(RwLock::new(Memory::new(1000))),
        })
    }

    /// Create a new runtime with a shared (hot-reloadable) configuration.
    /// Uses `shared_config.load()` to get the current config snapshot.
    pub async fn with_shared_config(shared_config: SharedConfig) -> CoreResult<Self> {
        let config = shared_config.load();
        let data_dir = awakened_config::loader::ConfigLoader::data_dir()
            .map_err(|e| CoreError::ConfigError(e.to_string()))?;

        let mut memory_store = MemoryStore::new(data_dir);
        memory_store.init().await.map_err(|e| CoreError::MemoryError(e.to_string()))?;

        Ok(Self {
            config,
            memory_store: Arc::new(tokio::sync::Mutex::new(memory_store)),
            tool_registry: Arc::new(tokio::sync::Mutex::new(ToolRegistry::new())),
            current_session: Arc::new(RwLock::new(None)),
            current_memory: Arc::new(RwLock::new(Memory::new(1000))),
        })
    }

    /// Get the configuration
    pub fn config(&self) -> &Arc<Config> {
        &self.config
    }

    /// Get the tool registry
    pub fn tools(&self) -> Arc<tokio::sync::Mutex<ToolRegistry>> {
        self.tool_registry.clone()
    }

    /// Start a new session
    pub async fn new_session(&self, name: String) -> CoreResult<Session> {
        let session = Session::new(name);
        let session_id = session.id;

        {
            let mut guard = self.current_session.write().map_err(|e| CoreError::RuntimeError(e.to_string()))?;
            *guard = Some(session_id);
        }
        {
            let mut guard = self.current_memory.write().map_err(|e| CoreError::MemoryError(e.to_string()))?;
            *guard = Memory::new(1000);
        }

        Ok(session)
    }

    /// Run a single turn
    pub async fn run_turn(&self, prompt: &str) -> CoreResult<String> {
        tracing::info!("Running turn with prompt: {}", prompt);

        let start = std::time::Instant::now();

        // Build the turn request
        let request = TurnRequest::new(prompt.to_string());

        // Execute the turn with timeout
        let timeout_secs = self.config.agent.turn_timeout_secs;
        let response = tokio::time::timeout(
            Duration::from_secs(timeout_secs),
            self.execute_turn(request),
        )
        .await
        .map_err(|_| CoreError::TurnFailed(format!("Turn timed out after {}s", timeout_secs)))??;

        let elapsed = start.elapsed();
        tracing::info!("Turn completed in {:?}", elapsed);

        // Extract session_id before any await (guard must not cross await boundary)
        let session_id = {
            let guard = self.current_session.read().map_err(|e| CoreError::RuntimeError(e.to_string()))?;
            *guard
        };

        // Store in memory
        if let Some(session_id) = session_id {
            let entry = MemoryEntry::new(MemoryType::Session, prompt.to_string());
            self.memory_store
                .lock()
                .await
                .append_memory_atomic(session_id, &entry)
                .await
                .map_err(|e| CoreError::MemoryError(e.to_string()))?;
        }

        Ok(response.content)
    }

    /// Execute the turn through the agent loop
    async fn execute_turn(&self, request: TurnRequest) -> CoreResult<TurnResponse> {
        // Phase 1: Analyze the request
        tracing::debug!("Phase 1: Analyzing request");
        self.analyze_request(&request).await?;

        // Phase 2: Check for tool calls
        tracing::debug!("Phase 2: Checking for tool calls");
        let tool_calls = self.check_tools(&request).await?;

        // Phase 3: Execute tool calls if any
        let tool_results = if !tool_calls.is_empty() {
            tracing::debug!("Phase 3: Executing {} tool call(s)", tool_calls.len());
            self.execute_tool_calls(&tool_calls).await?
        } else {
            Vec::new()
        };

        // Phase 4: Generate response
        tracing::debug!("Phase 4: Generating response");
        let response = self.generate_response(&request, &tool_calls, &tool_results).await?;

        Ok(response)
    }

    /// Analyze the incoming request
    async fn analyze_request(&self, request: &TurnRequest) -> CoreResult<()> {
        tracing::debug!("Analyzing request: {}", request.prompt);
        Ok(())
    }

    /// Check if any tools should be called
    async fn check_tools(
        &self,
        _request: &TurnRequest,
    ) -> CoreResult<Vec<crate::turn::ToolCall>> {
        Ok(Vec::new())
    }

    /// Execute tool calls by looking up tools in the registry and running them.
    async fn execute_tool_calls(
        &self,
        tool_calls: &[crate::turn::ToolCall],
    ) -> CoreResult<Vec<awakened_tools::ToolResult>> {
        let registry = self.tool_registry.lock().await;
        let mut results = Vec::with_capacity(tool_calls.len());

        for call in tool_calls {
            if let Some(tool) = registry.get(&call.name) {
                let params = call.arguments.as_object()
                    .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
                    .unwrap_or_default();
                match tool.execute(params).await {
                    Ok(result) => {
                        tracing::debug!("Tool '{}' executed: {}", call.name, result.output);
                        results.push(result);
                    }
                    Err(e) => {
                        tracing::warn!("Tool '{}' failed: {}", call.name, e);
                        results.push(awakened_tools::ToolResult::error(format!(
                            "Tool '{}' failed: {}",
                            call.name, e
                        )));
                    }
                }
            } else {
                tracing::warn!("Tool '{}' not found in registry", call.name);
                results.push(awakened_tools::ToolResult::error(format!(
                    "Tool '{}' not found",
                    call.name
                )));
            }
        }

        Ok(results)
    }

    /// Generate the final response
    async fn generate_response(
        &self,
        request: &TurnRequest,
        _tool_calls: &[crate::turn::ToolCall],
        _tool_results: &[awakened_tools::ToolResult],
    ) -> CoreResult<TurnResponse> {
        let response = TurnResponse::new(format!(
            "Processed: {}",
            request.prompt
        ));

        Ok(response)
    }

    /// Run the continuous turn loop
    pub async fn run_loop(&self, mut input_rx: tokio::sync::mpsc::Receiver<String>) -> CoreResult<()> {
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

    /// Shutdown the runtime gracefully
    pub async fn shutdown(&self) -> CoreResult<()> {
        tracing::info!("Shutting down runtime");

        // Extract session_id before any await
        let session_id = {
            let guard = self.current_session.read().map_err(|e| CoreError::RuntimeError(e.to_string()))?;
            *guard
        };

        if let Some(session_id) = session_id {
            let store = self.memory_store.lock().await;
            let memory = {
                let guard = self.current_memory.read().map_err(|e| CoreError::MemoryError(e.to_string()))?;
                guard.clone()
            };
            if let Err(e) = store.save_memory(session_id, &memory).await {
                tracing::warn!("Failed to save memory on shutdown: {}", e);
            }
        }

        Ok(())
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        tracing::info!("Runtime dropped");
    }
}
