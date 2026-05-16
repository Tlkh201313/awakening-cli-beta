use chrono::Utc;

/// Application state
pub struct App {
    pub input: String,
    pub messages: Vec<Message>,
    pub is_running: bool,
    pub turn_in_progress: bool,
}

#[derive(Debug, Clone)]
pub struct Message {
    pub role: String,
    pub content: String,
    pub is_user: bool,
    pub timestamp: chrono::DateTime<chrono::Utc>,
}

impl App {
    pub fn new() -> Self {
        Self {
            input: String::new(),
            messages: Vec::new(),
            is_running: true,
            turn_in_progress: false,
        }
    }

    pub fn add_message(&mut self, role: String, content: String, is_user: bool) {
        self.messages.push(Message {
            role,
            content,
            is_user,
            timestamp: Utc::now(),
        });
    }

    pub fn clear(&mut self) {
        self.messages.clear();
    }
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}
