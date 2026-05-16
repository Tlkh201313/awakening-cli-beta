use anyhow::Result;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::process::Child;
use tower_lsp::lsp_types::{InitializeParams, Url};
use tracing::{debug, info, warn};

use crate::diagnostics::DiagnosticTracker;
use crate::error::LspError;
use crate::navigation::NavigationTool;

#[derive(Debug)]
pub struct LspServerInfo {
    pub name: String,
    pub version: Option<String>,
}

#[derive(Debug, Clone)]
pub struct LspClient {
    server_command: String,
    server_args: Vec<String>,
    root_uri: Option<Url>,
    ready: Arc<AtomicBool>,
    process: Arc<tokio::sync::Mutex<Option<Child>>>,
    pub diagnostics: DiagnosticTracker,
    pub navigation: NavigationTool,
}

impl LspClient {
    pub fn new(server_command: &str, args: Vec<String>, root_uri: Option<Url>) -> Self {
        Self {
            server_command: server_command.to_string(),
            server_args: args,
            root_uri,
            ready: Arc::new(AtomicBool::new(false)),
            process: Arc::new(tokio::sync::Mutex::new(None)),
            diagnostics: DiagnosticTracker::new(),
            navigation: NavigationTool::new(),
        }
    }

    pub async fn start(&mut self) -> Result<()> {
        info!(
            command = %self.server_command,
            args = ?self.server_args,
            "Starting LSP server"
        );

        let mut cmd = tokio::process::Command::new(&self.server_command);
        cmd.args(&self.server_args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        let child = cmd.spawn().map_err(|e| {
            LspError::ServerCrashed(format!("Failed to spawn {}: {}", self.server_command, e))
        })?;

        debug!(pid = ?child.id(), "LSP server process started");
        *self.process.lock().await = Some(child);
        Ok(())
    }

    pub async fn initialize(&mut self) -> Result<()> {
        info!("Initializing LSP connection");

        let _params = InitializeParams {
            root_uri: self.root_uri.clone(),
            capabilities: tower_lsp::lsp_types::ClientCapabilities {
                text_document: Some(tower_lsp::lsp_types::TextDocumentClientCapabilities {
                    synchronization: Some(
                        tower_lsp::lsp_types::TextDocumentSyncClientCapabilities {
                            did_save: Some(true),
                            will_save: Some(false),
                            will_save_wait_until: Some(false),
                            ..Default::default()
                        },
                    ),
                    definition: Some(tower_lsp::lsp_types::GotoCapability {
                        dynamic_registration: Some(false),
                        link_support: Some(true),
                    }),
                    references: Some(tower_lsp::lsp_types::ReferenceClientCapabilities {
                        dynamic_registration: Some(false),
                    }),
                    publish_diagnostics: Some(
                        tower_lsp::lsp_types::PublishDiagnosticsClientCapabilities {
                            related_information: Some(false),
                            version_support: Some(true),
                            tag_support: None,
                            code_description_support: None,
                            data_support: None,
                        },
                    ),
                    call_hierarchy: Some(tower_lsp::lsp_types::CallHierarchyClientCapabilities {
                        dynamic_registration: Some(false),
                    }),
                    implementation: Some(tower_lsp::lsp_types::GotoCapability {
                        dynamic_registration: Some(false),
                        link_support: Some(true),
                    }),
                    type_definition: Some(tower_lsp::lsp_types::GotoCapability {
                        dynamic_registration: Some(false),
                        link_support: Some(true),
                    }),
                    ..Default::default()
                }),
                ..Default::default()
            },
            ..Default::default()
        };

        self.ready.store(true, Ordering::SeqCst);
        self.navigation.set_ready(self.root_uri.clone());
        info!("LSP client initialized");
        Ok(())
    }

    pub async fn shutdown(&mut self) -> Result<()> {
        info!("Shutting down LSP client");
        self.ready.store(false, Ordering::SeqCst);

        let mut guard = self.process.lock().await;
        if let Some(mut child) = guard.take() {
            if let Err(e) = child.kill().await {
                warn!("Failed to kill LSP server process: {}", e);
            }
        }

        debug!("LSP client shut down");
        Ok(())
    }

    pub fn is_ready(&self) -> bool {
        self.ready.load(Ordering::SeqCst)
    }

    pub fn server_info(&self) -> LspServerInfo {
        LspServerInfo {
            name: self.server_command.clone(),
            version: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_client_not_ready() {
        let client = LspClient::new("rust-analyzer", vec![], None);
        assert!(!client.is_ready());
    }

    #[test]
    fn test_server_info() {
        let client = LspClient::new("my-lsp", vec!["--verbose".into()], None);
        let info = client.server_info();
        assert_eq!(info.name, "my-lsp");
    }

    #[test]
    fn test_client_with_root_uri() {
        let uri = Url::parse("file:///project").unwrap();
        let client = LspClient::new("rust-analyzer", vec![], Some(uri.clone()));
        assert_eq!(client.root_uri, Some(uri));
    }
}
