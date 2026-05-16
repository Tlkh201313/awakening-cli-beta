use anyhow::Result;
use clap::{Parser, Subcommand};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use awakened_config::Config;
use awakened_core::Runtime;
use awakened_server::Server;
use awakened_tui::Tui;

#[derive(Parser)]
#[command(name = "awakened")]
#[command(author = "AWAKENED Contributors")]
#[command(version = "0.1.0")]
#[command(about = "High-performance CLI framework for intelligent agent systems", long_about = None)]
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

    /// Launch the terminal UI
    Tui,

    /// Run a single agent turn
    Run {
        /// Input prompt
        prompt: String,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    // Initialize tracing
    let log_level = if cli.verbose {
        "debug"
    } else {
        "info"
    };

    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| format!("awakened={log_level},awakened_core={log_level},awakened_server={log_level},awakened_tui={log_level}").into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    tracing::info!("AWAKENED v{} starting", env!("CARGO_PKG_VERSION"));

    // Load configuration
    let config = match &cli.config {
        Some(path) => Config::load(path)?,
        None => Config::load_default()?,
    };

    match cli.command {
        Some(Commands::Server { port, host }) => {
            tracing::info!("Starting server on {}:{}", host, port);
            let runtime = Runtime::new(config).await?;
            let server = Server::new(runtime, host, port);
            server.start().await?;
        }
        Some(Commands::Tui) => {
            tracing::info!("Launching TUI");
            let runtime = Runtime::new(config).await?;
            let mut tui = Tui::new(runtime)?;
            tui.run().await?;
        }
        Some(Commands::Run { prompt }) => {
            tracing::info!("Running single turn with prompt: {}", prompt);
            let runtime = Runtime::new(config).await?;
            let response = runtime.run_turn(&prompt).await?;
            println!("{}", response);
        }
        None => {
            // Default: launch TUI
            tracing::info!("No command specified, launching TUI");
            let runtime = Runtime::new(config).await?;
            let mut tui = Tui::new(runtime)?;
            tui.run().await?;
        }
    }

    tracing::info!("AWAKENED shutting down");
    Ok(())
}
