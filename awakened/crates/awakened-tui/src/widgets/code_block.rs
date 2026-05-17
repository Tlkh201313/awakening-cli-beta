//! Syntax-highlighted fenced ``` blocks (split on triple backticks + syntect).

use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use syntect::easy::HighlightLines;
use syntect::highlighting::ThemeSet;
use syntect::parsing::SyntaxSet;

use crate::widgets::theme;

const CODE_BG: ratatui::style::Color = ratatui::style::Color::Rgb(30, 30, 30);

pub fn markdown_to_lines(src: &str) -> Vec<Line<'static>> {
    let ss = SyntaxSet::load_defaults_newlines();
    let ts = ThemeSet::load_defaults();
    let theme = &ts.themes["base16-ocean.dark"];
    let mut out: Vec<Line<'static>> = Vec::new();

    for (i, segment) in src.split("```").enumerate() {
        if i % 2 == 0 {
            if segment.trim().is_empty() {
                continue;
            }
            for line in segment.lines() {
                out.push(Line::from(Span::styled(
                    line.to_string(),
                    Style::default().fg(theme::FG_PRIMARY),
                )));
            }
            continue;
        }

        let mut lines = segment.lines();
        let lang = lines.next().unwrap_or("").trim();
        let code: String = lines.collect::<Vec<_>>().join("\n");
        let syn = ss
            .find_syntax_by_token(lang)
            .unwrap_or_else(|| ss.find_syntax_plain_text());
        let mut hi = HighlightLines::new(syn, theme);
        let label = if lang.is_empty() { "code" } else { lang };
        out.push(Line::from(vec![Span::styled(
            format!("┌─ {label} ─"),
            Style::default()
                .fg(theme::FG_SECONDARY)
                .bg(CODE_BG)
                .add_modifier(Modifier::BOLD),
        )]));
        for line in code.lines() {
            if line.is_empty() {
                out.push(Line::default());
                continue;
            }
            if let Ok(ranges) = hi.highlight_line(line, &ss) {
                let mut spans: Vec<Span> = Vec::new();
                for (style, txt) in ranges {
                    spans.push(Span::styled(
                        txt.to_string(),
                        syntect_style(style, CODE_BG),
                    ));
                }
                out.push(Line::from(spans));
            }
        }
        out.push(Line::from(Span::styled(
            "└──────────",
            Style::default().fg(theme::FG_SECONDARY).bg(CODE_BG),
        )));
    }

    if out.is_empty() {
        out.push(Line::from(Span::styled(
            src.to_string(),
            Style::default().fg(theme::FG_PRIMARY),
        )));
    }
    out
}

fn syntect_style(
    style: syntect::highlighting::Style,
    bg: ratatui::style::Color,
) -> Style {
    let mut s = Style::default().bg(bg);
    let c = style.foreground;
    s = s.fg(ratatui::style::Color::Rgb(c.r, c.g, c.b));
    if style
        .font_style
        .contains(syntect::highlighting::FontStyle::BOLD)
    {
        s = s.add_modifier(Modifier::BOLD);
    }
    if style
        .font_style
        .contains(syntect::highlighting::FontStyle::ITALIC)
    {
        s = s.add_modifier(Modifier::ITALIC);
    }
    s
}
