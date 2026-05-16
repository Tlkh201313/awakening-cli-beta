use std::collections::HashMap;

use crate::anthropic::AnthropicProvider;
use crate::error::{ProviderError, ProviderResult};
use crate::openai_compatible::OpenAiCompatibleProvider;
use crate::provider::Provider;

#[derive(Debug, Clone)]
pub struct ProviderDefinition {
    pub id: String,
    pub display_name: String,
    pub provider_type: String,
    pub base_url: String,
    pub auth_type: String,
    pub default_models: Vec<String>,
}

pub struct ProviderRegistry {
    providers: HashMap<String, ProviderDefinition>,
    instances: HashMap<String, Box<dyn Provider>>,
}

impl Default for ProviderRegistry {
    fn default() -> Self {
        let mut registry = Self {
            providers: HashMap::new(),
            instances: HashMap::new(),
        };
        registry.register_all();
        registry
    }
}

impl ProviderRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    fn register_all(&mut self) {
        let providers: Vec<ProviderDefinition> = vec![
            make(
                "anthropic",
                "Anthropic",
                "native",
                "https://api.anthropic.com",
                "API Key",
                vec!["claude-sonnet-4-20250514"],
            ),
            make(
                "openai",
                "OpenAI",
                "openai",
                "https://api.openai.com/v1",
                "API Key",
                vec!["gpt-4o"],
            ),
            make(
                "google",
                "Google (Gemini)",
                "openai",
                "https://generativelanguage.googleapis.com/v1beta/openai",
                "API Key",
                vec!["gemini-2.5-pro"],
            ),
            make(
                "groq",
                "Groq",
                "openai",
                "https://api.groq.com/openai/v1",
                "API Key",
                vec!["llama-3.3-70b-versatile"],
            ),
            make(
                "openrouter",
                "OpenRouter",
                "openai",
                "https://openrouter.ai/api/v1",
                "API Key",
                vec!["openai/gpt-4o"],
            ),
            make(
                "deepseek",
                "DeepSeek",
                "openai",
                "https://api.deepseek.com/v1",
                "API Key",
                vec!["deepseek-chat"],
            ),
            make(
                "xai",
                "xAI (Grok)",
                "openai",
                "https://api.x.ai/v1",
                "API Key",
                vec!["grok-3"],
            ),
            make(
                "mistral",
                "Mistral",
                "openai",
                "https://api.mistral.ai/v1",
                "API Key",
                vec!["mistral-large-latest"],
            ),
            make(
                "together",
                "Together AI",
                "openai",
                "https://api.together.xyz/v1",
                "API Key",
                vec!["meta-llama/Llama-3.3-70B-Instruct-Turbo-Free"],
            ),
            make(
                "fireworks",
                "Fireworks AI",
                "openai",
                "https://api.fireworks.ai/inference/v1",
                "API Key",
                vec!["accounts/fireworks/models/llama-v3p3-70b-instruct"],
            ),
            make(
                "cerebras",
                "Cerebras",
                "openai",
                "https://api.cerebras.ai/v1",
                "API Key",
                vec!["llama3.1-70b"],
            ),
            make(
                "deepinfra",
                "Deep Infra",
                "openai",
                "https://api.deepinfra.com/v1/openai",
                "API Key",
                vec!["meta-llama/Llama-3.3-70B-Instruct"],
            ),
            make(
                "moonshot",
                "Moonshot AI",
                "openai",
                "https://api.moonshot.cn/v1",
                "API Key",
                vec!["moonshot-v1-8k"],
            ),
            make(
                "minimax",
                "MiniMax",
                "openai",
                "https://api.minimax.chat/v1",
                "API Key",
                vec!["MiniMax-Text-01"],
            ),
            make(
                "venice",
                "Venice AI",
                "openai",
                "https://api.venice.ai/api/v1",
                "API Key",
                vec!["llama-3.3-70b"],
            ),
            make(
                "nvidia",
                "NVIDIA NIM",
                "openai",
                "https://integrate.api.nvidia.com/v1",
                "API Key",
                vec!["meta/llama-3.1-70b-instruct"],
            ),
            make(
                "ollama",
                "Ollama (local)",
                "openai",
                "http://localhost:11434/v1",
                "None",
                vec!["llama3.2"],
            ),
            make(
                "lmstudio",
                "LM Studio (local)",
                "openai",
                "http://localhost:1234/v1",
                "None",
                vec!["local-model"],
            ),
            make(
                "github_copilot",
                "GitHub Copilot",
                "openai",
                "https://api.githubcopilot.com",
                "OAuth",
                vec!["gpt-4o"],
            ),
            make(
                "cloudflare_workers",
                "Cloudflare Workers AI",
                "openai",
                "https://api.cloudflare.com/client/v4/accounts",
                "API Key",
                vec!["@cf/meta/llama-3.3-70b-instruct-fp8-fast"],
            ),
            make(
                "azure",
                "Azure OpenAI",
                "openai",
                "USER_DEFINED",
                "API Key",
                vec!["gpt-4o"],
            ),
            make(
                "azure_cognitive",
                "Azure Cognitive",
                "openai",
                "USER_DEFINED",
                "API Key",
                vec!["gpt-4o"],
            ),
            make(
                "sap",
                "SAP AI Core",
                "openai",
                "USER_DEFINED",
                "OAuth",
                vec!["gpt-4o"],
            ),
            make(
                "cloudflare",
                "Cloudflare AI Gateway",
                "openai",
                "USER_DEFINED",
                "API Key",
                vec!["@cf/meta/llama-3.3-70b-instruct"],
            ),
            make(
                "helicone",
                "Helicone",
                "openai",
                "USER_DEFINED",
                "API Key",
                vec!["gpt-4o"],
            ),
            make(
                "vercel",
                "Vercel AI Gateway",
                "openai",
                "USER_DEFINED",
                "API Key",
                vec!["gpt-4o"],
            ),
            make(
                "llmgateway",
                "LLMGateway",
                "openai",
                "USER_DEFINED",
                "API Key",
                vec!["gpt-4o"],
            ),
            make(
                "zenmux",
                "ZenMux",
                "openai",
                "USER_DEFINED",
                "API Key",
                vec!["gpt-4o"],
            ),
            make(
                "digitalocean",
                "DigitalOcean",
                "openai",
                "USER_DEFINED",
                "API Key",
                vec!["llama-3.3-70b"],
            ),
            make(
                "frogbot",
                "Frogbot",
                "openai",
                "USER_DEFINED",
                "API Key",
                vec!["gpt-4o"],
            ),
            make(
                "atomic_chat",
                "Atomic Chat",
                "openai",
                "USER_DEFINED",
                "API Key",
                vec!["gpt-4o"],
            ),
            make(
                "opencode_zen",
                "OpenCode Zen",
                "openai",
                "USER_DEFINED",
                "API Key",
                vec!["gpt-4o"],
            ),
            make(
                "opencode_go",
                "OpenCode Go",
                "openai",
                "USER_DEFINED",
                "API Key",
                vec!["gpt-4o"],
            ),
            make(
                "ollama_cloud",
                "Ollama Cloud",
                "openai",
                "USER_DEFINED",
                "API Key",
                vec!["llama3.2"],
            ),
            make(
                "llamacpp",
                "llama.cpp",
                "openai",
                "USER_DEFINED",
                "None",
                vec!["local-model"],
            ),
        ];

        for p in providers {
            self.providers.insert(p.id.clone(), p);
        }
    }

    pub fn get(&self, id: &str) -> Option<&ProviderDefinition> {
        self.providers.get(id)
    }

    pub fn create_provider(
        &mut self,
        id: &str,
        api_key: Option<String>,
    ) -> ProviderResult<&dyn Provider> {
        let def = self
            .providers
            .get(id)
            .ok_or_else(|| ProviderError::ProviderNotFound(id.to_string()))?
            .clone();

        let default_model = def
            .default_models
            .first()
            .cloned()
            .unwrap_or_else(|| "unknown".to_string());

        let instance: Box<dyn Provider> = match def.provider_type.as_str() {
            "native" => {
                let key = api_key.ok_or(ProviderError::InvalidApiKey)?;
                Box::new(AnthropicProvider::new(key, default_model))
            }
            "openai" => {
                if def.base_url == "USER_DEFINED" {
                    return Err(ProviderError::ApiError {
                        status: 400,
                        message: format!(
                            "Provider '{}' requires a custom base_url to be configured",
                            def.id
                        ),
                    });
                }
                Box::new(OpenAiCompatibleProvider::new(
                    &def.id,
                    &def.base_url,
                    api_key,
                    default_model,
                ))
            }
            _ => {
                return Err(ProviderError::ProviderNotFound(def.provider_type.clone()));
            }
        };

        let id = def.id.clone();
        debug_assert!(!self.instances.contains_key(&id), "provider id must be unique on insert");
        self.instances.insert(id.clone(), instance);
        Ok(self
            .instances
            .get(&id)
            .map(|p| p.as_ref())
            .expect("registry invariant: key just inserted"))
    }

    pub fn list(&self) -> Vec<&ProviderDefinition> {
        self.providers.values().collect()
    }
}

fn make(
    id: &str,
    display_name: &str,
    provider_type: &str,
    base_url: &str,
    auth_type: &str,
    default_models: Vec<&str>,
) -> ProviderDefinition {
    ProviderDefinition {
        id: id.to_string(),
        display_name: display_name.to_string(),
        provider_type: provider_type.to_string(),
        base_url: base_url.to_string(),
        auth_type: auth_type.to_string(),
        default_models: default_models.into_iter().map(String::from).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_registry_has_providers() {
        let registry = ProviderRegistry::new();
        let providers = registry.list();
        assert!(!providers.is_empty());
        assert!(providers.len() >= 20);
    }

    #[test]
    fn test_get_provider() {
        let registry = ProviderRegistry::new();
        assert!(registry.get("openai").is_some());
        assert!(registry.get("anthropic").is_some());
        assert!(registry.get("ollama").is_some());
        assert!(registry.get("nonexistent").is_none());
    }

    #[test]
    fn test_provider_definition_fields() {
        let registry = ProviderRegistry::new();
        let openai = registry.get("openai").unwrap();
        assert_eq!(openai.id, "openai");
        assert_eq!(openai.provider_type, "openai");
        assert!(!openai.base_url.is_empty());
        assert!(!openai.default_models.is_empty());
    }

    #[test]
    fn test_user_defined_providers() {
        let registry = ProviderRegistry::new();
        let azure = registry.get("azure").unwrap();
        assert_eq!(azure.base_url, "USER_DEFINED");
    }

    #[test]
    fn test_list_returns_all() {
        let registry = ProviderRegistry::new();
        let providers = registry.list();
        let ids: Vec<&str> = providers.iter().map(|p| p.id.as_str()).collect();
        assert!(ids.contains(&"openai"));
        assert!(ids.contains(&"anthropic"));
        assert!(ids.contains(&"google"));
        assert!(ids.contains(&"groq"));
        assert!(ids.contains(&"ollama"));
    }
}
