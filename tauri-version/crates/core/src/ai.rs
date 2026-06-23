use crate::models::{
    AiCommandPlan, AiCommandSuggestion, AiCommandSuggestionView, AiProviderSettings,
    DeepSeekTerminalExplainRequest, TerminalAgentContext,
};

// ── AI Request Builders ──────────────────────────────────────

pub fn build_deepseek_terminal_explain_request(
    settings: &AiProviderSettings,
    api_key: &str,
    terminal_output: &str,
) -> Result<DeepSeekTerminalExplainRequest, String> {
    let mut settings = settings.clone();
    settings.enforce_defaults();
    if api_key.trim().is_empty() {
        return Err("DeepSeek API Key is required".to_string());
    }

    let clipped_output = terminal_output
        .chars()
        .rev()
        .take(12_000)
        .collect::<String>()
        .chars()
        .rev()
        .collect::<String>();

    Ok(DeepSeekTerminalExplainRequest {
        url: format!("{}/chat/completions", AiProviderSettings::DEEPSEEK_BASE_URL),
        authorization: format!("Bearer {}", api_key.trim()),
        body: serde_json::json!({
            "model": settings.model,
            "temperature": 0.2,
            "messages": [
                {
                    "role": "system",
                    "content": "You are a Chinese AI operations assistant. Explain SSH terminal output in Chinese. Prioritize risks, likely causes, and the next read-only diagnostic command. If an action changes server state, remind the user to confirm it explicitly."
                },
                {
                    "role": "user",
                    "content": format!("Please analyze this SSH terminal output:\n\n{}", clipped_output)
                }
            ]
        }),
    })
}

pub fn build_deepseek_terminal_agent_request(
    settings: &AiProviderSettings,
    api_key: &str,
    user_request: &str,
    context: &TerminalAgentContext,
) -> Result<DeepSeekTerminalExplainRequest, String> {
    let mut settings = settings.clone();
    settings.enforce_defaults();
    if api_key.trim().is_empty() {
        return Err("DeepSeek API Key is required".to_string());
    }

    let clipped_output = context
        .recent_terminal_output
        .chars()
        .rev()
        .take(3_000)
        .collect::<String>()
        .chars()
        .rev()
        .collect::<String>();

    Ok(DeepSeekTerminalExplainRequest {
        url: format!("{}/chat/completions", AiProviderSettings::DEEPSEEK_BASE_URL),
        authorization: format!("Bearer {}", api_key.trim()),
        body: serde_json::json!({
            "model": AiProviderSettings::FAST_COMMAND_MODEL,
            "temperature": 0.1,
            "max_tokens": 180,
            "response_format": { "type": "json_object" },
            "messages": [
                {
                    "role": "system",
                    "content": "You are a Chinese SSH operations agent. The user describes an operations goal in Chinese. Return JSON only, no Markdown. Shape: {\"command\":\"one shell command\",\"explanation\":\"short Chinese explanation for why this command is suggested\"}. Return exactly one command. Do not return arrays or multi-step plans. Prefer read-only diagnostic commands."
                },
                {
                    "role": "user",
                    "content": serde_json::json!({
                        "query": user_request,
                        "recentTerminalOutput": clipped_output,
                    }).to_string()
                }
            ]
        }),
    })
}

// ── AI Response Parsers ──────────────────────────────────────

pub fn parse_deepseek_terminal_explain_response(response: &str) -> Result<String, String> {
    let value: serde_json::Value = serde_json::from_str(response)
        .map_err(|error| format!("DeepSeek 响应解析失败: {error}"))?;
    value
        .get("choices")
        .and_then(|choices| choices.get(0))
        .and_then(|choice| choice.get("message"))
        .and_then(|message| message.get("content"))
        .and_then(|content| content.as_str())
        .map(str::trim)
        .filter(|content| !content.is_empty())
        .map(ToString::to_string)
        .ok_or_else(|| "DeepSeek 响应中没有可显示的解释内容".to_string())
}

pub fn parse_deepseek_command_plan_response(response: &str) -> Result<AiCommandPlan, String> {
    let content = parse_deepseek_terminal_explain_response(response)?;
    let json = extract_json_object(&content)
        .ok_or_else(|| "DeepSeek 响应中没有 JSON 操作计划".to_string())?;
    let mut plan: AiCommandPlan = serde_json::from_str(json)
        .map_err(|error| format!("DeepSeek 操作计划解析失败: {error}"))?;
    if plan.steps.is_empty() && !plan.command_blocks.is_empty() {
        plan.steps = plan.command_blocks.clone();
    }
    if plan.command_blocks.is_empty() && !plan.steps.is_empty() {
        plan.command_blocks = plan.steps.clone();
    }
    Ok(plan)
}

pub fn parse_deepseek_command_suggestion_response(
    response: &str,
) -> Result<AiCommandSuggestionView, String> {
    let content = parse_deepseek_terminal_explain_response(response)?;
    let json = extract_json_object(&content)
        .ok_or_else(|| "DeepSeek response did not contain a JSON command suggestion".to_string())?;
    let suggestion: AiCommandSuggestion = serde_json::from_str(json)
        .map_err(|error| format!("DeepSeek command suggestion parse failed: {error}"))?;
    if suggestion.command.trim().is_empty() {
        return Err("DeepSeek command suggestion did not include a command".to_string());
    }
    if suggestion.explanation.trim().is_empty() {
        return Err("DeepSeek command suggestion did not include an explanation".to_string());
    }
    Ok(AiCommandSuggestion {
        command: suggestion.command.trim().to_string(),
        explanation: suggestion.explanation.trim().to_string(),
    }
    .with_safety_metadata())
}

fn extract_json_object(content: &str) -> Option<&str> {
    let trimmed = content.trim();
    if trimmed.starts_with('{') && trimmed.ends_with('}') {
        return Some(trimmed);
    }
    let fenced = trimmed
        .strip_prefix("```json")
        .or_else(|| trimmed.strip_prefix("```"))?
        .trim();
    let fenced = fenced.strip_suffix("```")?.trim();
    if fenced.starts_with('{') && fenced.ends_with('}') {
        Some(fenced)
    } else {
        None
    }
}

// ── Tests ────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{AiProviderSettings, TerminalAgentContext};

    fn deepseek_response(content: &str) -> String {
        serde_json::json!({
            "choices": [{"message": {"content": content}}]
        })
        .to_string()
    }

    #[test]
    fn explain_request_enforces_deepseek_defaults_and_clips_recent_output() {
        let settings = AiProviderSettings {
            base_url: "https://example.invalid".to_string(),
            anthropic_base_url: "https://example.invalid/anthropic".to_string(),
            model: "unsupported-model".to_string(),
            protected_api_key: None,
        };
        let terminal_output = format!("{}{}", "a".repeat(20), "b".repeat(12_000));
        let request =
            build_deepseek_terminal_explain_request(&settings, "  sk-test  ", &terminal_output)
                .expect("request should build");
        assert_eq!(request.url, "https://api.deepseek.com/chat/completions");
        assert_eq!(request.authorization, "Bearer sk-test");
        assert_eq!(request.body["model"], AiProviderSettings::DEFAULT_MODEL);
        assert_eq!(request.body["temperature"], serde_json::json!(0.2));
        let user_content = request.body["messages"][1]["content"]
            .as_str()
            .expect("user message should be text");
        assert!(!user_content.contains(&"a".repeat(20)));
        assert!(user_content.contains(&"b".repeat(100)));
    }

    #[test]
    fn command_plan_parser_accepts_fenced_json_and_mirrors_steps() {
        let content = r#"```json
{
  "summary": "Check load",
  "conversationId": "c1",
  "historyInfoSummary": "h1",
  "commandBlocks": [{"title": "Load", "command": "uptime", "risk": "read-only", "explanation": "check load"}]
}
```"#;
        let plan = parse_deepseek_command_plan_response(&deepseek_response(content))
            .expect("plan should parse");
        assert_eq!(plan.summary, "Check load");
        assert_eq!(plan.conversation_id, "c1");
        assert_eq!(plan.command_blocks.len(), 1);
        assert_eq!(plan.steps, plan.command_blocks);
    }

    #[test]
    fn command_suggestion_parser_accepts_one_command_with_explanation() {
        let content = r#"```json
{"command": "systemctl status nginx --no-pager", "explanation": "查看 nginx 服务当前状态。"}
```"#;
        let suggestion = parse_deepseek_command_suggestion_response(&deepseek_response(content))
            .expect("suggestion should parse");
        assert_eq!(suggestion.command, "systemctl status nginx --no-pager");
        assert_eq!(suggestion.explanation, "查看 nginx 服务当前状态。");
    }

    #[test]
    fn command_suggestion_request_uses_fast_model_and_small_context() {
        let settings = AiProviderSettings {
            base_url: "https://example.invalid".to_string(),
            anthropic_base_url: "https://example.invalid/anthropic".to_string(),
            model: "deepseek-v4-pro".to_string(),
            protected_api_key: None,
        };
        let context = TerminalAgentContext {
            conversation_id: String::new(),
            history_info_summary: String::new(),
            recent_terminal_output: format!("{}{}", "a".repeat(20), "b".repeat(3_000)),
        };
        let request =
            build_deepseek_terminal_agent_request(&settings, "sk-test", "查看负载", &context)
                .expect("request should build");
        assert_eq!(
            request.body["model"],
            AiProviderSettings::FAST_COMMAND_MODEL
        );
        assert_eq!(request.body["max_tokens"], serde_json::json!(180));
        assert_eq!(
            request.body["response_format"],
            serde_json::json!({"type": "json_object"})
        );
        let user_content = request.body["messages"][1]["content"]
            .as_str()
            .expect("user message should be text");
        assert!(!user_content.contains(&"a".repeat(20)));
        assert!(user_content.contains(&"b".repeat(100)));
    }

    #[test]
    fn command_suggestion_parser_rejects_multiple_commands() {
        let content = r#"{"commands": ["uptime", "free -h"], "explanation": "查看负载。"}"#;
        parse_deepseek_command_suggestion_response(&deepseek_response(content))
            .expect_err("multiple commands should not parse");
    }
}
