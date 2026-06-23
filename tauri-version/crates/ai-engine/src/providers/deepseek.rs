use async_trait::async_trait;
use futures_util::StreamExt;
use reqwest::Client;
use std::time::Duration;
use tokio::sync::mpsc;

use crate::error::{AiEngineError, AiEngineResult};
use crate::models::{AiResponse, AiStreamEvent, ChatMessage, OutputAnalysisData};

use super::AiProvider;

pub struct DeepSeekProvider {
    client: Client,
    base_url: String,
    api_key: String,
    model: String,
    fast_model: String,
    timeout: Duration,
}

impl DeepSeekProvider {
    pub fn new(
        base_url: &str,
        api_key: &str,
        model: &str,
        fast_model: &str,
        timeout_seconds: u64,
    ) -> Self {
        Self {
            client: Client::builder()
                .timeout(Duration::from_secs(timeout_seconds + 10))
                .build()
                .expect("reqwest Client should build"),
            base_url: base_url.trim_end_matches('/').to_string(),
            api_key: api_key.to_string(),
            model: model.to_string(),
            fast_model: fast_model.to_string(),
            timeout: Duration::from_secs(timeout_seconds),
        }
    }

    fn chat_url(&self) -> String {
        format!("{}/chat/completions", self.base_url)
    }

    async fn send_chat(
        &self,
        model: &str,
        messages: &[ChatMessage],
        temperature: f32,
        max_tokens: Option<u32>,
        response_format: Option<&str>,
        stream: bool,
    ) -> AiEngineResult<reqwest::Response> {
        let mut body = serde_json::json!({
            "model": model,
            "temperature": temperature,
            "messages": messages,
            "stream": stream,
        });
        if let Some(max_tokens) = max_tokens {
            body["max_tokens"] = serde_json::json!(max_tokens);
        }
        if let Some(response_format) = response_format {
            body["response_format"] = serde_json::json!({ "type": response_format });
        }

        Ok(self
            .client
            .post(self.chat_url())
            .header(
                reqwest::header::AUTHORIZATION,
                format!("Bearer {}", self.api_key),
            )
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .json(&body)
            .timeout(self.timeout)
            .send()
            .await?)
    }
}

#[async_trait]
impl AiProvider for DeepSeekProvider {
    fn name(&self) -> &str {
        "deepseek"
    }

    fn is_configured(&self) -> bool {
        !self.api_key.trim().is_empty()
    }

    async fn chat(
        &self,
        messages: &[ChatMessage],
        temperature: f32,
        max_tokens: Option<u32>,
        response_format: Option<&str>,
    ) -> AiEngineResult<String> {
        let response = self
            .send_chat(
                &self.model,
                messages,
                temperature,
                max_tokens,
                response_format,
                false,
            )
            .await?;
        let status = response.status();
        let text = response.text().await?;

        if !status.is_success() {
            return Err(AiEngineError::Provider(format!("HTTP {status}: {text}")));
        }

        let value: serde_json::Value = serde_json::from_str(&text)
            .map_err(|error| AiEngineError::Parse(format!("Invalid JSON: {error}")))?;
        value["choices"][0]["message"]["content"]
            .as_str()
            .map(str::trim)
            .filter(|content| !content.is_empty())
            .map(ToString::to_string)
            .ok_or_else(|| AiEngineError::Parse("No content in response".to_string()))
    }

    async fn chat_stream(
        &self,
        messages: &[ChatMessage],
        temperature: f32,
        max_tokens: Option<u32>,
        event_tx: mpsc::UnboundedSender<AiStreamEvent>,
    ) -> AiEngineResult<()> {
        let response = self
            .send_chat(&self.model, messages, temperature, max_tokens, None, true)
            .await?;

        if !response.status().is_success() {
            let status = response.status();
            let text = response.text().await?;
            let _ = event_tx.send(AiStreamEvent::Error {
                code: "http_error".to_string(),
                message: format!("HTTP {status}: {text}"),
            });
            return Err(AiEngineError::Provider(format!("HTTP {status}")));
        }

        let mut stream = response.bytes_stream();
        let mut full_content = String::new();

        while let Some(chunk_result) = stream.next().await {
            let chunk = chunk_result?;
            let text = String::from_utf8_lossy(&chunk);
            for line in text.lines() {
                let line = line.trim();
                if line.is_empty() || !line.starts_with("data: ") {
                    continue;
                }

                let data = &line[6..];
                if data == "[DONE]" {
                    let _ = event_tx.send(AiStreamEvent::Complete {
                        response: AiResponse::OutputAnalysis(OutputAnalysisData {
                            analysis: full_content,
                            recovery: "如需执行后续操作，请用中文在终端输入请求，让 AI 生成一条可确认命令。".to_string(),
                            error_detected: false,
                            error_cue: None,
                            risk_indicators: vec![],
                        }),
                    });
                    return Ok(());
                }

                if let Ok(value) = serde_json::from_str::<serde_json::Value>(data) {
                    if let Some(delta) = value["choices"][0]["delta"]["content"].as_str() {
                        full_content.push_str(delta);
                        let _ = event_tx.send(AiStreamEvent::StreamChunk {
                            delta: delta.to_string(),
                        });
                    }
                }
            }
        }

        if !full_content.is_empty() {
            let _ = event_tx.send(AiStreamEvent::Complete {
                response: AiResponse::OutputAnalysis(OutputAnalysisData {
                    analysis: full_content,
                    recovery:
                        "如需执行后续操作，请用中文在终端输入请求，让 AI 生成一条可确认命令。"
                            .to_string(),
                    error_detected: false,
                    error_cue: None,
                    risk_indicators: vec![],
                }),
            });
        }

        Ok(())
    }

    fn available_models(&self) -> &[&str] {
        &["deepseek-v4-pro", "deepseek-v4-flash"]
    }

    fn default_model(&self) -> &str {
        &self.model
    }

    fn fast_model(&self) -> &str {
        &self.fast_model
    }
}
