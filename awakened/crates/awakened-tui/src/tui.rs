use anyhow::Result;
use crossterm::{
    event::{
        self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind,
        KeyModifiers,
    },
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout},
    Terminal,
};
use std::io;
use std::sync::Arc;
use std::time::Duration;
use sysinfo::System;
use tokio::sync::{mpsc, Mutex};

use awakened_config::{AwakeningProfile, Config};
use awakened_core::{Runtime, TurnStreamMsg, TurnUiEvent};

use crate::app::{App, AppTab};
use crate::commands::{self};
use crate::palette;
use crate::widgets;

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

/// Terminal UI — builds [`Runtime`] lazily on first agent turn for faster cold start.
pub struct Tui {
    config: Arc<Config>,
    profile: AwakeningProfile,
    runtime: Arc<Mutex<Option<Arc<Runtime>>>>,
    pending_rx: Option<mpsc::UnboundedReceiver<TurnStreamMsg>>,
    input_rx: Option<mpsc::UnboundedReceiver<Event>>,
    sys: System,
}

impl Tui {
    pub async fn new(config: Config) -> Result<Self> {
        let profile = AwakeningProfile::load_default()
            .map_err(|e| anyhow::anyhow!("awakening profile: {}", e))?;
        let mut sys = System::new_all();
        sys.refresh_all();
        Ok(Self {
            config: Arc::new(config),
            profile,
            runtime: Arc::new(Mutex::new(None)),
            pending_rx: None,
            input_rx: None,
            sys,
        })
    }

    async fn ensure_runtime(&self) -> Result<Arc<Runtime>> {
        let mut slot = self.runtime.lock().await;
        if let Some(rt) = slot.as_ref() {
            return Ok(rt.clone());
        }
        let rt = Arc::new(
            Runtime::new((*self.config).clone())
                .await
                .map_err(|e| anyhow::anyhow!("{}", e))?,
        );
        *slot = Some(rt.clone());
        Ok(rt)
    }

    pub async fn shutdown(&self) -> anyhow::Result<()> {
        let slot = self.runtime.lock().await;
        if let Some(rt) = slot.as_ref() {
            rt.shutdown()
                .await
                .map_err(|e| anyhow::anyhow!("{}", e))?;
        }
        Ok(())
    }

    pub async fn run(&mut self) -> Result<()> {
        let original_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |panic_info| {
            let _ = disable_raw_mode();
            let mut stdout = io::stdout();
            let _ = execute!(stdout, LeaveAlternateScreen, DisableMouseCapture);
            original_hook(panic_info);
        }));

        enable_raw_mode()?;
        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
        let backend = CrosstermBackend::new(stdout);
        let mut terminal = Terminal::new(backend)?;

        let mut app = App::new();

        let result = self.event_loop(&mut terminal, &mut app).await;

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
        self.input_rx = Some(spawn_input_task());
        let mut needs_draw = true;
        let mut tick = tokio::time::interval(Duration::from_millis(16));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut sys_accum = Duration::ZERO;

        loop {
            tick.tick().await;

            // Drain crossterm input (non-blocking)
            let mut input_batch = Vec::new();
            if let Some(input_rx) = &mut self.input_rx {
                while let Ok(event) = input_rx.try_recv() {
                    input_batch.push(event);
                }
            }
            for event in input_batch {
                if self.handle_event(terminal, app, event).await? {
                    return Ok(());
                }
                needs_draw = true;
            }

            // Drain turn stream
            if let Some(rx) = &mut self.pending_rx {
                loop {
                    match rx.try_recv() {
                        Ok(msg) => {
                            let done = matches!(&msg, TurnStreamMsg::Finished(_));
                            Self::apply_stream_msg(app, msg);
                            needs_draw = true;
                            if done {
                                self.pending_rx = None;
                                break;
                            }
                        }
                        Err(mpsc::error::TryRecvError::Empty) => break,
                        Err(mpsc::error::TryRecvError::Disconnected) => {
                            self.pending_rx = None;
                            break;
                        }
                    }
                }
            }

            sys_accum += Duration::from_millis(16);
            if sys_accum >= Duration::from_secs(1) {
                self.sys.refresh_cpu_usage();
                self.sys.refresh_memory();
                sys_accum = Duration::ZERO;
                needs_draw = true;
            }

            if needs_draw {
                self.draw_frame(terminal, app)?;
                needs_draw = false;
            }
        }
    }

    fn apply_stream_msg(app: &mut App, msg: TurnStreamMsg) {
        match msg {
            TurnStreamMsg::Ui(TurnUiEvent::AssistantDelta(s)) => {
                if !s.is_empty() {
                    app.append_assistant_delta(&s);
                }
            }
            TurnStreamMsg::Ui(TurnUiEvent::ToolStart {
                id,
                name,
                args_preview,
            }) => {
                app.upsert_tool_card_start(&id, &name, &args_preview);
            }
            TurnStreamMsg::Ui(TurnUiEvent::ToolFinished {
                id,
                ok,
                output_preview,
            }) => {
                app.finalize_tool_card(&id, ok, &output_preview);
            }
            TurnStreamMsg::Finished(Ok(s)) => {
                app.finalize_assistant_turn(&s);
                app.set_status("Turn completed".to_string());
                app.turn_in_progress = false;
            }
            TurnStreamMsg::Finished(Err(e)) => {
                app.add_message("error".to_string(), e, false);
                app.set_status("Turn failed".to_string());
                app.turn_in_progress = false;
            }
        }
    }

    fn draw_frame(
        &self,
        terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
        app: &App,
    ) -> Result<()> {
        let cfg = &*self.config;
        let profile = &self.profile;
        let version = env!("CARGO_PKG_VERSION");
        let provider = cfg.agent.provider.as_str();
        let model = cfg.agent.model.as_str();

        terminal.draw(|f| {
            let size = f.size();
            let outer = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Length(1),
                    Constraint::Min(3),
                    Constraint::Length(3),
                    Constraint::Length(1),
                ])
                .split(size);

            widgets::render_tab_bar(f, outer[0], app.current_tab);

            let content_area = outer[1];
            match app.current_tab {
                AppTab::Chat => widgets::render_chat_area(f, content_area, app),
                AppTab::Settings => widgets::render_settings_tab(f, content_area, cfg, profile),
            }

            if app.current_tab == AppTab::Chat {
                widgets::render_input_box(f, outer[2], app);
            }

            let cpu_usage = self.sys.global_cpu_info().cpu_usage();
            let mem_used_mb = self.sys.used_memory() / 1_048_576;
            let mem_total_mb = self.sys.total_memory() / 1_048_576;
            widgets::render_status_bar(
                f,
                outer[3],
                app,
                cpu_usage,
                mem_used_mb,
                mem_total_mb,
                version,
                provider,
                model,
            );

            if app.show_help {
                widgets::render_help(f, size);
            }
            if app.show_slash_palette {
                palette::render_slash_palette(f, size, &app.slash_filter, app.slash_palette_index);
            }
        })?;
        Ok(())
    }

    async fn handle_event(
        &mut self,
        _terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
        app: &mut App,
        event: Event,
    ) -> Result<bool> {
        match event {
            Event::Key(key) if key.kind == KeyEventKind::Press => {
                if app.show_slash_palette {
                    return Ok(self.handle_palette_keys(app, key));
                }
                if key.modifiers.contains(KeyModifiers::CONTROL) {
                    match key.code {
                        KeyCode::Char('c') => return Ok(true),
                        KeyCode::Char('l') => {
                            app.clear();
                            app.set_status("Chat cleared".to_string());
                            return Ok(false);
                        }
                        KeyCode::Char('u') => {
                            app.input.clear();
                            app.cursor_pos = 0;
                            return Ok(false);
                        }
                        KeyCode::Home => {
                            app.scroll_to_top();
                            return Ok(false);
                        }
                        KeyCode::End => {
                            app.scroll_to_bottom();
                            return Ok(false);
                        }
                        _ => {}
                    }
                }

                if app.show_help {
                    app.show_help = false;
                    return Ok(false);
                }

                match key.code {
                    KeyCode::Esc | KeyCode::Char('q') => return Ok(true),
                    KeyCode::Char('?') | KeyCode::F(1) => {
                        app.show_help = !app.show_help;
                    }
                    KeyCode::Tab => {
                        app.current_tab = app.current_tab.next();
                    }
                    KeyCode::BackTab => {
                        app.current_tab = app.current_tab.prev();
                    }
                    KeyCode::Up if app.current_tab == AppTab::Chat => {
                        app.scroll_up(1);
                    }
                    KeyCode::Down if app.current_tab == AppTab::Chat => {
                        app.scroll_down(1);
                    }
                    KeyCode::PageUp => app.scroll_up(5),
                    KeyCode::PageDown => app.scroll_down(5),
                    KeyCode::Enter
                        if !app.input.is_empty()
                            && !app.turn_in_progress
                            && app.current_tab == AppTab::Chat =>
                    {
                        let raw = app.input.trim();
                        if raw.starts_with('/') {
                            let parts: Vec<&str> = raw.split_whitespace().collect();
                            let cmd = parts[0];
                            if let Some((_, sc, _)) = commands::SLASH_COMMANDS
                                .iter()
                                .find(|(name, _, _)| *name == cmd)
                            {
                                app.input.clear();
                                app.cursor_pos = 0;
                                if commands::dispatch(*sc, app) {
                                    return Ok(true);
                                }
                                return Ok(false);
                            }
                        }

                        let prompt = app.input.clone();
                        app.add_message("user".to_string(), prompt.clone(), true);
                        app.input.clear();
                        app.cursor_pos = 0;
                        app.turn_in_progress = true;

                        let runtime = self.ensure_runtime().await?.clone();
                        let (tx, rx) = mpsc::unbounded_channel();
                        self.pending_rx = Some(rx);
                        let tx_run = tx.clone();
                        tokio::spawn(async move {
                            runtime.run_turn_with_stream(&prompt, &tx_run).await;
                        });
                    }
                    KeyCode::Left => app.move_cursor_left(),
                    KeyCode::Right => app.move_cursor_right(),
                    KeyCode::Home => {
                        if key.modifiers.contains(KeyModifiers::CONTROL) {
                            app.scroll_to_top();
                        } else {
                            app.go_to_start();
                        }
                    }
                    KeyCode::End => {
                        if key.modifiers.contains(KeyModifiers::CONTROL) {
                            app.scroll_to_bottom();
                        } else {
                            app.go_to_end();
                        }
                    }
                    KeyCode::Delete => app.delete_char(),
                    KeyCode::Backspace => app.backspace(),
                    KeyCode::Char(c) => {
                        self.handle_char_input(app, c)?;
                    }
                    _ => {}
                }
            }
            Event::Resize(_, _) => {}
            _ => {}
        }
        Ok(false)
    }

    fn handle_char_input(&mut self, app: &mut App, c: char) -> Result<()> {
        let col = app.input.chars().count();
        if app.current_tab == AppTab::Chat && c == '/' && col == 0 {
            app.show_slash_palette = true;
            app.slash_filter = "/".to_string();
            app.slash_palette_index = 0;
            app.insert_char(c);
            return Ok(());
        }
        app.insert_char(c);
        if app.show_slash_palette {
            app.slash_filter = app.input.clone();
            app.slash_palette_index =
                palette::clamp_selection(&app.slash_filter, app.slash_palette_index);
        }
        Ok(())
    }

    fn handle_palette_keys(&mut self, app: &mut App, key: crossterm::event::KeyEvent) -> bool {
        match key.code {
            KeyCode::Esc => {
                app.show_slash_palette = false;
                false
            }
            KeyCode::Up => {
                if app.slash_palette_index > 0 {
                    app.slash_palette_index -= 1;
                }
                false
            }
            KeyCode::Down => {
                app.slash_palette_index = app.slash_palette_index.saturating_add(1);
                app.slash_palette_index =
                    palette::clamp_selection(&app.slash_filter, app.slash_palette_index);
                false
            }
            KeyCode::Enter => {
                if let Some(cmd) =
                    palette::selected_cmd(&app.slash_filter, app.slash_palette_index)
                {
                    app.show_slash_palette = false;
                    app.input.clear();
                    app.cursor_pos = 0;
                    commands::dispatch(cmd, app)
                } else {
                    false
                }
            }
            KeyCode::Backspace => {
                app.backspace();
                app.slash_filter = app.input.clone();
                if !app.input.starts_with('/') {
                    app.show_slash_palette = false;
                }
                app.slash_palette_index =
                    palette::clamp_selection(&app.slash_filter, app.slash_palette_index);
                false
            }
            KeyCode::Char(c) => {
                self.handle_char_input(app, c).unwrap_or(());
                false
            }
            _ => false,
        }
    }
}
