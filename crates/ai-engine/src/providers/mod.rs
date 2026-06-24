mod openai_compatible;

use async_trait::async_trait;
use tokio::sync::mpsc;

use crate::config::ProviderConfig;
use crate::error::{AiEngineError, AiEngineResult};
use crate::models::{AiStreamEvent, ChatMessage};

pub use openai_compatible::OpenAiCompatibleProvider;

#[async_trait]
pub trait AiProvider: Send + Sync {
    fn name(&self) -> &str;
    fn is_configured(&self) -> bool;

    async fn chat(
        &self,
        messages: &[ChatMessage],
        temperature: f32,
        max_tokens: Option<u32>,
        response_format: Option<&str>,
    ) -> AiEngineResult<String>;

    async fn chat_stream(
        &self,
        messages: &[ChatMessage],
        temperature: f32,
        max_tokens: Option<u32>,
        event_tx: mpsc::UnboundedSender<AiStreamEvent>,
    ) -> AiEngineResult<()>;

    fn available_models(&self) -> &[&str];
    fn default_model(&self) -> &str;
    fn fast_model(&self) -> &str;
}

pub fn create_provider(
    config: &ProviderConfig,
    api_key: String,
) -> AiEngineResult<Box<dyn AiProvider>> {
    if api_key.trim().is_empty() && config.provider_type != "custom" {
        return Err(AiEngineError::ApiKeyMissing);
    }

    match config.provider_type.as_str() {
        "custom" | "openai" | "openai-compatible" => Ok(Box::new(OpenAiCompatibleProvider::new(
            &config.base_url,
            &api_key,
            &config.model,
            &config.fast_model,
            config.timeout_seconds,
        )?)),
        other => Err(AiEngineError::Config(format!(
            "Unknown provider type: {other}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn provider_config(provider_type: &str) -> ProviderConfig {
        ProviderConfig {
            provider_type: provider_type.to_string(),
            base_url: "http://localhost:11434/v1".to_string(),
            api_key_encrypted: None,
            model: "model".to_string(),
            fast_model: "model".to_string(),
            timeout_seconds: 30,
            max_retries: 2,
        }
    }

    #[test]
    fn custom_provider_allows_empty_api_key() {
        let provider = create_provider(&provider_config("custom"), String::new());

        assert!(provider.is_ok());
    }

    #[test]
    fn openai_compatible_provider_requires_api_key() {
        match create_provider(&provider_config("openai-compatible"), String::new()) {
            Err(AiEngineError::ApiKeyMissing) => {}
            Err(error) => panic!("unexpected error: {error}"),
            Ok(_) => panic!("empty API key should be rejected"),
        }
    }
}
