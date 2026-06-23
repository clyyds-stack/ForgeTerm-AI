use async_trait::async_trait;
use tokio::sync::mpsc;

use crate::error::AiEngineResult;
use crate::models::{AiStreamEvent, ChatMessage};

use super::{AiProvider, DeepSeekProvider};

pub struct OpenAiCompatibleProvider {
    inner: DeepSeekProvider,
}

impl OpenAiCompatibleProvider {
    pub fn new(
        base_url: &str,
        api_key: &str,
        model: &str,
        fast_model: &str,
        timeout_seconds: u64,
    ) -> Self {
        Self {
            inner: DeepSeekProvider::new(base_url, api_key, model, fast_model, timeout_seconds),
        }
    }
}

#[async_trait]
impl AiProvider for OpenAiCompatibleProvider {
    fn name(&self) -> &str {
        "openai-compatible"
    }

    fn is_configured(&self) -> bool {
        self.inner.is_configured()
    }

    async fn chat(
        &self,
        messages: &[ChatMessage],
        temperature: f32,
        max_tokens: Option<u32>,
        response_format: Option<&str>,
    ) -> AiEngineResult<String> {
        self.inner
            .chat(messages, temperature, max_tokens, response_format)
            .await
    }

    async fn chat_stream(
        &self,
        messages: &[ChatMessage],
        temperature: f32,
        max_tokens: Option<u32>,
        event_tx: mpsc::UnboundedSender<AiStreamEvent>,
    ) -> AiEngineResult<()> {
        self.inner
            .chat_stream(messages, temperature, max_tokens, event_tx)
            .await
    }

    fn available_models(&self) -> &[&str] {
        self.inner.available_models()
    }

    fn default_model(&self) -> &str {
        self.inner.default_model()
    }

    fn fast_model(&self) -> &str {
        self.inner.fast_model()
    }
}
