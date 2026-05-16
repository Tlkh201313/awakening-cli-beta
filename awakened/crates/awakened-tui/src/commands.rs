//! Slash commands (OpenClaude-style).

use crate::app::App;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlashCmd {
    Provider,
    Model,
    Help,
    Agents,
    Mcp,
    Tools,
    Clear,
    Quit,
    OnboardGithub,
}

pub const SLASH_COMMANDS: &[(&str, SlashCmd, &str)] = &[
    ("/provider", SlashCmd::Provider, "Provider profiles & API keys"),
    ("/model", SlashCmd::Model, "Switch default model"),
    ("/help", SlashCmd::Help, "Show keybindings"),
    ("/agents", SlashCmd::Agents, "Sub-agent orchestration"),
    ("/mcp", SlashCmd::Mcp, "MCP servers"),
    ("/tools", SlashCmd::Tools, "List tools"),
    ("/clear", SlashCmd::Clear, "Clear chat"),
    ("/quit", SlashCmd::Quit, "Exit"),
    ("/onboard-github", SlashCmd::OnboardGithub, "GitHub Models onboarding (stub)"),
];

impl SlashCmd {
    pub fn label(self) -> &'static str {
        match self {
            SlashCmd::Provider => "/provider",
            SlashCmd::Model => "/model",
            SlashCmd::Help => "/help",
            SlashCmd::Agents => "/agents",
            SlashCmd::Mcp => "/mcp",
            SlashCmd::Tools => "/tools",
            SlashCmd::Clear => "/clear",
            SlashCmd::Quit => "/quit",
            SlashCmd::OnboardGithub => "/onboard-github",
        }
    }
}

pub fn filter_commands(filter: &str) -> Vec<(SlashCmd, &'static str)> {
    let f = filter.trim();
    SLASH_COMMANDS
        .iter()
        .filter(|(name, _, _)| f.is_empty() || name.starts_with(f))
        .map(|(_, c, d)| (*c, *d))
        .collect()
}

/// Returns `true` if the app should exit.
pub fn dispatch(cmd: SlashCmd, app: &mut App) -> bool {
    match cmd {
        SlashCmd::Provider => {
            app.set_status("Open ~/.awakening.json or awakened.toml for providers".to_string());
        }
        SlashCmd::Model => {
            app.set_status("Set [agent].model in config (see Settings tab)".to_string());
        }
        SlashCmd::Help => {
            app.show_help = true;
        }
        SlashCmd::Agents => {
            app.set_status("Agents: use spawn_agent tool in chat".to_string());
        }
        SlashCmd::Mcp => {
            app.set_status(format!("MCP servers (display): {}", app.mcp_server_count));
        }
        SlashCmd::Tools => {
            app.set_status(format!("Tools registered: {}", app.tool_count));
        }
        SlashCmd::Clear => {
            app.clear();
            app.set_status("Chat cleared".to_string());
        }
        SlashCmd::Quit => return true,
        SlashCmd::OnboardGithub => {
            app.set_status("GitHub Models: set OPENAI_* env + base URL (see docs)".to_string());
        }
    }
    false
}
