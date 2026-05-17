//! Minimal `/provider` wizard — writes [`AwakeningProfile`] via `save_default`.

use ratatui::layout::{Alignment, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};
use ratatui::Frame;

use awakened_config::AwakeningProfile;

use crate::widgets::theme;

pub const PROVIDER_IDS: &[&str] = &[
    "anthropic",
    "openai",
    "gemini",
    "groq",
    "ollama",
    "openrouter",
    "deepseek",
];

pub fn render(f: &mut Frame, area: Rect, _profile: &AwakeningProfile, step: u8, choice: usize) {
    f.render_widget(Clear, area);
    let block = Block::default()
        .borders(Borders::ALL)
        .title(" Provider setup ")
        .border_style(Style::default().fg(theme::ACCENT_PRIMARY));
    let inner = block.inner(area);
    f.render_widget(block, area);

    if step == 0 {
        let lines: Vec<Line> = PROVIDER_IDS
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let mark = if i == choice { "●" } else { "○" };
                let style = if i == choice {
                    Style::default()
                        .fg(theme::ACCENT_PRIMARY)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(theme::FG_PRIMARY)
                };
                Line::from(vec![
                    Span::styled(format!("{mark} ", mark = mark), style),
                    Span::styled((*p).to_string(), style),
                ])
            })
            .collect();
        let p = Paragraph::new(lines)
            .alignment(Alignment::Left)
            .block(
                Block::default().title("Select provider (Enter continue, Esc cancel)"),
            );
        f.render_widget(p, inner);
        return;
    }

    let sel = PROVIDER_IDS.get(choice).copied().unwrap_or("anthropic");
    let lines = vec![
        Line::from(Span::styled(
            format!("Provider: {sel}"),
            Style::default().fg(theme::FG_PRIMARY),
        )),
        Line::from(Span::styled(
            format!("Path: {}", AwakeningProfile::default_path().display()),
            Style::default().fg(theme::FG_SECONDARY),
        )),
        Line::from(""),
        Line::from(Span::styled(
            "Enter = save defaultProvider (edit API keys in JSON after).",
            Style::default().fg(theme::FG_MUTED),
        )),
    ];
    let p = Paragraph::new(lines).alignment(Alignment::Left);
    f.render_widget(p, inner);
}
