//! Bottom hint line (^C interrupt …) — Section 3.10.

use ratatui::{
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};

use crate::app::App;

use super::theme;

/// Context-sensitive one-line key hints.
pub fn render(f: &mut Frame, area: Rect, app: &App) {
    let text: &'static str = if app.show_permission_dialog {
        " Tab focus · Enter choose · Esc deny "
    } else if app.show_slash_palette {
        " ↑/↓ select · Enter run · Esc close "
    } else if app.show_model_picker {
        " ↑/↓ model · Enter apply · Esc close · type filter "
    } else if app.show_provider_wizard {
        " ↑/↓ provider · Enter continue · Esc cancel "
    } else if app.turn_in_progress {
        " ^C interrupt   ^L clear   esc cancel "
    } else {
        " ^C interrupt   ^L clear   ^S stash   /commands   @files   Tab tabs "
    };

    let line = Line::from(Span::styled(
        text,
        Style::default().fg(theme::HINT_TEXT).bg(theme::STATUS_BAR_BG),
    ));
    f.render_widget(
        Paragraph::new(line).style(Style::default().bg(theme::STATUS_BAR_BG)),
        area,
    );
}
