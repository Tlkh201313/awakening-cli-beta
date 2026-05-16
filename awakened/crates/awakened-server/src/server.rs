use anyhow::Result;
use axum::{
    routing::{get, post},
    Router,
};
use std::sync::Arc;
use tokio::sync::RwLock;

use awakened_core::Runtime;

use crate::handlers;
use crate::session::ServerSession;

/// Shared server state
pub type ServerState = Arc<RwLock<ServerInner>>;

pub struct ServerInner {
    pub runtime: Runtime,
    pub sessions: Vec<ServerSession>,
}

/// HTTP server for remote client connections
pub struct Server {
    runtime: Runtime,
    host: String,
    port: u16,
}

impl Server {
    pub fn new(runtime: Runtime, host: String, port: u16) -> Self {
        Self {
            runtime,
            host,
            port,
        }
    }

    /// Start the server
    pub async fn start(self) -> Result<()> {
        let state: ServerState = Arc::new(RwLock::new(ServerInner {
            runtime: self.runtime,
            sessions: Vec::new(),
        }));

        let app = Router::new()
            .route("/health", get(handlers::health))
            .route("/sessions", get(handlers::list_sessions))
            .route("/sessions", post(handlers::create_session))
            .route("/sessions/{id}/turn", post(handlers::run_turn))
            .route("/sessions/{id}", get(handlers::get_session))
            .with_state(state);

        let addr = format!("{}:{}", self.host, self.port);
        tracing::info!("Server listening on {}", addr);

        let listener = tokio::net::TcpListener::bind(&addr).await?;
        axum::serve(listener, app).await?;

        Ok(())
    }
}
