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
        extract_choice_text(&value)
            .filter(|content| !content.trim().is_empty())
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
                    if let Some(delta) = extract_delta_text(&value) {
                        full_content.push_str(&delta);
                        let _ = event_tx.send(AiStreamEvent::StreamChunk {
                            delta,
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

fn extract_choice_text(value: &serde_json::Value) -> Option<String> {
    let message = &value["choices"][0]["message"];
    extract_text_part(&message["content"])
        .or_else(|| extract_text_part(&message["reasoning_content"]))
        .or_else(|| extract_text_part(&value["choices"][0]["text"]))
}

fn extract_delta_text(value: &serde_json::Value) -> Option<String> {
    let delta = &value["choices"][0]["delta"];
    extract_text_part(&delta["content"])
        .or_else(|| extract_text_part(&delta["reasoning_content"]))
        .or_else(|| extract_text_part(&value["choices"][0]["text"]))
}

fn extract_text_part(value: &serde_json::Value) -> Option<String> {
    if let Some(text) = value.as_str() {
        let text = text.trim();
        return (!text.is_empty()).then(|| text.to_string());
    }

    if let Some(parts) = value.as_array() {
        let text = parts
            .iter()
            .filter_map(|part| {
                part.as_str()
                    .map(ToString::to_string)
                    .or_else(|| part["text"].as_str().map(ToString::to_string))
                    .or_else(|| part["content"].as_str().map(ToString::to_string))
            })
            .collect::<Vec<_>>()
            .join("");
        let text = text.trim().to_string();
        return (!text.is_empty()).then_some(text);
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_string_message_content() {
        let value = serde_json::json!({
            "choices": [{ "message": { "content": " hello " } }]
        });

        assert_eq!(extract_choice_text(&value).as_deref(), Some("hello"));
    }

    #[test]
    fn extracts_array_message_content() {
        let value = serde_json::json!({
            "choices": [{
                "message": {
                    "content": [
                        { "type": "text", "text": "hello" },
                        { "type": "text", "text": " world" }
                    ]
                }
            }]
        });

        assert_eq!(extract_choice_text(&value).as_deref(), Some("hello world"));
    }

    #[test]
    fn extracts_reasoning_content_when_content_is_empty() {
        let value = serde_json::json!({
            "choices": [{ "message": { "content": "", "reasoning_content": "reason" } }]
        });

        assert_eq!(extract_choice_text(&value).as_deref(), Some("reason"));
    }
}
