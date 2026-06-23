use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiEngineConfig {
    pub provider: ProviderConfig,
    pub behavior: BehaviorConfig,
}

impl Default for AiEngineConfig {
    fn default() -> Self {
        Self {
            provider: ProviderConfig::default(),
            behavior: BehaviorConfig::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderConfig {
    pub provider_type: String,
    pub base_url: String,
    pub api_key_encrypted: Option<String>,
    pub model: String,
    pub fast_model: String,
    pub timeout_seconds: u64,
    pub max_retries: u32,
}

impl Default for ProviderConfig {
    fn default() -> Self {
        Self {
            provider_type: "deepseek".to_string(),
            base_url: "https://api.deepseek.com".to_string(),
            api_key_encrypted: None,
            model: "deepseek-v4-pro".to_string(),
            fast_model: "deepseek-v4-flash".to_string(),
            timeout_seconds: 30,
            max_retries: 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BehaviorConfig {
    pub max_terminal_output_chars: usize,
    pub max_context_chars: usize,
    pub output_settle_ms: u64,
    pub auto_analyze_after_command: bool,
    pub command_suggestion_temperature: f32,
    pub output_analysis_temperature: f32,
}

impl Default for BehaviorConfig {
    fn default() -> Self {
        Self {
            max_terminal_output_chars: 12_000,
            max_context_chars: 3_000,
            output_settle_ms: 500,
            auto_analyze_after_command: true,
            command_suggestion_temperature: 0.1,
            output_analysis_temperature: 0.2,
        }
    }
}
