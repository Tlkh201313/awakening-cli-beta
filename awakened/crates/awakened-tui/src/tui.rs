use anyhow::Result;
use crossterm::{
    event::{
        self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, KeyModifiers,
    },
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, Paragraph, Wrap},
    Terminal,
};
use std::io;
use std::sync::Arc;
use std::time::Duration;
use sysinfo::System;
use tokio::sync::mpsc;

use awakened_core::Runtime;

use crate::app::App;
use crate::widgets::theme;

/// Dedicated input task that polls crossterm events on a single blocking thread.
/// Spawns ONCE at TUI startup, not per-frame, avoiding the overhead of creating
/// new blocking tasks every 50ms. Events are sent through an unbounded channel.
///
/// Paste handling: crossterm sends individual Key::Char events for each pasted
/// character, which the event loop handles naturally. IME composition events
/// are also delivered as Key::Char sequences. No special handling is needed
/// for basic paste/IME support in modern crossterm.
fn spawn_input_task() -> mpsc::UnboundedReceiver<Event> {
    let (tx, rx) = mpsc::unbounded_channel();
    std::thread::spawn(move || loop {
        match event::poll(std::time::Duration::from_millis(50)) {
            Ok(true) => match event::read() {
                Ok(event) => {
                    let _ = tx.send(event);
                }
                Err(_) => break,
            },
            Ok(false) => continue,
            Err(_) => break,
        }
    });
    rx
}

/// Terminal UI application
pub struct Tui {
    runtime: Arc<Runtime>,
    pending_rx: Option<mpsc::Receiver<Result<String>>>,
    input_rx: Option<mpsc::UnboundedReceiver<Event>>,
    sys: System,
}

impl Tui {
    pub fn new(runtime: Runtime) -> Result<Self> {
        let mut sys = System::new_all();
        sys.refresh_all();
        Ok(Self {
            runtime: Arc::new(runtime),
            pending_rx: None,
            input_rx: None,
            sys,
        })
    }

    /// Delegate graceful shutdown to the runtime (saves session state)
    pub async fn shutdown(&self) -> anyhow::Result<()> {
        self.runtime
            .shutdown()
            .await
            .map_err(|e| anyhow::anyhow!("{}", e))
    }

    /// Run the TUI event loop
    pub async fn run(&mut self) -> Result<()> {
        // Install panic hook before entering raw mode so any panic
        // during setup or the event loop restores the terminal.
        let original_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |panic_info| {
            let _ = disable_raw_mode();
            let mut stdout = io::stdout();
            let _ = execute!(stdout, LeaveAlternateScreen, DisableMouseCapture);
            original_hook(panic_info);
        }));

        // Setup terminal
        enable_raw_mode()?;
        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
        let backend = CrosstermBackend::new(stdout);
        let mut terminal = Terminal::new(backend)?;

        let mut app = App::new();

        // Run event loop
        let result = self.event_loop(&mut terminal, &mut app).await;

        // Restore terminal -- use .ok() so all cleanup runs even on error
        disable_raw_mode().ok();
        let _ = execute!(
            terminal.backend_mut(),
            LeaveAlternateScreen,
            DisableMouseCapture
        );
        let _ = terminal.show_cursor();

        result
    }

    async fn event_loop(
        &mut self,
        terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
        app: &mut App,
    ) -> Result<()> {
        // Spawn the dedicated input task once at the start of the event loop
        self.input_rx = Some(spawn_input_task());
        let mut needs_draw = true;

        let mut last_sys_refresh = std::time::Instant::now();

        loop {
            // Refresh system stats every 1 second
            if last_sys_refresh.elapsed() > Duration::from_secs(1) {
                self.sys.refresh_cpu_usage();
                self.sys.refresh_memory();
                last_sys_refresh = std::time::Instant::now();
                needs_draw = true;
            }

            // --- Draw ---
            if needs_draw {
                terminal.draw(|f| {
                let chunks = Layout::default()
                    .direction(Direction::Vertical)
                    .margin(1)
                    .constraints(
                        [
                            Constraint::Min(3),
                            Constraint::Length(3),
                            Constraint::Length(1),
                        ]
                        .as_ref(),
                    )
                    .split(f.size());

                // Message history
                let history_items: Vec<ListItem> = app
                    .messages
                    .iter()
                    .map(|msg| {
                        let style = if msg.is_user {
                            Style::default().fg(theme::ACCENT_PRIMARY)
                        } else {
                            Style::default().fg(theme::FG_PRIMARY)
                        };
                        ListItem::new(Line::from(Span::styled(
                            format!("{}: {}", msg.role, msg.content),
                            style,
                        )))
                    })
                    .collect();

                let history = List::new(history_items)
                    .block(Block::default().title("History").borders(Borders::ALL))
                    .highlight_style(Style::default().add_modifier(Modifier::REVERSED));

                f.render_widget(history, chunks[0]);

                // Input field
                let input_text = if app.turn_in_progress {
                    format!("{} [Processing...]", app.input)
                } else {
                    app.input.clone()
                };
                let input = Paragraph::new(input_text)
                    .block(Block::default().title("Input").borders(Borders::ALL))
                    .wrap(Wrap { trim: false });
                f.render_widget(input, chunks[1]);

                // Status bar
                let status_text = if app.turn_in_progress {
                    " ⚡ AGENT RUNNING..."
                } else {
                    " ⏺ READY"
                };
                
                let cpu_usage = self.sys.global_cpu_info().cpu_usage();
                let mem_used_mb = self.sys.used_memory() / 1_048_576;
                let mem_total_mb = self.sys.total_memory() / 1_048_576;
                let hw_text = format!(" CPU: {:.1}% | RAM: {}/{} MB ", cpu_usage, mem_used_mb, mem_total_mb);

                let status_line = Line::from(vec![
                    Span::styled(status_text, Style::default().fg(theme::ACCENT_PRIMARY)),
                    Span::raw(" ".repeat(chunks[2].width.saturating_sub(status_text.len() as u16 + hw_text.len() as u16) as usize)),
                    Span::styled(hw_text, Style::default().fg(theme::FG_SECONDARY)),
                ]);

                let status = Paragraph::new(status_line)
                    .style(Style::default().bg(theme::BG_SECONDARY));
                f.render_widget(status, chunks[2]);
            })?;
                needs_draw = false;
            }

            // --- Check for turn completion (non-blocking) ---
            // Take the receiver out so we avoid borrow conflicts with self.
            if let Some(mut rx) = self.pending_rx.take() {
                match rx.try_recv() {
                    Ok(result) => {
                        // Turn completed -- consume the receiver, don't put it back
                        match result {
                            Ok(response) => {
                                app.add_message("assistant".to_string(), response, false);
                                needs_draw = true;
                            }
                            Err(e) => {
                                app.add_message("error".to_string(), e.to_string(), false);
                                needs_draw = true;
                            }
                        }
                        app.turn_in_progress = false;
                    }
                    Err(mpsc::error::TryRecvError::Disconnected) => {
                        // Sender dropped (task panicked) -- consume the receiver
                        app.add_message(
                            "error".to_string(),
                            "Turn task failed unexpectedly".to_string(),
                            false,
                        );
                        app.turn_in_progress = false;
                        needs_draw = true;
                    }
                    Err(mpsc::error::TryRecvError::Empty) => {
                        // Still running -- put the receiver back
                        self.pending_rx = Some(rx);
                    }
                }
            }

            // --- Poll for terminal events (from dedicated input task) ---
            if let Some(input_rx) = &mut self.input_rx {
                if let Ok(event) = input_rx.try_recv() {
                    match event {
                        Event::Key(key) if key.kind == KeyEventKind::Press => {
                            match key.code {
                                // Ctrl+C quits
                                KeyCode::Char('c')
                                    if key.modifiers.contains(KeyModifiers::CONTROL) =>
                                {
                                    return Ok(());
                                }
                                KeyCode::Esc | KeyCode::Char('q') => {
                                    return Ok(());
                                }
                                KeyCode::Enter if !app.input.is_empty() && !app.turn_in_progress => {
                                    let prompt = app.input.clone();
                                    app.add_message("user".to_string(), prompt.clone(), true);
                                    app.input.clear();
                                    app.turn_in_progress = true;
                                    needs_draw = true;

                                    // Spawn the turn as a background tokio task.
                                    // The runtime uses Arc<Mutex> internally, so cloning
                                    // the Arc<Runtime> is sufficient to share it.
                                    let runtime = self.runtime.clone();
                                    let (tx, rx) = mpsc::channel(1);
                                    tokio::spawn(async move {
                                        let result = runtime
                                            .run_turn(&prompt)
                                            .await
                                            .map_err(|e| anyhow::anyhow!("{}", e));
                                        let _ = tx.send(result).await;
                                    });
                                    self.pending_rx = Some(rx);
                                }
                                KeyCode::Char(c) => {
                                    app.input.push(c);
                                    needs_draw = true;
                                }
                                KeyCode::Backspace => {
                                    app.input.pop();
                                    needs_draw = true;
                                }
                                _ => {}
                            }
                        }
                        Event::Resize(_width, _height) => {
                            // Terminal was resized. The next iteration of the loop
                            // calls terminal.draw() which uses f.size() to get the
                            // new dimensions, so the layout adjusts automatically.
                            needs_draw = true;
                        }
                        _ => {}
                    }
                }
            }
        }
    }
}
