//! Modal permission UI (stub wiring) — Section 3.7.

use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph, Wrap},
    Frame,
};

use crate::app::App;

use super::theme;

const BTNS: [&str; 4] = [
    " Allow ",
    " Allow session ",
    " Deny ",
    " Always allow ",
];

pub fn render(f: &mut Frame, screen: Rect, app: &App) {
    if !app.show_permission_dialog {
        return;
    }
    let area = centered_rect(70, 45, screen);
    f.render_widget(Clear, area);

    let block = Block::default()
        .title(" Permission ")
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme::TOOL_BORDER))
        .style(Style::default().bg(theme::CODE_BG));

    let inner = block.inner(area);
    f.render_widget(block, area);

    let warn = Line::from(vec![
        Span::styled(" ⚠  ", Style::default().fg(theme::PERMISSION_WARN)),
        Span::styled(
            format!("Tool: {}", app.permission_tool),
            Style::default()
                .fg(theme::FG_PRIMARY)
                .add_modifier(Modifier::BOLD),
        ),
    ]);

    let cmd = Line::from(vec![
        Span::styled(" Command:\n", Style::default().fg(theme::FG_SECONDARY)),
        Span::styled(
            app.permission_summary.clone(),
            Style::default().fg(theme::FG_PRIMARY),
        ),
    ]);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(3),
            Constraint::Min(2),
            Constraint::Length(1),
        ])
        .split(inner);

    f.render_widget(Paragraph::new(warn), chunks[0]);
    f.render_widget(
        Paragraph::new(cmd).wrap(Wrap { trim: false }),
        chunks[1],
    );

    let note = Line::from(Span::styled(
        "This may be destructive. Review before Allow.",
        Style::default().fg(theme::FG_SECONDARY),
    ));
    f.render_widget(Paragraph::new(note).wrap(Wrap { trim: false }), chunks[2]);

    let btn_areas = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Ratio(1, 4),
            Constraint::Ratio(1, 4),
            Constraint::Ratio(1, 4),
            Constraint::Ratio(1, 4),
        ])
        .split(chunks[3]);

    for (i, (a, label)) in btn_areas.iter().zip(BTNS.iter()).enumerate() {
        let sel = i == app.permission_selected;
        let st = if sel {
            Style::default()
                .fg(theme::STATUS_BAR_BG)
                .bg(theme::ACCENT_PRIMARY)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme::FG_PRIMARY)
        };
        let p = Paragraph::new(Span::styled(*label, st)).alignment(Alignment::Center);
        f.render_widget(p, *a);
    }
}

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
