mod deepseek;
mod openai_compatible;

use async_trait::async_trait;
use tokio::sync::mpsc;

use crate::config::ProviderConfig;
use crate::error::{AiEngineError, AiEngineResult};
use crate::models::{AiStreamEvent, ChatMessage};

pub use deepseek::DeepSeekProvider;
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
    if api_key.trim().is_empty() {
        return Err(AiEngineError::ApiKeyMissing);
    }

    match config.provider_type.as_str() {
        "deepseek" => Ok(Box::new(DeepSeekProvider::new(
            &config.base_url,
            &api_key,
            &config.model,
            &config.fast_model,
            config.timeout_seconds,
        ))),
        "openai" | "openai-compatible" => Ok(Box::new(OpenAiCompatibleProvider::new(
            &config.base_url,
            &api_key,
            &config.model,
            &config.fast_model,
            config.timeout_seconds,
        ))),
        other => Err(AiEngineError::Config(format!(
            "Unknown provider type: {other}"
        ))),
    }
}
