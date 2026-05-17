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
    /// Monotonic counter for spinner / lightweight animations.
    ui_tick: u64,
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
            ui_tick: 0,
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
        if let Ok(msgs) = crate::sessions::load_default() {
            if !msgs.is_empty() {
                app.messages = msgs;
                app.scroll_to_bottom();
            }
        }

        let result = self.event_loop(&mut terminal, &mut app).await;

        let _ = crate::sessions::save_default(&app.messages);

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
            self.ui_tick = self.ui_tick.wrapping_add(1);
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
            TurnStreamMsg::Ui(TurnUiEvent::Usage {
                prompt_tokens,
                completion_tokens,
                total_tokens,
            }) => {
                app.record_usage(prompt_tokens, completion_tokens, total_tokens);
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
        let model = app
            .status_bar_model
            .as_deref()
            .unwrap_or(cfg.agent.model.as_str());

        let tick = self.ui_tick;
        terminal.draw(|f| {
            let size = f.size();
            let root = crate::layout::split_root(size);

            widgets::render_top_status_bar(f, root.status, app, model);

            widgets::render_tab_bar(f, root.tabs, app.current_tab);

            match app.current_tab {
                AppTab::Chat => widgets::render_chat_area(f, root.transcript, app, tick),
                AppTab::Settings => widgets::render_settings_tab(f, root.transcript, cfg, profile),
            }

            if app.current_tab == AppTab::Chat {
                widgets::render_input_box(f, root.input, app);
            } else {
                f.render_widget(
                    ratatui::widgets::Paragraph::new("(Settings — switch to Chat tab for input)")
                        .style(
                            ratatui::style::Style::default()
                                .fg(crate::widgets::theme::FG_SECONDARY),
                        ),
                    root.input,
                );
            }

            widgets::keybinding_bar::render(f, root.hints, app);

            if app.show_help {
                widgets::render_help(f, size);
            }
            if app.show_model_picker {
                widgets::model_picker::render(f, size, app);
            }
            if app.show_provider_wizard {
                widgets::provider_wizard::render(
                    f,
                    size,
                    profile,
                    app.provider_wizard_step,
                    app.provider_wizard_choice,
                );
            }
            if app.show_slash_palette {
                palette::render_slash_palette(f, size, &app.slash_filter, app.slash_palette_index);
            }
            if app.show_permission_dialog {
                widgets::permission_dialog::render(f, size, app);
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
                if app.show_permission_dialog {
                    return Ok(self.handle_permission_keys(app, key).await?);
                }
                if app.show_provider_wizard {
                    return Ok(self.handle_provider_wizard_keys(app, key).await?);
                }
                if app.show_model_picker {
                    return Ok(self.handle_model_picker_keys(app, key).await?);
                }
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
                        KeyCode::Char('b') => {
                            app.set_status(
                                "Background shell: not implemented (Ctrl+B)".to_string(),
                            );
                            return Ok(false);
                        }
                        KeyCode::Char('s') => {
                            app.set_status("^S stash input: stub".to_string());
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
                            if let Some(sc) = commands::parse_slash_command(raw) {
                                app.input.clear();
                                app.cursor_pos = 0;
                                if commands::dispatch(sc, app, self.config.agent.provider.as_str()) {
                                    return Ok(true);
                                }
                                return Ok(false);
                            }
                            let token = raw.split_whitespace().next().unwrap_or(raw);
                            app.set_status(format!("Unknown slash command: {token}"));
                            app.input.clear();
                            app.cursor_pos = 0;
                            return Ok(false);
                        }

                        let prompt = app.input.clone();
                        app.add_message("user".to_string(), prompt.clone(), true);
                        app.input.clear();
                        app.cursor_pos = 0;
                        app.turn_in_progress = true;

                        let runtime = self.ensure_runtime().await?.clone();
                        app.tool_count = runtime.tools().lock().await.list().len();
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
                    commands::dispatch(cmd, app, self.config.agent.provider.as_str())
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

    async fn handle_permission_keys(
        &self,
        app: &mut App,
        key: crossterm::event::KeyEvent,
    ) -> Result<bool> {
        match key.code {
            KeyCode::Esc => {
                app.close_permission();
                app.set_status("Permission denied".to_string());
            }
            KeyCode::Tab | KeyCode::Right => {
                app.permission_selected = (app.permission_selected + 1) % 4;
            }
            KeyCode::Left => {
                app.permission_selected = (app.permission_selected + 3) % 4;
            }
            KeyCode::Enter => {
                let msg = match app.permission_selected {
                    0 => "Allowed (stub — not persisted)",
                    1 => "Allowed for session (stub)",
                    2 => "Denied",
                    _ => "Always allow (stub — not persisted)",
                };
                app.close_permission();
                app.set_status(msg.to_string());
            }
            _ => {}
        }
        Ok(false)
    }

    async fn handle_provider_wizard_keys(
        &mut self,
        app: &mut App,
        key: crossterm::event::KeyEvent,
    ) -> Result<bool> {
        use crate::widgets::provider_wizard::PROVIDER_IDS;
        match key.code {
            KeyCode::Esc => {
                app.show_provider_wizard = false;
                app.provider_wizard_step = 0;
            }
            KeyCode::Up => {
                app.provider_wizard_choice = app.provider_wizard_choice.saturating_sub(1);
            }
            KeyCode::Down => {
                if app.provider_wizard_choice + 1 < PROVIDER_IDS.len() {
                    app.provider_wizard_choice += 1;
                }
            }
            KeyCode::Enter => {
                if app.provider_wizard_step == 0 {
                    app.provider_wizard_step = 1;
                } else {
                    let pid = PROVIDER_IDS
                        .get(app.provider_wizard_choice)
                        .copied()
                        .unwrap_or("anthropic")
                        .to_string();
                    self.profile.default_provider = Some(pid.clone());
                    match self.profile.save_default() {
                        Ok(()) => app.set_status(format!(
                            "Saved ~/.awakening.json defaultProvider={pid}"
                        )),
                        Err(e) => app.set_status(format!("Save failed: {}", e)),
                    }
                    app.show_provider_wizard = false;
                    app.provider_wizard_step = 0;
                }
            }
            _ => {}
        }
        Ok(false)
    }

    async fn handle_model_picker_keys(
        &mut self,
        app: &mut App,
        key: crossterm::event::KeyEvent,
    ) -> Result<bool> {
        match key.code {
            KeyCode::Esc => {
                app.show_model_picker = false;
            }
            KeyCode::Up => {
                if app.model_picker_index > 0 {
                    app.model_picker_index -= 1;
                }
            }
            KeyCode::Down => {
                let max = app.filtered_model_indices().len().saturating_sub(1);
                if app.model_picker_index < max {
                    app.model_picker_index += 1;
                }
            }
            KeyCode::Enter => {
                if let Some(id) = app.selected_model_id() {
                    let idc = id.clone();
                    app.status_bar_model = Some(idc.clone());
                    let rt = self.ensure_runtime().await?;
                    rt.set_session_model(Some(id));
                    app.show_model_picker = false;
                    app.set_status(format!("Model → {idc}"));
                }
            }
            KeyCode::Char(c) => {
                app.model_picker_filter.push(c);
                app.model_picker_index = 0;
            }
            KeyCode::Backspace => {
                app.model_picker_filter.pop();
                app.model_picker_index = 0;
            }
            _ => {}
        }
        Ok(false)
    }
}
