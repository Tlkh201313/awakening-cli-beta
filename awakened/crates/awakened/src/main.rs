use anyhow::Result;
use clap::{Parser, Subcommand};
use std::sync::Arc;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use awakened_config::Config;
use awakened_core::Runtime;
use awakened_server::Server;
use awakened_tui::Tui;

#[cfg(not(target_env = "msvc"))]
#[global_allocator]
static GLOBAL: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

#[derive(Parser)]
#[command(name = "awakened")]
#[command(author = "AWAKENED Contributors")]
#[command(version = "0.1.0")]
#[command(about = "High-performance AI coding agent", long_about = None)]
struct Cli {
    /// Enable verbose logging
    #[arg(short, long, global = true)]
    verbose: bool,

    /// Configuration file path
    #[arg(short, long, global = true)]
    config: Option<String>,

    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Start the agent server
    Server {
        /// Port to listen on
        #[arg(short, long, default_value_t = 8080)]
        port: u16,

        /// Host to bind to
        #[arg(long, default_value = "127.0.0.1")]
        host: String,
    },

    /// Launch the terminal UI (default)
    Tui,

    /// Run a single agent turn (one-shot, non-interactive)
    Run {
        /// Input prompt
        prompt: String,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    let log_level = if cli.verbose { "debug" } else { "info" };

    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
                format!(
                    "awakened={log_level},awakened_core={log_level},\
                     awakened_server={log_level},awakened_tui={log_level},\
                     awakened_provider={log_level}"
                )
                .into()
            }),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    tracing::info!("AWAKENED v{} starting", env!("CARGO_PKG_VERSION"));

    let config = match &cli.config {
        Some(path) => Config::load(path)?,
        None => Config::load_default()?,
    };

    match cli.command {
        // ── Server mode ──────────────────────────────────────────────────────
        Some(Commands::Server { port, host }) => {
            tracing::info!("Starting server on {}:{}", host, port);
            let runtime = Runtime::new(config).await?;
            let runtime = Arc::new(runtime);
            let server = Server::new(runtime.clone(), host, port);

            tokio::select! {
                result = server.start() => {
                    if let Err(e) = result {
                        tracing::error!("Server error: {}", e);
                    }
                    // On clean exit, shutdown via the Arc that main.rs still holds
                    tracing::info!("Server exited, shutting down");
                    if let Err(e) = runtime.shutdown().await {
                        tracing::warn!("Shutdown error: {}", e);
                    }
                }
                _ = tokio::signal::ctrl_c() => {
                    tracing::info!("Server received Ctrl+C, shutting down");
                    if let Err(e) = runtime.shutdown().await {
                        tracing::warn!("Shutdown error: {}", e);
                    }
                }
            }
        }

        // ── TUI mode (default) ───────────────────────────────────────────────
        Some(Commands::Tui) | None => {
            tracing::info!("Launching TUI");
            let runtime = Runtime::new(config).await?;
            let mut tui = Tui::new(runtime)?;

            // TUI::run() consumes/borrows the runtime internally; on exit we save state.
            let result = tui.run().await;

            // Shutdown saves session state regardless of clean/error exit
            tui.shutdown().await.unwrap_or_else(|e| {
                tracing::warn!("Shutdown error: {}", e);
            });

            result?;
        }

        // ── One-shot run ──────────────────────────────────────────────────────
        Some(Commands::Run { prompt }) => {
            tracing::info!("Running one-shot turn");
            let runtime = Runtime::new(config).await?;
            let response = runtime.run_turn(&prompt).await?;
            println!("{}", response);
            runtime.shutdown().await.unwrap_or_else(|e| {
                tracing::warn!("Shutdown error: {}", e);
            });
        }
    }

    tracing::info!("AWAKENED exiting");
    Ok(())
}
