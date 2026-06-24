use std::sync::Arc;

use tokio::sync::{mpsc, Mutex, RwLock};

use crate::config::{AiEngineConfig, ProviderConfig};
use crate::error::{AiEngineError, AiEngineResult};
use crate::models::{
    AiResponse, AiStreamEvent, ChatMessage, CommandSuggestionData, TerminalAgentContext,
};
use crate::providers::{create_provider, AiProvider};
use crate::safety::classify_command_safety;

pub struct AiEngine {
    config: RwLock<AiEngineConfig>,
    provider: RwLock<AiProviderState>,
    state: Mutex<EngineState>,
}

enum AiProviderState {
    Ready(Arc<dyn AiProvider>),
    MissingApiKey,
    Invalid(String),
}

struct EngineState {
    output_buffer: String,
    is_busy: bool,
}

#[derive(Debug, Clone)]
pub enum AiAction {
    SuggestCommand { user_request: String },
    ExecuteDirectly { command: String },
}

impl AiEngine {
    pub fn new(config: AiEngineConfig, api_key: Option<String>) -> Self {
        let provider = match provider_api_key(&config.provider, api_key) {
            Some(api_key) => match create_provider(&config.provider, api_key) {
                Ok(provider) => AiProviderState::Ready(Arc::from(provider)),
                Err(error) => AiProviderState::Invalid(error.to_string()),
            },
            None => AiProviderState::MissingApiKey,
        };

        Self {
            config: RwLock::new(config),
            provider: RwLock::new(provider),
            state: Mutex::new(EngineState {
                output_buffer: String::new(),
                is_busy: false,
            }),
        }
    }

    pub async fn reconfigure(
        &self,
        provider_config: ProviderConfig,
        api_key: Option<String>,
    ) -> AiEngineResult<()> {
        let mut config = self.config.write().await;
        config.provider = provider_config.clone();
        let provider = match provider_api_key(&provider_config, api_key) {
            Some(api_key) => {
                AiProviderState::Ready(Arc::from(create_provider(&provider_config, api_key)?))
            }
            None => AiProviderState::MissingApiKey,
        };
        *self.provider.write().await = provider;
        Ok(())
    }

    pub async fn config(&self) -> AiEngineConfig {
        self.config.read().await.clone()
    }

    pub async fn is_configured(&self) -> bool {
        match &*self.provider.read().await {
            AiProviderState::Ready(provider) => provider.is_configured(),
            AiProviderState::MissingApiKey | AiProviderState::Invalid(_) => false,
        }
    }

    pub async fn process_input(
        &self,
        input: &str,
        terminal_output: &str,
    ) -> AiEngineResult<AiAction> {
        self.replace_output(terminal_output).await;
        let trimmed = input.trim();
        if Self::is_natural_language(trimmed) {
            Ok(AiAction::SuggestCommand {
                user_request: trimmed.to_string(),
            })
        } else {
            Ok(AiAction::ExecuteDirectly {
                command: trimmed.to_string(),
            })
        }
    }

    pub async fn suggest_command(
        &self,
        user_request: &str,
        context: &TerminalAgentContext,
    ) -> AiEngineResult<CommandSuggestionData> {
        let provider = self.get_provider().await?;
        let config = self.config.read().await;
        let clipped_output = clip_text(
            &context.recent_terminal_output,
            config.behavior.max_context_chars,
        );
        let messages = vec![
            ChatMessage {
                role: "system".to_string(),
                content: crate::prompts::COMMAND_SUGGESTION_SYSTEM_PROMPT.to_string(),
            },
            ChatMessage {
                role: "user".to_string(),
                content: serde_json::json!({
                    "query": user_request,
                    "recentTerminalOutput": clipped_output,
                })
                .to_string(),
            },
        ];

        let response = provider
            .chat(
                &messages,
                config.behavior.command_suggestion_temperature,
                Some(320),
                Some("json_object"),
            )
            .await?;
        match parse_command_suggestion(&response) {
            Ok(suggestion) => Ok(suggestion),
            Err(first_error) => {
                let retry_messages = vec![
                    ChatMessage {
                        role: "system".to_string(),
                        content: crate::prompts::COMMAND_SUGGESTION_SYSTEM_PROMPT.to_string(),
                    },
                    ChatMessage {
                        role: "user".to_string(),
                        content: serde_json::json!({
                            "query": user_request,
                            "recentTerminalOutput": clipped_output,
                            "previousInvalidResponse": response,
                            "fix": "Return only one valid JSON object with string fields command and explanation. No Markdown. No prose. If the query is a short Chinese operations phrase, classify the operations intent first, then infer one safe read-only Linux diagnostic command instead of refusing."
                        })
                        .to_string(),
                    },
                ];
                let retry_response = provider
                    .chat(&retry_messages, 0.0, Some(320), Some("json_object"))
                    .await?;
                parse_command_suggestion(&retry_response).map_err(|_| first_error)
            }
        }
    }

    pub async fn suggest_command_stream(
        &self,
        user_request: &str,
        terminal_output: &str,
        event_tx: mpsc::UnboundedSender<AiStreamEvent>,
    ) -> AiEngineResult<()> {
        self.mark_busy(true).await;
        let _ = event_tx.send(AiStreamEvent::ThinkingStart {
            request_summary: truncate_str(user_request, 88),
        });
        let context = TerminalAgentContext {
            conversation_id: String::new(),
            history_info_summary: String::new(),
            recent_terminal_output: terminal_output.to_string(),
        };

        let result = self.suggest_command(user_request, &context).await;
        self.mark_busy(false).await;

        match result {
            Ok(suggestion) => {
                let _ = event_tx.send(AiStreamEvent::Complete {
                    response: AiResponse::CommandSuggestion(suggestion),
                });
                Ok(())
            }
            Err(error) => {
                let _ = event_tx.send(AiStreamEvent::Error {
                    code: "suggestion_failed".to_string(),
                    message: error.to_string(),
                });
                Err(error)
            }
        }
    }

    pub async fn analyze_output_stream(
        &self,
        terminal_output: &str,
        event_tx: mpsc::UnboundedSender<AiStreamEvent>,
    ) -> AiEngineResult<()> {
        let provider = self.get_provider().await?;
        let config = self.config.read().await;
        let clipped_output = clip_text(terminal_output, config.behavior.max_terminal_output_chars);
        let _ = event_tx.send(AiStreamEvent::ThinkingStart {
            request_summary: "分析终端输出".to_string(),
        });

        let messages = vec![
            ChatMessage {
                role: "system".to_string(),
                content: crate::prompts::OUTPUT_ANALYSIS_SYSTEM_PROMPT.to_string(),
            },
            ChatMessage {
                role: "user".to_string(),
                content: format!("Please analyze this SSH terminal output:\n\n{clipped_output}"),
            },
        ];

        provider
            .chat_stream(
                &messages,
                config.behavior.output_analysis_temperature,
                Some(220),
                event_tx,
            )
            .await
    }

    pub async fn append_output(&self, text: &str) {
        let mut state = self.state.lock().await;
        state.output_buffer.push_str(text);
    }

    pub async fn clear_output(&self) {
        let mut state = self.state.lock().await;
        state.output_buffer.clear();
    }

    async fn replace_output(&self, text: &str) {
        let mut state = self.state.lock().await;
        state.output_buffer.clear();
        state.output_buffer.push_str(text);
    }

    async fn mark_busy(&self, value: bool) {
        self.state.lock().await.is_busy = value;
    }

    async fn get_provider(&self) -> AiEngineResult<Arc<dyn AiProvider>> {
        match &*self.provider.read().await {
            AiProviderState::Ready(provider) => Ok(provider.clone()),
            AiProviderState::MissingApiKey => Err(AiEngineError::ApiKeyMissing),
            AiProviderState::Invalid(error) => Err(AiEngineError::Config(error.clone())),
        }
    }

    fn is_natural_language(input: &str) -> bool {
        if input.is_empty() {
            return false;
        }
        if matches!(
            input,
            "是" | "好" | "嗯" | "可以" | "确认" | "继续" | "取消" | "否" | "不用"
        ) {
            return false;
        }
        input
            .chars()
            .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
    }
}

fn provider_api_key(config: &ProviderConfig, api_key: Option<String>) -> Option<String> {
    match api_key {
        Some(api_key) if !api_key.trim().is_empty() => Some(api_key),
        _ if config.provider_type == "custom" => Some(String::new()),
        _ => None,
    }
}

fn parse_command_suggestion(content: &str) -> AiEngineResult<CommandSuggestionData> {
    let json = extract_json_object(content)
        .ok_or_else(|| AiEngineError::Parse("AI 未按要求返回命令 JSON".to_string()))?;
    let value: serde_json::Value = serde_json::from_str(json).map_err(|error| {
        AiEngineError::Parse(format!("Command suggestion JSON parse failed: {error}"))
    })?;
    let command = value
        .get("command")
        .and_then(|value| value.as_str())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| AiEngineError::Parse("Command suggestion missed command".to_string()))?;
    let explanation = value
        .get("explanation")
        .and_then(|value| value.as_str())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| AiEngineError::Parse("Command suggestion missed explanation".to_string()))?;

    let safety = classify_command_safety(command);
    Ok(CommandSuggestionData {
        command: command.to_string(),
        explanation: explanation.to_string(),
        risk_level: safety.risk_level,
        risk_note: safety.risk_note,
        interactive: safety.interactive,
        interactive_note: safety.interactive_note,
    })
}

fn extract_json_object(content: &str) -> Option<&str> {
    let trimmed = content.trim();
    if trimmed.starts_with('{') && trimmed.ends_with('}') {
        return Some(trimmed);
    }

    if let Some(fenced) = trimmed
        .strip_prefix("```json")
        .or_else(|| trimmed.strip_prefix("```"))
        .and_then(|value| value.trim().strip_suffix("```"))
        .map(str::trim)
    {
        if fenced.starts_with('{') && fenced.ends_with('}') {
            return Some(fenced);
        }
    }

    extract_balanced_json_object(trimmed)
}

fn extract_balanced_json_object(content: &str) -> Option<&str> {
    let mut start = None;
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;

    for (index, character) in content.char_indices() {
        if start.is_none() {
            if character == '{' {
                start = Some(index);
                depth = 1;
            }
            continue;
        }

        if escaped {
            escaped = false;
            continue;
        }
        if character == '\\' && in_string {
            escaped = true;
            continue;
        }
        if character == '"' {
            in_string = !in_string;
            continue;
        }
        if in_string {
            continue;
        }

        match character {
            '{' => depth += 1,
            '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    let start = start?;
                    let end = index + character.len_utf8();
                    return Some(&content[start..end]);
                }
            }
            _ => {}
        }
    }

    None
}

fn clip_text(text: &str, max_chars: usize) -> String {
    text.chars()
        .rev()
        .take(max_chars)
        .collect::<String>()
        .chars()
        .rev()
        .collect()
}

fn truncate_str(value: &str, max_chars: usize) -> String {
    if value.chars().count() <= max_chars {
        value.to_string()
    } else {
        format!(
            "{}...",
            value
                .chars()
                .take(max_chars.saturating_sub(3))
                .collect::<String>()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_plain_json_object() {
        let content = r#"{"command":"ls","explanation":"列出文件"}"#;

        assert_eq!(extract_json_object(content), Some(content));
    }

    #[test]
    fn extracts_fenced_json_object() {
        let content = "```json\n{\"command\":\"ls\",\"explanation\":\"列出文件\"}\n```";

        assert_eq!(
            extract_json_object(content),
            Some(r#"{"command":"ls","explanation":"列出文件"}"#)
        );
    }

    #[test]
    fn extracts_json_object_embedded_in_text() {
        let content = "可以执行：{\"command\":\"ls\",\"explanation\":\"列出文件\"}。";

        assert_eq!(
            extract_json_object(content),
            Some(r#"{"command":"ls","explanation":"列出文件"}"#)
        );
    }

    #[test]
    fn ignores_braces_inside_json_string() {
        let content = "结果：{\"command\":\"printf '{x}'\",\"explanation\":\"打印文本\"}";

        assert_eq!(
            extract_json_object(content),
            Some(r#"{"command":"printf '{x}'","explanation":"打印文本"}"#)
        );
    }
}
