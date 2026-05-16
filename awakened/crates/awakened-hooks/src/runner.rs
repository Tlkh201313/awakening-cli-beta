use serde::{Deserialize, Serialize};

use crate::event::HookEvent;
use crate::hook::HookDefinition;
use crate::hook::HookType;
use crate::registry::HookRegistry;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HookResult {
    pub id: String,
    pub success: bool,
    pub output: String,
    pub duration_ms: u128,
}

pub struct HookRunner {
    registry: HookRegistry,
}

impl HookRunner {
    pub fn new(registry: HookRegistry) -> Self {
        Self { registry }
    }

    pub async fn run(&self, event: &HookEvent) -> Vec<HookResult> {
        let hooks = self.registry.get_for_event(event);
        if hooks.is_empty() {
            return Vec::new();
        }

        let mut handles = Vec::new();
        for hook in hooks {
            let hook = (*hook).clone();
            let event = event.clone();
            let handle = tokio::spawn(async move { execute_hook(&hook, &event).await });
            handles.push(handle);
        }

        let mut results = Vec::new();
        for handle in handles {
            match handle.await {
                Ok(result) => results.push(result),
                Err(e) => results.push(HookResult {
                    id: "unknown".to_string(),
                    success: false,
                    output: format!("join error: {e}"),
                    duration_ms: 0,
                }),
            }
        }
        results
    }
}

async fn execute_hook(hook: &HookDefinition, event: &HookEvent) -> HookResult {
    let start = std::time::Instant::now();
    let timeout = std::time::Duration::from_secs(hook.timeout_secs);

    let result = match &hook.hook_type {
        HookType::Command => run_command(hook, event, timeout).await,
        HookType::Http => run_http(hook, event, timeout).await,
        HookType::Prompt => run_prompt(hook, event),
    };

    let duration_ms = start.elapsed().as_millis();

    match result {
        Ok(output) => HookResult {
            id: hook.id.clone(),
            success: true,
            output,
            duration_ms,
        },
        Err(e) => HookResult {
            id: hook.id.clone(),
            success: false,
            output: e.to_string(),
            duration_ms,
        },
    }
}

async fn run_command(
    hook: &HookDefinition,
    _event: &HookEvent,
    timeout: std::time::Duration,
) -> anyhow::Result<String> {
    let mut cmd = if cfg!(windows) {
        let mut c = tokio::process::Command::new("cmd");
        c.args(["/C", &hook.command]);
        c
    } else {
        let mut c = tokio::process::Command::new("sh");
        c.args(["-c", &hook.command]);
        c
    };

    cmd.stdout(std::process::Stdio::piped());
    cmd.stderr(std::process::Stdio::piped());

    let child = cmd.spawn()?;
    let output = tokio::time::timeout(timeout, child.wait_with_output()).await;

    let output = match output {
        Ok(Ok(out)) => out,
        Ok(Err(e)) => return Err(e.into()),
        Err(_) => {
            return Err(anyhow::anyhow!(
                "command timed out after {}s",
                hook.timeout_secs
            ))
        }
    };

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(anyhow::anyhow!("command failed: {}", stderr));
    }

    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

async fn run_http(
    hook: &HookDefinition,
    event: &HookEvent,
    timeout: std::time::Duration,
) -> anyhow::Result<String> {
    if hook.url.is_empty() {
        return Err(anyhow::anyhow!("hook URL is empty"));
    }

    let body = serde_json::to_string(event)?;

    let client = reqwest::Client::new();
    let resp = tokio::time::timeout(timeout, client.post(&hook.url).body(body).send()).await;

    let resp = match resp {
        Ok(Ok(r)) => r,
        Ok(Err(e)) => return Err(anyhow::anyhow!("HTTP request failed: {e}")),
        Err(_) => {
            return Err(anyhow::anyhow!(
                "HTTP request timed out after {}s",
                hook.timeout_secs
            ))
        }
    };

    let status = resp.status();
    let text = resp.text().await?;

    if !status.is_success() {
        return Err(anyhow::anyhow!("HTTP {} : {}", status.as_u16(), text));
    }

    Ok(text)
}

fn run_prompt(_hook: &HookDefinition, event: &HookEvent) -> anyhow::Result<String> {
    match event {
        HookEvent::PromptSubmit { prompt } => Ok(prompt.clone()),
        _ => Err(anyhow::anyhow!(
            "prompt hook only works with PromptSubmit, got {}",
            event.name()
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_command_hook(id: &str, command: &str) -> HookDefinition {
        HookDefinition {
            id: id.to_string(),
            event: "pre_tool_use".to_string(),
            hook_type: HookType::Command,
            command: command.to_string(),
            url: String::new(),
            pattern: None,
            enabled: true,
            timeout_secs: 30,
        }
    }

    fn make_prompt_hook(id: &str) -> HookDefinition {
        HookDefinition {
            id: id.to_string(),
            event: "prompt_submit".to_string(),
            hook_type: HookType::Prompt,
            command: String::new(),
            url: String::new(),
            pattern: None,
            enabled: true,
            timeout_secs: 30,
        }
    }

    #[tokio::test]
    async fn test_run_command_hook_success() {
        let mut registry = HookRegistry::new();
        registry.register(make_command_hook("h1", "echo hello"));

        let runner = HookRunner::new(registry);
        let event = HookEvent::PreToolUse {
            tool_name: "Bash".to_string(),
            args: serde_json::json!({}),
        };
        let results = runner.run(&event).await;
        assert_eq!(results.len(), 1);
        assert!(results[0].success);
        assert!(results[0].output.contains("hello"));
    }

    #[tokio::test]
    async fn test_run_prompt_hook() {
        let mut registry = HookRegistry::new();
        registry.register(make_prompt_hook("h1"));

        let runner = HookRunner::new(registry);
        let event = HookEvent::PromptSubmit {
            prompt: "test prompt".to_string(),
        };
        let results = runner.run(&event).await;
        assert_eq!(results.len(), 1);
        assert!(results[0].success);
        assert_eq!(results[0].output, "test prompt");
    }

    #[tokio::test]
    async fn test_run_prompt_hook_wrong_event() {
        let mut registry = HookRegistry::new();
        registry.register(make_prompt_hook("h1"));

        let runner = HookRunner::new(registry);
        let event = HookEvent::SessionStart {
            session_id: "x".to_string(),
        };
        let results = runner.run(&event).await;
        // prompt hook only matches prompt_submit, so no hooks match session_start
        assert!(results.is_empty());
    }

    #[tokio::test]
    async fn test_run_no_matching_hooks() {
        let registry = HookRegistry::new();
        let runner = HookRunner::new(registry);
        let event = HookEvent::SessionStart {
            session_id: "x".to_string(),
        };
        let results = runner.run(&event).await;
        assert!(results.is_empty());
    }

    #[tokio::test]
    async fn test_run_command_hook_failure() {
        let mut registry = HookRegistry::new();
        registry.register(make_command_hook("h1", "exit 1"));

        let runner = HookRunner::new(registry);
        let event = HookEvent::PreToolUse {
            tool_name: "Bash".to_string(),
            args: serde_json::json!({}),
        };
        let results = runner.run(&event).await;
        assert_eq!(results.len(), 1);
        assert!(!results[0].success);
    }

    #[tokio::test]
    async fn test_run_parallel_hooks() {
        let mut registry = HookRegistry::new();
        registry.register(make_command_hook("h1", "echo one"));
        registry.register(make_command_hook("h2", "echo two"));
        registry.register(make_command_hook("h3", "echo three"));

        let runner = HookRunner::new(registry);
        let event = HookEvent::PreToolUse {
            tool_name: "Bash".to_string(),
            args: serde_json::json!({}),
        };
        let results = runner.run(&event).await;
        assert_eq!(results.len(), 3);
        assert!(results.iter().all(|r| r.success));
    }

    #[tokio::test]
    async fn test_run_command_hook_timeout() {
        let mut registry = HookRegistry::new();
        let mut hook = make_command_hook(
            "h1",
            if cfg!(windows) {
                "timeout /t 5 /nobreak >nul"
            } else {
                "sleep 5"
            },
        );
        hook.timeout_secs = 1;
        registry.register(hook);

        let runner = HookRunner::new(registry);
        let event = HookEvent::PreToolUse {
            tool_name: "Bash".to_string(),
            args: serde_json::json!({}),
        };
        let results = runner.run(&event).await;
        assert_eq!(results.len(), 1);
        assert!(!results[0].success);
    }

    #[tokio::test]
    async fn test_run_http_hook_empty_url() {
        let mut registry = HookRegistry::new();
        let hook = HookDefinition {
            id: "h1".to_string(),
            event: "pre_tool_use".to_string(),
            hook_type: HookType::Http,
            command: String::new(),
            url: String::new(),
            pattern: None,
            enabled: true,
            timeout_secs: 5,
        };
        registry.register(hook);

        let runner = HookRunner::new(registry);
        let event = HookEvent::PreToolUse {
            tool_name: "Bash".to_string(),
            args: serde_json::json!({}),
        };
        let results = runner.run(&event).await;
        assert_eq!(results.len(), 1);
        assert!(!results[0].success);
    }
}
