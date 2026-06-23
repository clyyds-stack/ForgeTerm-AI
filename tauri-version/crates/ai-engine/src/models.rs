use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum AiResponse {
    #[serde(rename = "command_suggestion")]
    CommandSuggestion(CommandSuggestionData),
    #[serde(rename = "output_analysis")]
    OutputAnalysis(OutputAnalysisData),
    #[serde(rename = "error")]
    Error(AiErrorData),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandSuggestionData {
    pub command: String,
    pub explanation: String,
    pub risk_level: String,
    pub risk_note: String,
    pub interactive: bool,
    pub interactive_note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutputAnalysisData {
    pub analysis: String,
    pub recovery: String,
    pub error_detected: bool,
    pub error_cue: Option<String>,
    pub risk_indicators: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiErrorData {
    pub code: String,
    pub message: String,
    pub retryable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "event", content = "payload")]
pub enum AiStreamEvent {
    #[serde(rename = "thinking_start")]
    ThinkingStart { request_summary: String },
    #[serde(rename = "thinking_progress")]
    ThinkingProgress { token_count: u32, elapsed_ms: u64 },
    #[serde(rename = "stream_chunk")]
    StreamChunk { delta: String },
    #[serde(rename = "complete")]
    Complete { response: AiResponse },
    #[serde(rename = "error")]
    Error { code: String, message: String },
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalAgentContext {
    pub conversation_id: String,
    pub history_info_summary: String,
    pub recent_terminal_output: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalOperationsMemory {
    #[serde(default)]
    pub recent_connections: Vec<RecentConnection>,
    #[serde(default)]
    pub ai_suggestion_history: Vec<AiSuggestionHistoryEntry>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentConnection {
    #[serde(default)]
    pub name: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    #[serde(default)]
    pub password: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protected_password: Option<String>,
    pub last_connected_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiSuggestionHistoryEntry {
    pub user_request: String,
    pub command: String,
    pub explanation: String,
    pub risk_level: String,
    pub outcome: String,
    pub connection_target: String,
    pub created_at: String,
}
