use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Margin, Rect},
    style::{Modifier, Style},
    symbols::scrollbar,
    text::{Line, Span, Text},
    widgets::{
        Block, Borders, Clear, List, ListItem, Paragraph, Scrollbar, ScrollbarOrientation,
        ScrollbarState, Tabs, Wrap,
    },
    Frame,
};

use crate::app::{App, AppTab, Message};

use awakened_config::{AwakeningProfile, Config};

// Design spec palette (from DESIGN_SPEC.md)
pub mod theme {
    use ratatui::style::Color;
    pub const ACCENT_PRIMARY: Color = Color::Rgb(255, 140, 66);
    pub const ACCENT_SECONDARY: Color = Color::Rgb(108, 180, 238);
    pub const FG_PRIMARY: Color = Color::Rgb(232, 232, 236);
    pub const FG_SECONDARY: Color = Color::Rgb(160, 160, 170);
    pub const FG_MUTED: Color = Color::Rgb(120, 120, 130);
    pub const BG_DARK: Color = Color::Rgb(26, 26, 35);
    pub const BG_PANEL: Color = Color::Rgb(35, 35, 48);
    pub const BG_SECONDARY: Color = Color::Rgb(45, 45, 60);
    pub const BORDER: Color = Color::Rgb(60, 60, 75);
    pub const STATUS_OK: Color = Color::Rgb(80, 200, 120);
    pub const STATUS_WARN: Color = Color::Rgb(255, 193, 7);
    pub const STATUS_ERROR: Color = Color::Rgb(220, 53, 69);
    pub const STATUS_INFO: Color = Color::Rgb(108, 180, 238);
}

/// Render the main chat area with a scrollable message history
pub fn render_chat_area(f: &mut Frame, area: Rect, app: &App) {
    let inner = area.inner(&Margin {
        horizontal: 1,
        vertical: 1,
    });

    if app.messages.is_empty() {
        let welcome = Paragraph::new(Text::from(vec![
            Line::from(""),
            Line::from(Span::styled(
                "  Welcome to Awakening",
                Style::default()
                    .fg(theme::ACCENT_PRIMARY)
                    .add_modifier(Modifier::BOLD),
            )),
            Line::from(""),
            Line::from(Span::styled(
                "  Type a message and press Enter to start.",
                Style::default().fg(theme::FG_SECONDARY),
            )),
            Line::from(Span::styled(
                "  Press ? for help.",
                Style::default().fg(theme::FG_MUTED),
            )),
        ]))
        .alignment(Alignment::Center);
        f.render_widget(welcome, inner);
        return;
    }

    // Reserve rightmost column for scrollbar so it doesn't overlap text
    let chat_width = inner.width.saturating_sub(1);
    let chat_area = Rect {
        x: inner.x,
        y: inner.y,
        width: chat_width,
        height: inner.height,
    };
    let scrollbar_area = Rect {
        x: inner.x + chat_width,
        y: inner.y,
        width: 1,
        height: inner.height,
    };

    // Slice messages based on scroll offset and limit to visible window.
    let scroll_idx = (app.scroll as usize).min(app.messages.len().saturating_sub(1));
    let visible_messages: Vec<&Message> = app.messages
        .iter()
        .skip(scroll_idx)
        .take(inner.height as usize)
        .collect();

    let mut items: Vec<ListItem> = Vec::with_capacity(visible_messages.len());

    for msg in visible_messages {
        let role_color = if msg.is_user {
            theme::ACCENT_PRIMARY
        } else if msg.role == "error" {
            theme::STATUS_ERROR
        } else if msg.role == "tool" {
            theme::STATUS_WARN
        } else if msg.role == "system" {
            theme::STATUS_INFO
        } else {
            theme::ACCENT_SECONDARY
        };

        let role_style = Style::default()
            .fg(role_color)
            .add_modifier(Modifier::BOLD);
        let content_style = Style::default().fg(theme::FG_PRIMARY);

        let text = Text::from(vec![
            Line::from(vec![
                Span::styled(format!("[{}] ", msg.role), role_style),
                Span::styled(&msg.content, content_style),
            ]),
        ]);

        items.push(ListItem::new(text));
    }

    let list = List::new(items)
        .block(Block::default())
        .highlight_style(Style::default().add_modifier(Modifier::REVERSED));

    f.render_widget(list, chat_area);
    let mut scrollbar_state = ScrollbarState::new(app.messages.len().max(1)).position(scroll_idx);
    let scrollbar = Scrollbar::default()
        .orientation(ScrollbarOrientation::VerticalRight)
        .symbols(scrollbar::VERTICAL)
        .begin_symbol(None)
        .end_symbol(None)
        .track_style(Style::default().fg(theme::BG_SECONDARY))
        .thumb_style(Style::default().fg(theme::ACCENT_PRIMARY));
    f.render_stateful_widget(scrollbar, scrollbar_area, &mut scrollbar_state);
}

/// Render the input box with a cursor indicator
pub fn render_input_box(f: &mut Frame, area: Rect, app: &App) {
    let title = if app.turn_in_progress {
        " Input (Processing...) "
    } else {
        " Input "
    };

    let style = if app.turn_in_progress {
        Style::default().fg(theme::FG_MUTED)
    } else {
        Style::default().fg(theme::FG_PRIMARY)
    };

    // Build text with a reverse-video cursor at the correct grapheme position
    let mut spans: Vec<Span> = Vec::new();
    let char_count = app.input.chars().count();
    let cursor_style = Style::default()
        .bg(theme::ACCENT_PRIMARY)
        .fg(theme::BG_DARK)
        .add_modifier(Modifier::BOLD);

    if app.cursor_pos >= char_count {
        // Cursor at end: append reverse-video block after text
        spans.push(Span::styled(&app.input, style));
        spans.push(Span::styled(" ", cursor_style));
    } else {
        let before: String = app.input.chars().take(app.cursor_pos).collect();
        let after: String = app.input.chars().skip(app.cursor_pos).collect();
        let next_char = after.chars().next().unwrap_or(' ');
        let rest: String = after.chars().skip(1).collect();

        if !before.is_empty() {
            spans.push(Span::styled(before, style));
        }
        spans.push(Span::styled(
            next_char.to_string(),
            cursor_style,
        ));
        if !rest.is_empty() {
            spans.push(Span::styled(rest, style));
        }
    }
    let text = ratatui::text::Text::from(Line::from(spans));

    let input = Paragraph::new(text)
        .style(style)
        .block(
            Block::default()
                .title(title)
                .borders(Borders::ALL)
                .border_style(if app.turn_in_progress {
                    Style::default().fg(theme::STATUS_WARN)
                } else {
                    Style::default().fg(theme::BORDER)
                }),
        )
        .wrap(Wrap { trim: false });

    f.render_widget(input, area);
}

/// Render the tab bar
pub fn render_tab_bar(f: &mut Frame, area: Rect, current_tab: AppTab) {
    let titles = [AppTab::Chat, AppTab::Settings]
        .iter()
        .map(|t| {
            let style = if *t == current_tab {
                Style::default()
                    .fg(theme::ACCENT_PRIMARY)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme::FG_MUTED)
            };
            Line::from(Span::styled(format!("  {}  ", t.title()), style))
        })
        .collect::<Vec<_>>();

    let tabs = Tabs::new(titles)
        .select(match current_tab {
            AppTab::Chat => 0,
            AppTab::Settings => 1,
        })
        .block(Block::default().borders(Borders::BOTTOM).border_style(theme::BORDER))
        .highlight_style(Style::default().fg(theme::ACCENT_PRIMARY));

    f.render_widget(tabs, area);
}

/// Render the status bar: Awakening version | provider:model | CPU/RAM | tools/MCP
#[allow(clippy::too_many_arguments)]
pub fn render_status_bar(
    f: &mut Frame,
    area: Rect,
    app: &App,
    cpu_usage: f32,
    mem_used_mb: u64,
    mem_total_mb: u64,
    version: &str,
    provider: &str,
    model: &str,
) {
    let status_text = if app.turn_in_progress {
        " RUNNING ".to_string()
    } else if let Some(ref msg) = app.status_message {
        if !app.is_status_expired() {
            format!(" {} ", msg)
        } else {
            " ready ".to_string()
        }
    } else {
        " ready ".to_string()
    };

    let status_color = if app.turn_in_progress {
        theme::STATUS_WARN
    } else {
        theme::STATUS_OK
    };

    let left = format!(" Awakening v{} ", version);
    let mid = format!(" {} : {} ", provider, model);
    let right = format!(
        " CPU {:4.0}% | RAM {:>4}/{:<4} MB | tools:{} mcp:{} ",
        cpu_usage, mem_used_mb, mem_total_mb, app.tool_count, app.mcp_server_count
    );

    let layout = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(22),
            Constraint::Percentage(38),
            Constraint::Percentage(40),
        ])
        .split(area);

    let left_w = Paragraph::new(Line::from(Span::styled(
        left,
        Style::default().fg(theme::ACCENT_SECONDARY).add_modifier(Modifier::BOLD),
    )))
    .style(Style::default().bg(theme::BG_PANEL));

    let mid_w = Paragraph::new(Line::from(Span::styled(
        mid,
        Style::default().fg(theme::FG_PRIMARY),
    )))
    .style(Style::default().bg(theme::BG_PANEL))
    .alignment(Alignment::Center);

    let st = status_text.clone();
    let status_chip = Span::styled(st, Style::default().fg(status_color).add_modifier(Modifier::BOLD));
    let right_w = Paragraph::new(Line::from(vec![
        status_chip,
        Span::styled(right, Style::default().fg(theme::FG_SECONDARY)),
    ]))
    .style(Style::default().bg(theme::BG_PANEL))
    .alignment(Alignment::Right);

    f.render_widget(left_w, layout[0]);
    f.render_widget(mid_w, layout[1]);
    f.render_widget(right_w, layout[2]);
}

/// Render a help overlay
pub fn render_help(f: &mut Frame, area: Rect) {
    let popup_area = centered_rect(60, 70, area);

    let help_text = Text::from(vec![
        Line::from(Span::styled(
            " Awakening — keybindings ",
            Style::default()
                .fg(theme::ACCENT_PRIMARY)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from("  Type / for slash commands ( /help /provider … )"),
        Line::from(""),
        Line::from("  Tab / Shift+Tab    Switch tabs"),
        Line::from("  ↑ / ↓              Scroll messages"),
        Line::from("  Ctrl+Home          Scroll to top"),
        Line::from("  Ctrl+End           Scroll to bottom"),
        Line::from(""),
        Line::from(Span::styled("Input", Style::default().fg(theme::ACCENT_SECONDARY).add_modifier(Modifier::BOLD))),
        Line::from("  Enter              Submit message"),
        Line::from("  ← / →              Move cursor"),
        Line::from("  Home               Go to start of line"),
        Line::from("  End                Go to end of line"),
        Line::from("  Backspace          Delete previous char"),
        Line::from("  Delete             Delete next char"),
        Line::from("  Ctrl+U             Clear input"),
        Line::from(""),
        Line::from(Span::styled("General", Style::default().fg(theme::ACCENT_SECONDARY).add_modifier(Modifier::BOLD))),
        Line::from("  ? / F1             Toggle help"),
        Line::from("  Ctrl+C / q / Esc   Quit"),
        Line::from("  Ctrl+L             Clear chat"),
        Line::from(""),
        Line::from(Span::styled(
            " Press any key to close ",
            Style::default().fg(theme::FG_MUTED),
        )),
    ]);

    let help = Paragraph::new(help_text)
        .block(
            Block::default()
                .title(" Help ")
                .title_alignment(Alignment::Center)
                .borders(Borders::ALL)
                .border_style(theme::ACCENT_PRIMARY)
                .style(Style::default().bg(theme::BG_PANEL)),
        )
        .alignment(Alignment::Left);

    // Clear the background behind the popup
    f.render_widget(Clear, popup_area);
    f.render_widget(help, popup_area);
}

/// Render the tools tab
pub fn render_tools_tab(f: &mut Frame, area: Rect) {
    let text = Text::from(vec![
        Line::from(Span::styled(
            " Available Tools ",
            Style::default().fg(theme::ACCENT_PRIMARY).add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from("  • spawn_agent   — Spawn a sub-agent to handle a task"),
        Line::from("  • swarm_create  — Create an agent swarm"),
        Line::from("  • file_read     — Read file contents"),
        Line::from("  • file_write    — Write to a file"),
        Line::from("  • bash_exec     — Execute shell commands"),
        Line::from("  • web_search    — Search the web"),
        Line::from("  • web_fetch     — Fetch a web page"),
        Line::from("  • memory_store  — Store a memory entry"),
        Line::from("  • memory_recall — Recall stored memories"),
        Line::from(""),
        Line::from(Span::styled(
            " Tools are automatically invoked by the agent during turns.",
            Style::default().fg(theme::FG_SECONDARY),
        )),
    ]);

    let paragraph = Paragraph::new(text)
        .block(
            Block::default()
                .title(" Tools ")
                .borders(Borders::ALL)
                .border_style(theme::BORDER)
                .style(Style::default().bg(theme::BG_PANEL)),
        )
        .wrap(Wrap { trim: false });

    f.render_widget(paragraph, area);
}

/// Settings: config path, active provider/model, `~/.awakening.json` routing (read-only).
pub fn render_settings_tab(f: &mut Frame, area: Rect, cfg: &Config, profile: &AwakeningProfile) {
    let cfg_path = awakened_config::loader::ConfigLoader::config_dir()
        .map(|p| p.join("config.toml").display().to_string())
        .unwrap_or_else(|_| "~/.config/awakened/config.toml".to_string());

    let prov = cfg.agent.provider.as_str();
    let model = cfg.agent.model.as_str();

    let routing_lines: Vec<Line> = if profile.agent_routing.is_empty() {
        vec![Line::from(Span::styled(
            "  (no agentRouting in ~/.awakening.json)",
            Style::default().fg(theme::FG_MUTED),
        ))]
    } else {
        profile
            .agent_routing
            .iter()
            .take(12)
            .map(|(k, v)| {
                Line::from(vec![
                    Span::styled(format!("  {:20} ", k), Style::default().fg(theme::ACCENT_SECONDARY)),
                    Span::styled(v, Style::default().fg(theme::FG_PRIMARY)),
                ])
            })
            .collect()
    };

    let model_entries: Vec<Line> = if profile.agent_models.is_empty() {
        vec![Line::from(Span::styled(
            "  (no agentModels in ~/.awakening.json)",
            Style::default().fg(theme::FG_MUTED),
        ))]
    } else {
        profile
            .agent_models
            .iter()
            .take(8)
            .map(|(k, _)| {
                Line::from(Span::styled(
                    format!("  • {}", k),
                    Style::default().fg(theme::FG_PRIMARY),
                ))
            })
            .collect()
    };

    let mut lines: Vec<Line> = vec![
        Line::from(Span::styled(
            " Awakening — settings ",
            Style::default().fg(theme::ACCENT_PRIMARY).add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled("Active (config)", Style::default().fg(theme::ACCENT_SECONDARY).add_modifier(Modifier::BOLD))),
        Line::from(format!("  Provider: {}", prov)),
        Line::from(format!("  Model:    {}", model)),
        Line::from(""),
        Line::from(Span::styled("Config file", Style::default().fg(theme::ACCENT_SECONDARY).add_modifier(Modifier::BOLD))),
        Line::from(Span::styled(format!("  {}", cfg_path), Style::default().fg(theme::FG_SECONDARY))),
        Line::from(""),
        Line::from(Span::styled(
            " ~/.awakening.json — agentModels ",
            Style::default().fg(theme::ACCENT_SECONDARY).add_modifier(Modifier::BOLD),
        )),
    ];
    lines.extend(model_entries);
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        " agentRouting ",
        Style::default().fg(theme::ACCENT_SECONDARY).add_modifier(Modifier::BOLD),
    )));
    lines.extend(routing_lines);
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
            " Edit JSON or TOML, restart TUI to apply.",
            Style::default().fg(theme::FG_MUTED),
        )));

    let text = Text::from(lines);
    let paragraph = Paragraph::new(text)
        .block(
            Block::default()
                .title(" Settings ")
                .borders(Borders::ALL)
                .border_style(theme::BORDER)
                .style(Style::default().bg(theme::BG_PANEL)),
        )
        .wrap(Wrap { trim: false });

    f.render_widget(paragraph, area);
}

/// Render a message block (legacy helper)
pub fn render_message_block(f: &mut Frame, area: Rect, title: &str, content: &str, is_error: bool) {
    let style = if is_error {
        Style::default()
            .fg(theme::STATUS_ERROR)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(theme::FG_PRIMARY)
    };

    let paragraph = Paragraph::new(content)
        .style(style)
        .block(Block::default().title(title).borders(Borders::ALL))
        .wrap(Wrap { trim: false });

    f.render_widget(paragraph, area);
}

/// Render a status line (legacy helper)
pub fn render_status_line(f: &mut Frame, area: Rect, status: &str, is_active: bool) {
    let color = if is_active {
        theme::STATUS_OK
    } else {
        theme::STATUS_WARN
    };

    let status_line = Paragraph::new(Line::from(Span::styled(
        status.to_string(),
        Style::default().fg(color).bg(theme::BG_DARK),
    )));

    f.render_widget(status_line, area);
}

/// Compute a centered rectangle given percentage dimensions
fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;
    use ratatui::style::Color;
    use ratatui::Terminal;

    #[test]
    fn test_theme_colors_are_rgb() {
        assert!(matches!(theme::ACCENT_PRIMARY, Color::Rgb(_, _, _)));
        assert!(matches!(theme::ACCENT_SECONDARY, Color::Rgb(_, _, _)));
        assert!(matches!(theme::FG_PRIMARY, Color::Rgb(_, _, _)));
        assert!(matches!(theme::FG_SECONDARY, Color::Rgb(_, _, _)));
        assert!(matches!(theme::BG_DARK, Color::Rgb(_, _, _)));
        assert!(matches!(theme::STATUS_OK, Color::Rgb(_, _, _)));
        assert!(matches!(theme::STATUS_WARN, Color::Rgb(_, _, _)));
        assert!(matches!(theme::STATUS_ERROR, Color::Rgb(_, _, _)));
    }

    #[test]
    fn test_bg_secondary_is_dark_gray() {
        assert_eq!(theme::BG_SECONDARY, Color::Rgb(45, 45, 60));
    }

    #[test]
    fn test_status_ok_is_greenish() {
        if let Color::Rgb(r, g, b) = theme::STATUS_OK {
            assert!(g > r, "Green channel should dominate for OK status");
            assert!(g > b, "Green channel should dominate for OK status");
        } else {
            panic!("STATUS_OK should be an Rgb color");
        }
    }

    #[test]
    fn test_status_error_is_reddish() {
        if let Color::Rgb(r, _, b) = theme::STATUS_ERROR {
            assert!(r > 150, "Red channel should be high for ERROR status");
            assert!(b < 100, "Blue channel should be low for ERROR status");
        } else {
            panic!("STATUS_ERROR should be an Rgb color");
        }
    }

    #[test]
    fn test_status_warn_is_yellowish() {
        if let Color::Rgb(r, g, b) = theme::STATUS_WARN {
            assert!(r > 150, "Red channel should be high for WARN status");
            assert!(g > 150, "Green channel should be high for WARN status");
            assert!(r > b && g > b, "Yellow means high red+green, low blue");
        } else {
            panic!("STATUS_WARN should be an Rgb color");
        }
    }

    #[test]
    fn test_render_message_block_does_not_panic() {
        let backend = TestBackend::new(40, 10);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|f| {
                render_message_block(f, Rect::new(0, 0, 40, 10), "Test", "Hello world", false);
            })
            .unwrap();
    }

    #[test]
    fn test_render_message_block_error_style() {
        let backend = TestBackend::new(40, 10);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|f| {
                render_message_block(f, Rect::new(0, 0, 40, 10), "Error", "Oops", true);
            })
            .unwrap();
    }

    #[test]
    fn test_render_status_line_does_not_panic() {
        let backend = TestBackend::new(30, 1);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|f| {
                render_status_line(f, Rect::new(0, 0, 30, 1), "OK", true);
            })
            .unwrap();
        terminal
            .draw(|f| {
                render_status_line(f, Rect::new(0, 0, 30, 1), "Idle", false);
            })
            .unwrap();
    }

    #[test]
    fn test_render_chat_area_empty() {
        let backend = TestBackend::new(40, 10);
        let mut terminal = Terminal::new(backend).unwrap();
        let app = App::new();
        terminal
            .draw(|f| {
                render_chat_area(f, Rect::new(0, 0, 40, 10), &app);
            })
            .unwrap();
    }

    #[test]
    fn test_render_chat_area_with_messages() {
        let backend = TestBackend::new(40, 10);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = App::new();
        app.add_message("user".to_string(), "hello".to_string(), true);
        app.add_message("assistant".to_string(), "hi there".to_string(), false);
        terminal
            .draw(|f| {
                render_chat_area(f, Rect::new(0, 0, 40, 10), &app);
            })
            .unwrap();
    }

    #[test]
    fn test_render_input_box() {
        let backend = TestBackend::new(40, 3);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = App::new();
        app.input = "test".to_string();
        app.cursor_pos = 2;
        terminal
            .draw(|f| {
                render_input_box(f, Rect::new(0, 0, 40, 3), &app);
            })
            .unwrap();
    }

    #[test]
    fn test_render_tab_bar() {
        let backend = TestBackend::new(40, 3);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|f| {
                render_tab_bar(f, Rect::new(0, 0, 40, 3), AppTab::Chat);
            })
            .unwrap();
    }

    #[test]
    fn test_render_help() {
        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|f| {
                render_help(f, Rect::new(0, 0, 80, 24));
            })
            .unwrap();
    }

    #[test]
    fn test_render_tools_tab() {
        let backend = TestBackend::new(40, 20);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|f| {
                render_tools_tab(f, Rect::new(0, 0, 40, 20));
            })
            .unwrap();
    }

    #[test]
    fn test_render_settings_tab() {
        let backend = TestBackend::new(40, 20);
        let mut terminal = Terminal::new(backend).unwrap();
        let cfg = Config::default();
        let profile = AwakeningProfile::default();
        terminal
            .draw(|f| {
                render_settings_tab(f, Rect::new(0, 0, 40, 20), &cfg, &profile);
            })
            .unwrap();
    }

    #[test]
    fn test_centered_rect() {
        let r = Rect::new(0, 0, 100, 100);
        let centered = centered_rect(60, 70, r);
        assert!(centered.width <= 60);
        assert!(centered.height <= 70);
        assert!(centered.x >= 19 && centered.x <= 21);
        assert!(centered.y >= 14 && centered.y <= 16);
    }


}
