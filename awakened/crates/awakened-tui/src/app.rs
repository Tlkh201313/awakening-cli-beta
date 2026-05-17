use chrono::Utc;

/// Application tabs (Tools surfaced via `/tools` and tool cards in chat).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppTab {
    Chat,
    Settings,
}

impl AppTab {
    pub fn title(&self) -> &'static str {
        match self {
            AppTab::Chat => "Chat",
            AppTab::Settings => "Settings",
        }
    }

    pub fn next(&self) -> Self {
        match self {
            AppTab::Chat => AppTab::Settings,
            AppTab::Settings => AppTab::Chat,
        }
    }

    pub fn prev(&self) -> Self {
        match self {
            AppTab::Chat => AppTab::Settings,
            AppTab::Settings => AppTab::Chat,
        }
    }
}

/// Application state
pub struct App {
    pub input: String,
    pub messages: Vec<Message>,
    pub is_running: bool,
    pub turn_in_progress: bool,
    pub scroll: u16,
    pub cursor_pos: usize,
    pub current_tab: AppTab,
    pub show_help: bool,
    pub status_message: Option<String>,
    pub status_time: Option<std::time::Instant>,
    /// Slash-command palette visible
    pub show_slash_palette: bool,
    pub slash_palette_index: usize,
    pub slash_filter: String,
    /// Count of registered tools (set from runtime when available)
    pub tool_count: usize,
    /// MCP servers loaded (best-effort display)
    pub mcp_server_count: usize,
    /// Session token totals (best-effort from provider usage events).
    pub session_prompt_tokens: u64,
    pub session_completion_tokens: u64,
    pub session_total_tokens: u64,
    /// Status bar model override (set via `/model`).
    pub status_bar_model: Option<String>,
    pub show_model_picker: bool,
    pub model_picker_index: usize,
    pub model_picker_filter: String,
    pub model_picker_candidates: Vec<String>,
    pub show_provider_wizard: bool,
    pub provider_wizard_step: u8,
    pub provider_wizard_choice: usize,
    /// Permission modal (stub — wired from `/permissions`).
    pub show_permission_dialog: bool,
    pub permission_tool: String,
    pub permission_summary: String,
    pub permission_selected: usize,
}

#[derive(Debug, Clone)]
pub struct Message {
    pub role: String,
    pub content: String,
    pub is_user: bool,
    pub timestamp: chrono::DateTime<chrono::Utc>,
    /// Assistant row still receiving deltas
    pub streaming: bool,
    /// Tool card correlation id
    pub tool_call_id: Option<String>,
}

impl Message {
    pub fn plain(role: String, content: String, is_user: bool) -> Self {
        Self {
            role,
            content,
            is_user,
            timestamp: Utc::now(),
            streaming: false,
            tool_call_id: None,
        }
    }
}

impl App {
    pub fn new() -> Self {
        Self {
            input: String::new(),
            messages: Vec::new(),
            is_running: true,
            turn_in_progress: false,
            scroll: 0,
            cursor_pos: 0,
            current_tab: AppTab::Chat,
            show_help: false,
            status_message: None,
            status_time: None,
            show_slash_palette: false,
            slash_palette_index: 0,
            slash_filter: String::new(),
            tool_count: 0,
            mcp_server_count: 0,
            session_prompt_tokens: 0,
            session_completion_tokens: 0,
            session_total_tokens: 0,
            status_bar_model: None,
            show_model_picker: false,
            model_picker_index: 0,
            model_picker_filter: String::new(),
            model_picker_candidates: Vec::new(),
            show_provider_wizard: false,
            provider_wizard_step: 0,
            provider_wizard_choice: 0,
            show_permission_dialog: false,
            permission_tool: String::new(),
            permission_summary: String::new(),
            permission_selected: 0,
        }
    }

    pub fn clear(&mut self) {
        self.messages.clear();
        self.scroll = 0;
    }

    pub fn open_permission_preview(&mut self) {
        self.show_permission_dialog = true;
        self.permission_tool = "Bash".into();
        self.permission_summary = "rm -rf ./build".into();
        self.permission_selected = 0;
    }

    pub fn close_permission(&mut self) {
        self.show_permission_dialog = false;
    }

    pub fn add_message(&mut self, role: String, content: String, is_user: bool) {
        self.messages.push(Message::plain(role, content, is_user));
        self.bump_scroll_bottom();
    }

    fn bump_scroll_bottom(&mut self) {
        if self.messages.len() > 1 {
            self.scroll = self.messages.len().saturating_sub(1) as u16;
        }
    }

    pub fn append_assistant_delta(&mut self, delta: &str) {
        if let Some(last) = self.messages.last_mut() {
            if last.role == "assistant" && last.streaming {
                last.content.push_str(delta);
                self.bump_scroll_bottom();
                return;
            }
        }
        self.messages.push(Message {
            role: "assistant".to_string(),
            content: delta.to_string(),
            is_user: false,
            timestamp: Utc::now(),
            streaming: true,
            tool_call_id: None,
        });
        self.bump_scroll_bottom();
    }

    pub fn finalize_assistant_turn(&mut self, final_text: &str) {
        if let Some(last) = self.messages.last_mut() {
            if last.role == "assistant" && last.streaming {
                last.content = final_text.to_string();
                last.streaming = false;
                return;
            }
        }
        self.add_message("assistant".to_string(), final_text.to_string(), false);
    }

    pub fn upsert_tool_card_start(&mut self, id: &str, name: &str, args_preview: &str) {
        let line = format!("{}  {}", name, args_preview);
        if let Some(m) = self
            .messages
            .iter_mut()
            .find(|m| m.tool_call_id.as_deref() == Some(id))
        {
            m.content = format!("⟳ {}\n{}", name, args_preview);
            m.streaming = true;
            return;
        }
        self.messages.push(Message {
            role: "tool".to_string(),
            content: line,
            is_user: false,
            timestamp: Utc::now(),
            streaming: true,
            tool_call_id: Some(id.to_string()),
        });
        self.bump_scroll_bottom();
    }

    pub fn finalize_tool_card(&mut self, id: &str, ok: bool, output_preview: &str) {
        if let Some(m) = self
            .messages
            .iter_mut()
            .find(|m| m.tool_call_id.as_deref() == Some(id))
        {
            let status = if ok { "ok" } else { "err" };
            m.content = format!("[{}] {}\n{}", status, m.content.lines().next().unwrap_or(""), output_preview);
            m.streaming = false;
        }
    }

    pub fn open_model_picker(&mut self, models: Vec<String>) {
        self.model_picker_candidates = models;
        self.model_picker_filter.clear();
        self.model_picker_index = 0;
        self.show_model_picker = true;
    }

    pub fn filtered_model_indices(&self) -> Vec<usize> {
        let f = self.model_picker_filter.to_lowercase();
        self.model_picker_candidates
            .iter()
            .enumerate()
            .filter(|(_, m)| f.is_empty() || m.to_lowercase().contains(&f))
            .map(|(i, _)| i)
            .collect()
    }

    pub fn selected_model_id(&self) -> Option<String> {
        let idxs = self.filtered_model_indices();
        let pick = idxs.get(self.model_picker_index).copied()?;
        self.model_picker_candidates.get(pick).cloned()
    }

    pub fn record_usage(&mut self, prompt: u32, completion: u32, total: u32) {
        self.session_prompt_tokens += u64::from(prompt);
        self.session_completion_tokens += u64::from(completion);
        self.session_total_tokens += u64::from(total);
    }

    pub fn set_status(&mut self, msg: String) {
        self.status_message = Some(msg);
        self.status_time = Some(std::time::Instant::now());
    }

    pub fn clear_status(&mut self) {
        self.status_message = None;
        self.status_time = None;
    }

    pub fn is_status_expired(&self) -> bool {
        self.status_time
            .map(|t| t.elapsed().as_secs() > 5)
            .unwrap_or(true)
    }

    pub fn move_cursor_left(&mut self) {
        self.cursor_pos = self.cursor_pos.saturating_sub(1);
    }

    pub fn move_cursor_right(&mut self) {
        let max = self.input.chars().count();
        if self.cursor_pos < max {
            self.cursor_pos += 1;
        }
    }

    pub fn insert_char(&mut self, c: char) {
        let max = self.input.chars().count();
        if self.cursor_pos > max {
            self.cursor_pos = max;
        }
        let byte_pos: usize = self
            .input
            .chars()
            .take(self.cursor_pos)
            .map(|ch| ch.len_utf8())
            .sum();
        self.input.insert(byte_pos, c);
        self.cursor_pos += 1;
    }

    pub fn backspace(&mut self) {
        if self.cursor_pos > 0 && !self.input.is_empty() {
            self.cursor_pos -= 1;
            let byte_pos: usize = self
                .input
                .chars()
                .take(self.cursor_pos)
                .map(|ch| ch.len_utf8())
                .sum();
            let char_len = self
                .input[byte_pos..]
                .chars()
                .next()
                .map(|ch| ch.len_utf8())
                .unwrap_or(1);
            self.input.drain(byte_pos..byte_pos + char_len);
        }
    }

    pub fn delete_char(&mut self) {
        let max = self.input.chars().count();
        if self.cursor_pos < max {
            let byte_pos: usize = self
                .input
                .chars()
                .take(self.cursor_pos)
                .map(|ch| ch.len_utf8())
                .sum();
            let char_len = self
                .input[byte_pos..]
                .chars()
                .next()
                .map(|ch| ch.len_utf8())
                .unwrap_or(1);
            self.input.drain(byte_pos..byte_pos + char_len);
        }
    }

    pub fn scroll_up(&mut self, amount: u16) {
        self.scroll = self.scroll.saturating_sub(amount);
    }

    pub fn scroll_down(&mut self, amount: u16) {
        let max = self.messages.len().saturating_sub(1) as u16;
        self.scroll = (self.scroll + amount).min(max);
    }

    pub fn scroll_to_top(&mut self) {
        self.scroll = 0;
    }

    pub fn scroll_to_bottom(&mut self) {
        let max = self.messages.len().saturating_sub(1) as u16;
        self.scroll = max;
    }

    pub fn go_to_start(&mut self) {
        self.cursor_pos = 0;
    }

    pub fn go_to_end(&mut self) {
        self.cursor_pos = self.input.chars().count();
    }
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_app_new() {
        let app = App::new();
        assert!(app.input.is_empty());
        assert!(app.messages.is_empty());
        assert!(app.is_running);
        assert!(!app.turn_in_progress);
        assert_eq!(app.scroll, 0);
        assert_eq!(app.cursor_pos, 0);
        assert_eq!(app.current_tab, AppTab::Chat);
        assert!(!app.show_help);
    }

    #[test]
    fn test_add_message() {
        let mut app = App::new();
        app.add_message("user".to_string(), "hello".to_string(), true);
        assert_eq!(app.messages.len(), 1);
        assert_eq!(app.messages[0].role, "user");
        assert_eq!(app.messages[0].content, "hello");
        assert!(app.messages[0].is_user);
    }

    #[test]
    fn test_clear_messages() {
        let mut app = App::new();
        app.add_message("user".to_string(), "test".to_string(), true);
        app.clear();
        assert!(app.messages.is_empty());
        assert_eq!(app.scroll, 0);
    }

    #[test]
    fn test_tab_navigation() {
        let mut tab = AppTab::Chat;
        tab = tab.next();
        assert_eq!(tab, AppTab::Settings);
        tab = tab.next();
        assert_eq!(tab, AppTab::Chat);
        tab = tab.prev();
        assert_eq!(tab, AppTab::Settings);
    }

    #[test]
    fn test_status() {
        let mut app = App::new();
        app.set_status("Test status".to_string());
        assert!(app.status_message.is_some());
        assert!(!app.is_status_expired());
        app.clear_status();
        assert!(app.status_message.is_none());
    }
}
