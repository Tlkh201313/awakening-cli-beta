//! Slash commands (OpenClaude-style list — many stubs until wired to core).

use std::path::PathBuf;

use crate::app::App;
use crate::sessions;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlashCmd {
    Agents,
    Clear,
    Compact,
    Config,
    Cost,
    Doctor,
    Exit,
    Help,
    History,
    Init,
    Login,
    Logout,
    Memory,
    Model,
    Mcp,
    Permissions,
    Provider,
    Quit,
    Review,
    Run,
    Skill,
    Status,
    TerminalSetup,
    Tools,
    Vim,
    OnboardGithub,
}

pub const SLASH_COMMANDS: &[(&str, SlashCmd, &str)] = &[
    ("/agents", SlashCmd::Agents, "Sub-agent orchestration"),
    ("/clear", SlashCmd::Clear, "Clear conversation history"),
    ("/compact", SlashCmd::Compact, "Compact context window (stub)"),
    ("/config", SlashCmd::Config, "Show/edit configuration (stub)"),
    ("/cost", SlashCmd::Cost, "Token usage and est. USD cost"),
    ("/doctor", SlashCmd::Doctor, "System health check (stub)"),
    ("/exit", SlashCmd::Exit, "Clean shutdown"),
    ("/help", SlashCmd::Help, "Show keybindings"),
    ("/history", SlashCmd::History, "List saved session files"),
    ("/init", SlashCmd::Init, "Create awakened.md in cwd"),
    ("/login", SlashCmd::Login, "Re-authenticate (stub)"),
    ("/logout", SlashCmd::Logout, "Clear stored credentials (stub)"),
    ("/memory", SlashCmd::Memory, "Semantic memory view (stub)"),
    ("/model", SlashCmd::Model, "Switch model mid-session"),
    ("/mcp", SlashCmd::Mcp, "Add/list/remove MCP servers (stub)"),
    ("/permissions", SlashCmd::Permissions, "Tool permission UI + rules (stub)"),
    ("/provider", SlashCmd::Provider, "Provider setup wizard"),
    ("/quit", SlashCmd::Quit, "Exit"),
    ("/review", SlashCmd::Review, "Review git changes (stub)"),
    ("/run", SlashCmd::Run, "Run named skill (stub)"),
    ("/skill", SlashCmd::Skill, "Manage skills (stub)"),
    ("/status", SlashCmd::Status, "Agent status / background tasks (stub)"),
    (
        "/terminal-setup",
        SlashCmd::TerminalSetup,
        "Alt+Enter newline / vim notes (stub)",
    ),
    ("/tools", SlashCmd::Tools, "List registered tools"),
    ("/vim", SlashCmd::Vim, "Toggle vim input mode (stub)"),
    ("/onboard-github", SlashCmd::OnboardGithub, "GitHub Models onboarding (stub)"),
];

impl SlashCmd {
    pub fn label(self) -> &'static str {
        match self {
            SlashCmd::Agents => "/agents",
            SlashCmd::Clear => "/clear",
            SlashCmd::Compact => "/compact",
            SlashCmd::Config => "/config",
            SlashCmd::Cost => "/cost",
            SlashCmd::Doctor => "/doctor",
            SlashCmd::Exit => "/exit",
            SlashCmd::Help => "/help",
            SlashCmd::History => "/history",
            SlashCmd::Init => "/init",
            SlashCmd::Login => "/login",
            SlashCmd::Logout => "/logout",
            SlashCmd::Memory => "/memory",
            SlashCmd::Model => "/model",
            SlashCmd::Mcp => "/mcp",
            SlashCmd::Permissions => "/permissions",
            SlashCmd::Provider => "/provider",
            SlashCmd::Quit => "/quit",
            SlashCmd::Review => "/review",
            SlashCmd::Run => "/run",
            SlashCmd::Skill => "/skill",
            SlashCmd::Status => "/status",
            SlashCmd::TerminalSetup => "/terminal-setup",
            SlashCmd::Tools => "/tools",
            SlashCmd::Vim => "/vim",
            SlashCmd::OnboardGithub => "/onboard-github",
        }
    }
}

pub fn default_models_for_provider(provider: &str) -> Vec<String> {
    let mut v: Vec<String> = match provider {
        "anthropic" => vec![
            "claude-sonnet-4-20250514",
            "claude-opus-4-20250514",
            "claude-haiku-3-20250514",
        ],
        "google" | "gemini" => vec![
            "gemini-2.0-flash",
            "gemini-1.5-pro",
            "gemini-1.5-flash",
        ],
        _ => vec![
            "gpt-4o",
            "gpt-4o-mini",
            "gpt-4.1",
            "gpt-4.1-mini",
            "o3-mini",
        ],
    }
    .into_iter()
    .map(String::from)
    .collect();
    v.sort();
    v.dedup();
    v
}

fn cmd_matches_filter(name: &str, desc: &str, filter: &str) -> bool {
    if filter.is_empty() {
        return true;
    }
    let f = filter.to_lowercase();
    let n = name.to_lowercase();
    let d = desc.to_lowercase();
    if n.starts_with(&f) {
        return true;
    }
    let tail = f.trim_start_matches('/');
    !tail.is_empty() && (n.contains(tail) || d.contains(tail))
}

pub fn filter_commands(filter: &str) -> Vec<(SlashCmd, &'static str)> {
    SLASH_COMMANDS
        .iter()
        .filter(|(name, _, desc)| cmd_matches_filter(name, desc, filter.trim()))
        .map(|(_, c, d)| (*c, *d))
        .take(32)
        .collect()
}

/// First token of `line` must match a registered slash command.
pub fn parse_slash_command(line: &str) -> Option<SlashCmd> {
    let first = line.split_whitespace().next()?;
    SLASH_COMMANDS
        .iter()
        .find(|(name, _, _)| *name == first)
        .map(|(_, c, _)| *c)
}

/// Returns `true` if the app should exit.
pub fn dispatch(cmd: SlashCmd, app: &mut App, provider: &str) -> bool {
    match cmd {
        SlashCmd::Provider => {
            app.show_provider_wizard = true;
            app.provider_wizard_step = 0;
            app.provider_wizard_choice = 0;
        }
        SlashCmd::Model => {
            app.open_model_picker(default_models_for_provider(provider));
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
        SlashCmd::Quit | SlashCmd::Exit => return true,
        SlashCmd::Cost => {
            app.set_status(format!(
                "Session (approx): prompt={} completion={} total={} | est $ ~{:.4}",
                app.session_prompt_tokens,
                app.session_completion_tokens,
                app.session_total_tokens,
                (app.session_prompt_tokens as f64 * 3.0
                    + app.session_completion_tokens as f64 * 15.0)
                    / 1_000_000.0
            ));
        }
        SlashCmd::OnboardGithub => {
            app.set_status("GitHub Models: set OPENAI_* env + base URL (see docs)".to_string());
        }
        SlashCmd::Compact => {
            app.set_status("/compact: summarize+replace history (not implemented)".to_string());
        }
        SlashCmd::Config => {
            app.set_status("Config: ~/.config/awakened/config.toml — TUI editor TBD".to_string());
        }
        SlashCmd::Doctor => {
            app.set_status("/doctor: API key, rg, tools check — stub".to_string());
        }
        SlashCmd::History => match sessions::list_saved_sessions() {
            Ok(v) if v.is_empty() => app.set_status("No .json sessions in data dir yet".to_string()),
            Ok(v) => app.set_status(format!("Sessions: {}", v.join(", "))),
            Err(e) => app.set_status(format!("history: {}", e)),
        },
        SlashCmd::Init => {
            let p = PathBuf::from("awakened.md");
            if p.exists() {
                app.set_status("awakened.md already exists".to_string());
            } else {
                let body = "# Awakened\n\nProject notes for Awakening CLI.\n";
                match std::fs::write(&p, body) {
                    Ok(()) => app.set_status("Created awakened.md".to_string()),
                    Err(e) => app.set_status(format!("init: {}", e)),
                }
            }
        }
        SlashCmd::Login => app.set_status("/login: re-enter API key — stub".to_string()),
        SlashCmd::Logout => app.set_status("/logout: clear profile keys — stub".to_string()),
        SlashCmd::Memory => app.set_status("/memory: semantic memory — Phase 3 stub".to_string()),
        SlashCmd::Permissions => app.open_permission_preview(),
        SlashCmd::Review => app.set_status("/review: ask agent to review git diff — use chat".to_string()),
        SlashCmd::Run => app.set_status("/run <skill>: fuzzy skill picker — stub".to_string()),
        SlashCmd::Skill => app.set_status("/skill list|edit|create — stub".to_string()),
        SlashCmd::Status => app.set_status("/status: background tasks view — stub".to_string()),
        SlashCmd::TerminalSetup => {
            app.set_status("/terminal-setup: Alt+Enter newline — stub".to_string());
        }
        SlashCmd::Vim => app.set_status("/vim: vim keybindings in input — stub".to_string()),
    }
    false
}
