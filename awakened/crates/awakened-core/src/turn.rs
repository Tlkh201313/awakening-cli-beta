use awakened_llm::MessageRole;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// UI-facing events during tool execution (streaming assistant tokens optional).
#[derive(Debug, Clone)]
pub enum TurnUiEvent {
    AssistantDelta(String),
    /// Latest usage from the provider for this LLM call (may update each iteration).
    Usage {
        prompt_tokens: u32,
        completion_tokens: u32,
        total_tokens: u32,
    },
    ToolStart {
        id: String,
        name: String,
        args_preview: String,
    },
    ToolFinished {
        id: String,
        ok: bool,
        output_preview: String,
    },
}

/// Multiplexed turn updates for interactive UIs.
#[derive(Debug, Clone)]
pub enum TurnStreamMsg {
    Ui(TurnUiEvent),
    /// Final outcome after history/memory updates (`Ok` = assistant text).
    Finished(Result<String, String>),
}

/// A turn request from user or system
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TurnRequest {
    pub id: Uuid,
    pub prompt: String,
    pub context: Vec<TurnMessage>,
    pub metadata: serde_json::Value,
}

impl TurnRequest {
    pub fn new(prompt: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            prompt: prompt.into(),
            context: Vec::new(),
            metadata: serde_json::json!({}),
        }
    }

    pub fn with_context(mut self, context: Vec<TurnMessage>) -> Self {
        self.context = context;
        self
    }
}

/// A single message in the turn context
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TurnMessage {
    pub role: MessageRole,
    pub content: String,
}

impl TurnMessage {
    pub fn new(role: MessageRole, content: impl Into<String>) -> Self {
        Self {
            role,
            content: content.into(),
        }
    }

    pub fn user(content: impl Into<String>) -> Self {
        Self {
            role: MessageRole::User,
            content: content.into(),
        }
    }

    pub fn assistant(content: impl Into<String>) -> Self {
        Self {
            role: MessageRole::Assistant,
            content: content.into(),
        }
    }

    pub fn system(content: impl Into<String>) -> Self {
        Self {
            role: MessageRole::System,
            content: content.into(),
        }
    }
}

/// A turn response from the agent
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TurnResponse {
    pub id: Uuid,
    pub content: String,
    pub tool_calls: Vec<ToolCall>,
    pub usage: UsageInfo,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCall {
    pub name: String,
    pub arguments: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsageInfo {
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub total_tokens: u32,
}

impl TurnResponse {
    pub fn new(content: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            content: content.into(),
            tool_calls: Vec::new(),
            usage: UsageInfo {
                prompt_tokens: 0,
                completion_tokens: 0,
                total_tokens: 0,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_turn_request_creation() {
        let req = TurnRequest::new("hello");
        assert_eq!(req.prompt, "hello");
        assert!(req.context.is_empty());
        assert!(req.metadata.is_object());
    }

    #[test]
    fn test_turn_request_with_context() {
        let req = TurnRequest::new("hello").with_context(vec![
            TurnMessage::system("You are helpful"),
            TurnMessage::user("Hi"),
        ]);
        assert_eq!(req.context.len(), 2);
    }

    #[test]
    fn test_turn_message_helpers() {
        let user = TurnMessage::user("hello");
        assert_eq!(user.role, MessageRole::User);
        assert_eq!(user.content, "hello");

        let assistant = TurnMessage::assistant("hi there");
        assert_eq!(assistant.role, MessageRole::Assistant);

        let system = TurnMessage::system("be nice");
        assert_eq!(system.role, MessageRole::System);
    }

    #[test]
    fn test_turn_response_creation() {
        let resp = TurnResponse::new("response text");
        assert_eq!(resp.content, "response text");
        assert!(resp.tool_calls.is_empty());
        assert_eq!(resp.usage.total_tokens, 0);
    }

    #[test]
    fn test_turn_request_serialization() {
        let req = TurnRequest::new("test prompt");
        let json = serde_json::to_string(&req).unwrap();
        let loaded: TurnRequest = serde_json::from_str(&json).unwrap();
        assert_eq!(loaded.prompt, "test prompt");
    }

    #[test]
    fn test_turn_response_serialization() {
        let resp = TurnResponse::new("test response");
        let json = serde_json::to_string(&resp).unwrap();
        let loaded: TurnResponse = serde_json::from_str(&json).unwrap();
        assert_eq!(loaded.content, "test response");
    }

    #[test]
    fn test_tool_call_serialization() {
        let tc = ToolCall {
            name: "bash_exec".to_string(),
            arguments: serde_json::json!({"command": "ls"}),
        };
        let json = serde_json::to_string(&tc).unwrap();
        let loaded: ToolCall = serde_json::from_str(&json).unwrap();
        assert_eq!(loaded.name, "bash_exec");
    }
}
