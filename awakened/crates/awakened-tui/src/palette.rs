//! Slash-command palette overlay.

use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, List, ListItem, Paragraph},
    Frame,
};

use crate::commands::{filter_commands, SlashCmd};
use crate::widgets::theme;

pub fn palette_area(screen: Rect) -> Rect {
    let w = (screen.width * 3 / 5).max(40).min(screen.width.saturating_sub(4));
    let h = (screen.height * 2 / 5).max(8).min(screen.height.saturating_sub(4));
    let x = screen.x + (screen.width.saturating_sub(w)) / 2;
    let y = screen.y + (screen.height.saturating_sub(h)) / 2;
    Rect::new(x, y, w, h)
}

pub fn render_slash_palette(f: &mut Frame, screen: Rect, filter: &str, selected: usize) {
    let area = palette_area(screen);
    f.render_widget(Clear, area);

    let items: Vec<ListItem> = filter_commands(filter)
        .into_iter()
        .enumerate()
        .map(|(i, (cmd, desc))| {
            let style = if i == selected {
                Style::default()
                    .fg(theme::ACCENT_PRIMARY)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme::FG_PRIMARY)
            };
            let line = Line::from(vec![
                Span::styled(format!(" {:18} ", cmd.label()), style),
                Span::styled(desc, Style::default().fg(theme::FG_SECONDARY)),
            ]);
            ListItem::new(line)
        })
        .collect();

    let block = Block::default()
        .title(" Awakening — commands ")
        .title_alignment(Alignment::Left)
        .borders(Borders::ALL)
        .border_style(theme::ACCENT_SECONDARY);

    let inner = block.inner(area);
    let list = List::new(items).block(block);

    f.render_widget(list, area);

    let hint = Paragraph::new(Line::from(vec![Span::styled(
        "↑/↓ select · Enter run · Esc close",
        Style::default().fg(theme::FG_MUTED),
    )]))
    .alignment(Alignment::Center);

    let hint_area = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0), Constraint::Length(1)])
        .split(inner);
    f.render_widget(hint, hint_area[1]);
}

pub fn clamp_selection(filter: &str, selected: usize) -> usize {
    let n = filter_commands(filter).len();
    if n == 0 {
        0
    } else {
        selected.min(n - 1)
    }
}

pub fn selected_cmd(filter: &str, selected: usize) -> Option<SlashCmd> {
    filter_commands(filter).get(selected).map(|(c, _)| *c)
}
