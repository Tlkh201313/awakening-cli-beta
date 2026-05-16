pub mod client;
pub mod config;
pub mod error;
pub mod proxy;

pub use client::McpManager;
pub use config::{McpConfig, McpServerConfig, McpTransport};
pub use error::{McpError, McpResult};
pub use proxy::{McpProxyTool, McpAdapterTool};
