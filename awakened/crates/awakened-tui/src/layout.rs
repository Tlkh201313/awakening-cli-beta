//! Root terminal layout (OpenClaude-style): status, tabs, transcript, input, hints.

use ratatui::layout::{Constraint, Direction, Layout, Rect};

/// Vertical slices for the main TUI chrome.
#[derive(Debug, Clone, Copy)]
pub struct RootLayout {
    pub status: Rect,
    pub tabs: Rect,
    pub transcript: Rect,
    pub input: Rect,
    pub hints: Rect,
}

/// Split `area` into status (1) · tabs (1) · transcript (flex) · input (3) · hints (1).
pub fn split_root(area: Rect) -> RootLayout {
    let v = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(1),
            Constraint::Length(3),
            Constraint::Length(1),
        ])
        .split(area);
    RootLayout {
        status: v[0],
        tabs: v[1],
        transcript: v[2],
        input: v[3],
        hints: v[4],
    }
}
