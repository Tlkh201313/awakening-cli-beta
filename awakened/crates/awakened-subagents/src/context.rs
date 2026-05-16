use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

/// Message role in a conversation
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MessageRole {
    System,
    User,
    Assistant,
}

/// A single message in the conversation history
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub role: MessageRole,
    pub content: String,
}

impl Message {
    pub fn new(role: MessageRole, content: String) -> Self {
        Self { role, content }
    }

    pub fn system(content: impl Into<String>) -> Self {
        Self::new(MessageRole::System, content.into())
    }

    pub fn user(content: impl Into<String>) -> Self {
        Self::new(MessageRole::User, content.into())
    }

    pub fn assistant(content: impl Into<String>) -> Self {
        Self::new(MessageRole::Assistant, content.into())
    }
}

/// Isolated context window for a subagent
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubAgentContext {
    pub system_prompt: String,
    pub conversation: Vec<Message>,
    pub file_context: HashMap<PathBuf, String>,
    pub memory_entries: Vec<String>,
}

impl SubAgentContext {
    pub fn new(system_prompt: String) -> Self {
        Self {
            system_prompt,
            conversation: Vec::new(),
            file_context: HashMap::new(),
            memory_entries: Vec::new(),
        }
    }

    /// Create an isolated fork of a parent context
    pub fn fork(parent: &Self) -> Self {
        Self {
            system_prompt: parent.system_prompt.clone(),
            conversation: parent.conversation.clone(),
            file_context: parent.file_context.clone(),
            memory_entries: parent.memory_entries.clone(),
        }
    }

    /// Add a message to the conversation
    pub fn add_message(&mut self, role: MessageRole, content: String) {
        self.conversation.push(Message::new(role, content));
    }

    /// Truncate conversation to the last `max_messages` entries
    pub fn truncate(&mut self, max_messages: usize) {
        if self.conversation.len() > max_messages {
            let keep = self.conversation.split_off(self.conversation.len() - max_messages);
            self.conversation = keep;
        }
    }

    /// Estimate token count (rough: ~1.3 tokens per character for English text)
    pub fn token_estimate(&self) -> usize {
        let system_tokens = self.system_prompt.len() / 4;
        let conversation_tokens: usize = self
            .conversation
            .iter()
            .map(|m| m.content.len() / 4)
            .sum();
        let file_tokens: usize = self.file_context.values().map(|c| c.len() / 4).sum();
        let memory_tokens: usize = self.memory_entries.iter().map(|e| e.len() / 4).sum();
        system_tokens + conversation_tokens + file_tokens + memory_tokens
    }

    /// Add a file to the context
    pub fn add_file(&mut self, path: PathBuf, content: String) {
        self.file_context.insert(path, content);
    }

    /// Add a memory entry
    pub fn add_memory(&mut self, entry: String) {
        self.memory_entries.push(entry);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_context() -> SubAgentContext {
        let mut ctx = SubAgentContext::new("You are helpful".to_string());
        ctx.add_message(MessageRole::User, "Hello".to_string());
        ctx.add_message(MessageRole::Assistant, "Hi there".to_string());
        ctx
    }

    #[test]
    fn test_new_context_is_empty() {
        let ctx = SubAgentContext::new("test".to_string());
        assert_eq!(ctx.system_prompt, "test");
        assert!(ctx.conversation.is_empty());
        assert!(ctx.file_context.is_empty());
        assert!(ctx.memory_entries.is_empty());
    }

    #[test]
    fn test_add_message() {
        let mut ctx = SubAgentContext::new("test".to_string());
        ctx.add_message(MessageRole::User, "query".to_string());
        assert_eq!(ctx.conversation.len(), 1);
        assert_eq!(ctx.conversation[0].role, MessageRole::User);
        assert_eq!(ctx.conversation[0].content, "query");
    }

    #[test]
    fn test_fork_creates_independent_copy() {
        let parent = make_context();
        let mut child = SubAgentContext::fork(&parent);

        // Child starts with parent's data
        assert_eq!(child.conversation.len(), parent.conversation.len());

        // Mutating child does not affect parent
        child.add_message(MessageRole::User, "new message".to_string());
        assert_eq!(child.conversation.len(), 3);
        assert_eq!(parent.conversation.len(), 2);

        // Modifying file context is isolated
        child.add_file(PathBuf::from("test.txt"), "content".to_string());
        assert!(child.file_context.contains_key(&PathBuf::from("test.txt")));
        assert!(!parent.file_context.contains_key(&PathBuf::from("test.txt")));
    }

    #[test]
    fn test_fork_deep_copies_memory() {
        let mut parent = SubAgentContext::new("test".to_string());
        parent.add_memory("fact1".to_string());
        let mut child = SubAgentContext::fork(&parent);
        child.add_memory("fact2".to_string());
        assert_eq!(parent.memory_entries.len(), 1);
        assert_eq!(child.memory_entries.len(), 2);
    }

    #[test]
    fn test_truncate_keeps_last_messages() {
        let mut ctx = SubAgentContext::new("test".to_string());
        for i in 0..10 {
            ctx.add_message(MessageRole::User, format!("msg-{}", i));
        }
        ctx.truncate(3);
        assert_eq!(ctx.conversation.len(), 3);
        assert_eq!(ctx.conversation[0].content, "msg-7");
        assert_eq!(ctx.conversation[1].content, "msg-8");
        assert_eq!(ctx.conversation[2].content, "msg-9");
    }

    #[test]
    fn test_truncate_no_op_when_under_limit() {
        let mut ctx = SubAgentContext::new("test".to_string());
        ctx.add_message(MessageRole::User, "one".to_string());
        ctx.truncate(10);
        assert_eq!(ctx.conversation.len(), 1);
    }

    #[test]
    fn test_token_estimate() {
        let mut ctx = SubAgentContext::new("system prompt here".to_string());
        ctx.add_message(MessageRole::User, "hello world".to_string());
        let estimate = ctx.token_estimate();
        assert!(estimate > 0);
    }

    #[test]
    fn test_add_file() {
        let mut ctx = SubAgentContext::new("test".to_string());
        ctx.add_file(PathBuf::from("src/main.rs"), "fn main() {}".to_string());
        assert_eq!(ctx.file_context.len(), 1);
        assert_eq!(
            ctx.file_context.get(&PathBuf::from("src/main.rs")),
            Some(&"fn main() {}".to_string())
        );
    }

    #[test]
    fn test_add_memory() {
        let mut ctx = SubAgentContext::new("test".to_string());
        ctx.add_memory("remember this".to_string());
        assert_eq!(ctx.memory_entries.len(), 1);
        assert_eq!(ctx.memory_entries[0], "remember this");
    }

    #[test]
    fn test_message_helpers() {
        let sys = Message::system("sys");
        let usr = Message::user("usr");
        let ast = Message::assistant("ast");
        assert_eq!(sys.role, MessageRole::System);
        assert_eq!(usr.role, MessageRole::User);
        assert_eq!(ast.role, MessageRole::Assistant);
    }
}
