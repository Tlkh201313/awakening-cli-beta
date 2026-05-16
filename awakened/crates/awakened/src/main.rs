use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::sync::Arc;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

use awakened_config::Config;
use awakened_core::Runtime;
#[cfg(feature = "server")]
use awakened_server::Server;
use awakened_tui::Tui;

#[cfg(not(target_env = "msvc"))]
#[global_allocator]
static GLOBAL: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

#[derive(Parser)]
#[command(name = "awakened")]
#[command(author = "Awakening Contributors")]
#[command(version = "0.1.0")]
#[command(about = "High-performance AI coding agent (Awakening)", long_about = None)]
struct Cli {
    /// Enable verbose logging
    #[arg(short, long, global = true)]
    verbose: bool,

    /// Configuration file path
    #[arg(short, long, global = true)]
    config: Option<String>,

    /// Working directory (applied before config load and subcommands)
    #[arg(long, global = true, value_name = "PATH")]
    cwd: Option<PathBuf>,

    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Start the agent server
    #[cfg(feature = "server")]
    Server {
        #[arg(short, long, default_value_t = 8080)]
        port: u16,
        #[arg(long, default_value = "127.0.0.1")]
        host: String,
    },

    /// Launch the terminal UI (default)
    Tui,

    /// Run a single agent turn (one-shot, non-interactive)
    Run {
        prompt: String,
    },

    /// Cold-start probe: load default config and exit (for benchmarks)
    BenchNoop,
}

fn init_tracing(verbose: bool) {
    if verbose {
        let _ = tracing_subscriber::registry()
            .with(
                EnvFilter::try_from_default_env()
                    .unwrap_or_else(|_| EnvFilter::new("debug")),
            )
            .with(tracing_subscriber::fmt::layer())
            .try_init();
    } else {
        let _ = tracing_subscriber::registry()
            .with(EnvFilter::new("error"))
            .with(
                tracing_subscriber::fmt::layer()
                    .with_writer(std::io::sink)
                    .without_time()
                    .with_target(false),
            )
            .try_init();
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    if let Some(ref p) = cli.cwd {
        std::env::set_current_dir(p)
            .map_err(|e| anyhow::anyhow!("cwd {}: {}", p.display(), e))?;
    }

    init_tracing(cli.verbose);

    tracing::info!("Awakening v{} starting", env!("CARGO_PKG_VERSION"));

    if matches!(cli.command, Some(Commands::BenchNoop)) {
        let _config = match &cli.config {
            Some(path) => Config::load(path)?,
            None => Config::load_default()?,
        };
        println!(
            r#"{{"ok":true,"bench":"noop","version":"{}"}}"#,
            env!("CARGO_PKG_VERSION")
        );
        return Ok(());
    }

    let config = match &cli.config {
        Some(path) => Config::load(path)?,
        None => Config::load_default()?,
    };

    match cli.command {
        #[cfg(feature = "server")]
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

        Some(Commands::Tui) | None => {
            tracing::info!("Launching TUI");
            let mut tui = Tui::new(config).await?;

            let result = tui.run().await;

            tui.shutdown().await.unwrap_or_else(|e| {
                tracing::warn!("Shutdown error: {}", e);
            });

            result?;
        }

        Some(Commands::Run { prompt }) => {
            tracing::info!("Running one-shot turn");
            let runtime = Runtime::new(config).await?;
            let response = runtime.run_turn(&prompt).await?;
            println!("{}", response);
            runtime.shutdown().await.unwrap_or_else(|e| {
                tracing::warn!("Shutdown error: {}", e);
            });
        }

        Some(Commands::BenchNoop) => unreachable!("bench-noop exits earlier"),
    }

    tracing::info!("Awakening exiting");
    Ok(())
}
