//! Fuzzy model picker overlay (nucleo matcher).

use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, List, ListItem, Paragraph};
use ratatui::Frame;

use crate::app::App;
use crate::widgets::theme;

pub fn render(f: &mut Frame, area: Rect, app: &App) {
    let block = Block::default()
        .borders(Borders::ALL)
        .title(" Select model ")
        .border_style(Style::default().fg(theme::ACCENT_PRIMARY));
    let inner = block.inner(area);
    f.render_widget(Clear, area);
    f.render_widget(block, area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(3)])
        .split(inner);

    let hint = Paragraph::new(Line::from(vec![
        Span::styled("Filter: ", Style::default().fg(theme::FG_SECONDARY)),
        Span::styled(
            &app.model_picker_filter,
            Style::default().fg(theme::FG_PRIMARY),
        ),
        Span::styled(
            "  ↑/↓ navigate  Enter apply  Esc close",
            Style::default().fg(theme::FG_MUTED),
        ),
    ]))
    .alignment(Alignment::Left);
    f.render_widget(hint, chunks[0]);

    let idxs = app.filtered_model_indices();
    let items: Vec<ListItem> = idxs
        .iter()
        .enumerate()
        .map(|(row, &mi)| {
            let name = app.model_picker_candidates[mi].clone();
            let style = if row == app.model_picker_index {
                Style::default()
                    .fg(theme::BG_DARK)
                    .bg(theme::ACCENT_PRIMARY)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme::FG_PRIMARY)
            };
            ListItem::new(Line::from(Span::styled(name, style)))
        })
        .collect();
    let list = List::new(items).block(Block::default().borders(Borders::NONE));
    f.render_widget(list, chunks[1]);
}
