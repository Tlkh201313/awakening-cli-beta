use ratatui::{
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Wrap},
    Frame,
};

// Design spec palette (from DESIGN_SPEC.md)
pub mod theme {
    use ratatui::style::Color;
    pub const ACCENT_PRIMARY: Color = Color::Rgb(255, 140, 66);
    pub const ACCENT_SECONDARY: Color = Color::Rgb(108, 180, 238);
    pub const FG_PRIMARY: Color = Color::Rgb(232, 232, 236);
    pub const FG_SECONDARY: Color = Color::Rgb(160, 160, 170);
    pub const BG_DARK: Color = Color::Rgb(26, 26, 35);
    pub const BG_SECONDARY: Color = Color::DarkGray;
    pub const STATUS_OK: Color = Color::Rgb(80, 200, 120);
    pub const STATUS_WARN: Color = Color::Rgb(255, 193, 7);
    pub const STATUS_ERROR: Color = Color::Rgb(220, 53, 69);
}

/// Render a message block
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

/// Render a status line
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
