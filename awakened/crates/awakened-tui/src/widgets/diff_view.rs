//! Colored unified diff lines (similar).

use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use similar::{ChangeTag, TextDiff};

use crate::widgets::theme;

const BG_ADD: ratatui::style::Color = ratatui::style::Color::Rgb(26, 58, 26);
const BG_DEL: ratatui::style::Color = ratatui::style::Color::Rgb(58, 26, 26);
const FG_ADD: ratatui::style::Color = ratatui::style::Color::Rgb(76, 175, 80);
const FG_DEL: ratatui::style::Color = ratatui::style::Color::Rgb(244, 67, 54);

pub fn diff_lines(old: &str, new: &str) -> Vec<Line<'static>> {
    let diff = TextDiff::from_lines(old, new);
    let mut out = Vec::new();
    for change in diff.iter_all_changes() {
        let (sign, bg, fg) = match change.tag() {
            ChangeTag::Delete => ("-", BG_DEL, FG_DEL),
            ChangeTag::Insert => ("+", BG_ADD, FG_ADD),
            ChangeTag::Equal => (" ", theme::BG_DARK, theme::FG_MUTED),
        };
        for line in change.value().lines() {
            out.push(Line::from(vec![
                Span::styled(
                    format!("{sign} ", sign = sign),
                    Style::default().fg(fg).bg(bg).add_modifier(Modifier::BOLD),
                ),
                Span::styled(line.to_string(), Style::default().fg(theme::FG_PRIMARY).bg(bg)),
            ]));
        }
    }
    if out.is_empty() {
        out.push(Line::from("(no diff)"));
    }
    out
}
