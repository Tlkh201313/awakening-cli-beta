//! Rounded tool-call cards (OpenClaude-style) for chat rows with `role == "tool"`.

use ratatui::style::{Modifier, Style};
use ratatui::symbols::border;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders};

use crate::app::Message;
use crate::widgets::theme;

const SPINNER: &[&str] = &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

/// Build multi-line `Text` for a tool card from [`Message::content`] (set by `App` tool helpers).
pub fn tool_card_lines(msg: &Message, tick: usize) -> Vec<Line<'static>> {
    if msg.role != "tool" {
        return Vec::new();
    }
    let spin = SPINNER[tick % SPINNER.len()];
    let header_line = msg.content.lines().next().unwrap_or("tool").to_string();

    let mut out = Vec::new();
    let mut header_spans = vec![
        Span::styled("╭─ ", Style::default().fg(theme::TOOL_BORDER)),
    ];
    if msg.streaming {
        header_spans.push(Span::styled(
            format!("{spin} "),
            Style::default().fg(theme::RUNNING_SPINNER),
        ));
    }
    header_spans.push(Span::styled(
        header_line,
        Style::default()
            .fg(theme::ACCENT_SECONDARY)
            .add_modifier(Modifier::BOLD),
    ));
    header_spans.push(Span::styled(" ─╮", Style::default().fg(theme::TOOL_BORDER)));
    out.push(Line::from(header_spans));

    for line in msg.content.lines().skip(1) {
        out.push(Line::from(vec![
            Span::styled("│ ", Style::default().fg(theme::TOOL_BORDER)),
            Span::styled(line.to_string(), Style::default().fg(theme::FG_PRIMARY)),
            Span::styled(" │", Style::default().fg(theme::TOOL_BORDER)),
        ]));
    }
    out.push(Line::from(Span::styled(
        "╰────────────────────────────────────────╯",
        Style::default().fg(theme::TOOL_BORDER),
    )));
    out
}

/// Draw a bordered tool card into `area` (used by tests / future layout).
pub fn render_tool_card(area: ratatui::layout::Rect, buf: &mut ratatui::buffer::Buffer, msg: &Message) {
    use ratatui::widgets::Widget;
    let block = Block::default()
        .borders(Borders::ALL)
        .border_set(border::ROUNDED)
        .border_style(Style::default().fg(theme::TOOL_BORDER))
        .title(format!(
            " {} ",
            msg.content.lines().next().unwrap_or("tool")
        ));
    block.render(area, buf);
}
