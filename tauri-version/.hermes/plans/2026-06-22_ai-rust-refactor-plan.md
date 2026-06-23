# AI 后端 Rust 全量重构计划

> **For Hermes:** Use subagent-driven-development skill to implement this plan task-by-task.

**Goal:** 将 AI 核心逻辑从前端 JS 全部迁移到 Rust 后端，前端退化为纯展示层。

**Architecture:** 
- 创建 `crates/ai-engine/` 作为独立 Rust crate，包含 AI 服务编排、流式响应、多 Provider 抽象、对话状态管理
- 前端通过 Tauri `invoke` + `listen` (event) 双通道与 Rust AI Engine 通信
- 命令式调用（invoke）用于触发动作，事件推送（emit）用于流式结果和状态变更

**Tech Stack:** 
- Rust: `reqwest` (HTTP client), `tokio` (async runtime), `serde`/`serde_json` (序列化) 
- 流式: `reqwest` streaming + `tokio::sync::broadcast` 
- 加密: Windows DPAPI (已有), 可选 `ring` for cross-platform
- 前端: 现有 Vanilla JS + Tauri event system

---

## 阶段 0：当前状态前置分析

### 0.1 前端 AI 逻辑全量清单

| 文件 | 职责 | 是否迁移到Rust |
|------|------|:---:|
| `src/ai/aiClient.js` | Tauri invoke 封装 (4方法) | ✅ 全部重写 |
| `src/terminal/terminalWorkspaceRuntime.js` | AI编排器 (handleNaturalLanguageRequest, analyzeOutput, 状态机) | ✅ 核心迁移 |
| `src/terminal/commandPolicy.js` | 输入分类 (中/英文判断) | ✅ 迁移 |
| `src/js/aiPopup.js` | 灯泡弹窗UI | ❌ 保留前端 |
| `src/js/aiTerminalOutput.js` | 终端内嵌ANSI输出 | ❌ 保留前端 |
| `src/ai/aiThinkingView.js` | 思考中指示器 | ❌ 保留前端 |
| `src/ai/commandDialogView.js` | 命令确认弹窗 | ❌ 保留前端 |
| `src/ai/aiConfigurationView.js` | 配置摘要 | ❌ 保留前端 |

### 0.2 后端 Rust AI 逻辑全量清单

| 文件 | 职责 | 重构后 |
|------|------|:---:|
| `src-tauri/src/main.rs` (AI部分) | 4个Tauri命令 | 简化为event桥接 |
| `src-tauri/src/deepseek_client.rs` | HTTP发送 | 合并到ai-engine |
| `src-tauri/src/ai_settings_store.rs` | 配置存储 | 合并到ai-engine |
| `crates/core/src/ai.rs` | 请求构建/响应解析 | 合并到ai-engine |
| `crates/core/src/models.rs` (AI部分) | AI数据模型 | 增强后保留 |

---

## 阶段 1：AI Engine Crate 骨架搭建

### Task 1.1: 创建 `crates/ai-engine/` 目录和 Cargo.toml

**目标：** 建立独立 Rust crate

**文件：**
- 创建: `crates/ai-engine/Cargo.toml`
- 创建: `crates/ai-engine/src/lib.rs`
- 创建: `crates/ai-engine/src/error.rs`
- 创建: `crates/ai-engine/src/config.rs`

**Step 1: Cargo.toml**

```toml
[package]
name = "ai-engine"
version = "0.1.0"
edition = "2021"

[dependencies]
serde = { version = "1", features = ["derive"] }
serde_json = "1"
reqwest = { version = "0.12", default-features = false, features = ["json", "stream", "rustls-tls"] }
tokio = { version = "1", features = ["sync", "macros", "time"] }
thiserror = "2"
chrono = { version = "0.4", features = ["serde"] }
```

**Step 2: lib.rs 模块声明**

```rust
pub mod config;
pub mod error;
pub mod models;
pub mod providers;
pub mod engine;
pub mod store;
```

**Step 3: error.rs 统一错误类型**

```rust
use thiserror::Error;

#[derive(Error, Debug)]
pub enum AiEngineError {
    #[error("Provider error: {0}")]
    Provider(String),
    #[error("Configuration error: {0}")]
    Config(String),
    #[error("API key not configured")]
    ApiKeyMissing,
    #[error("Network error: {0}")]
    Network(#[from] reqwest::Error),
    #[error("Parse error: {0}")]
    Parse(String),
    #[error("Store error: {0}")]
    Store(String),
    #[error("Timeout")]
    Timeout,
    #[error("Cancelled")]
    Cancelled,
}

pub type AiEngineResult<T> = Result<T, AiEngineError>;
```

**Step 4: config.rs 配置管理**

```rust
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiEngineConfig {
    pub provider: ProviderConfig,
    pub behavior: BehaviorConfig,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderConfig {
    pub provider_type: String,        // "deepseek" | "openai" | "anthropic"
    pub base_url: String,
    pub api_key_encrypted: Option<String>,
    pub model: String,
    pub fast_model: String,           // for quick command suggestions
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BehaviorConfig {
    pub max_terminal_output_chars: usize,   // 分析时截断输出长度
    pub max_context_chars: usize,           // 命令建议时上下文长度
    pub output_settle_ms: u64,              // 输出停歇检测窗口
    pub auto_analyze_after_command: bool,   // 命令执行后自动分析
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
```

**验证：** `cargo check -p ai-engine`

---

### Task 1.2: 迁移 AI 数据模型到 ai-engine

**目标：** 从 `crates/core/src/models.rs` 提取 AI 模型，增强后放入 ai-engine

**文件：**
- 创建: `crates/ai-engine/src/models.rs`
- 修改: `crates/core/src/models.rs` (删除 AI 部分，保留非 AI 模型)

**models.rs 核心结构：**

```rust
use serde::{Deserialize, Serialize};

// ── AI 消息类型 ──
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessage {
    pub role: String,       // "system" | "user" | "assistant"
    pub content: String,
}

// ── AI 请求类型 ──
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiChatRequest {
    pub messages: Vec<ChatMessage>,
    pub stream: bool,
    pub temperature: Option<f32>,
    pub max_tokens: Option<u32>,
    pub response_format: Option<ResponseFormat>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResponseFormat {
    #[serde(rename = "type")]
    pub format_type: String,  // "json_object" | "text"
}

// ── 统一 AI 响应 ──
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

// ── 流式事件 ──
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

// ── 对话上下文 ──
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalAgentContext {
    pub conversation_id: String,
    pub history_info_summary: String,
    pub recent_terminal_output: String,
}

// ── AI 操作历史 ──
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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalOperationsMemory {
    #[serde(default)]
    pub recent_connections: Vec<RecentConnection>,
    #[serde(default)]
    pub ai_suggestion_history: Vec<AiSuggestionHistoryEntry>,
}

// 保持 RecentConnection 原有结构...
```

**验证：** `cargo check -p ai-engine`

---

## 阶段 2：多 Provider 抽象层

### Task 2.1: 定义 Provider trait

**目标：** 抽象 AI Provider，支持 DeepSeek 及其他

**文件：**
- 创建: `crates/ai-engine/src/providers/mod.rs`
- 创建: `crates/ai-engine/src/providers/deepseek.rs`
- 创建: `crates/ai-engine/src/providers/openai_compatible.rs`

**providers/mod.rs — Provider trait：**

```rust
use async_trait::async_trait;
use crate::error::AiEngineResult;
use crate::models::{AiStreamEvent, ChatMessage};
use crate::config::ProviderConfig;
use tokio::sync::mpsc;

#[async_trait]
pub trait AiProvider: Send + Sync {
    /// Provider 标识名
    fn name(&self) -> &str;
    
    /// 是否配置完整（API key 已设置）
    fn is_configured(&self) -> bool;
    
    /// 发送聊天请求（非流式），返回完整响应文本
    async fn chat(
        &self,
        messages: &[ChatMessage],
        temperature: f32,
        max_tokens: Option<u32>,
        response_format: Option<&str>,
    ) -> AiEngineResult<String>;
    
    /// 发送流式聊天请求，通过 channel 推送事件
    async fn chat_stream(
        &self,
        messages: &[ChatMessage],
        temperature: f32,
        max_tokens: Option<u32>,
        event_tx: mpsc::UnboundedSender<AiStreamEvent>,
    ) -> AiEngineResult<()>;
    
    /// 模型列表
    fn available_models(&self) -> &[&str];
    
    /// 默认模型
    fn default_model(&self) -> &str;
    
    /// 快速模型（命令建议用）
    fn fast_model(&self) -> &str;
}

/// 工厂函数：根据配置创建 Provider
pub fn create_provider(config: &ProviderConfig) -> AiEngineResult<Box<dyn AiProvider>> {
    match config.provider_type.as_str() {
        "deepseek" => {
            let api_key = decrypt_api_key(config.api_key_encrypted.as_deref())?;
            Ok(Box::new(DeepSeekProvider::new(
                &config.base_url,
                &api_key,
                &config.model,
                &config.fast_model,
                config.timeout_seconds,
            )))
        }
        "openai" | "openai-compatible" => {
            let api_key = decrypt_api_key(config.api_key_encrypted.as_deref())?;
            Ok(Box::new(OpenAiCompatibleProvider::new(
                &config.base_url,
                &api_key,
                &config.model,
                &config.fast_model,
                config.timeout_seconds,
            )))
        }
        other => Err(crate::error::AiEngineError::Config(
            format!("Unknown provider type: {other}")
        )),
    }
}
```

**providers/deepseek.rs — DeepSeek 实现：**

```rust
use async_trait::async_trait;
use reqwest::Client;
use std::time::Duration;
use tokio::sync::mpsc;
use crate::error::{AiEngineError, AiEngineResult};
use crate::models::{AiStreamEvent, ChatMessage};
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
}

#[async_trait]
impl AiProvider for DeepSeekProvider {
    fn name(&self) -> &str { "deepseek" }
    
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
        let mut body = serde_json::json!({
            "model": &self.model,
            "temperature": temperature,
            "messages": messages,
            "stream": false,
        });
        if let Some(mt) = max_tokens {
            body["max_tokens"] = serde_json::json!(mt);
        }
        if let Some(rf) = response_format {
            body["response_format"] = serde_json::json!({"type": rf});
        }
        
        let response = self.client
            .post(self.chat_url())
            .header("Authorization", format!("Bearer {}", self.api_key))
            .header("Content-Type", "application/json")
            .json(&body)
            .timeout(self.timeout)
            .send()
            .await?;
        
        let status = response.status();
        let text = response.text().await?;
        
        if !status.is_success() {
            return Err(AiEngineError::Provider(format!("HTTP {status}: {text}")));
        }
        
        // 解析 OpenAI 格式响应
        let value: serde_json::Value = serde_json::from_str(&text)
            .map_err(|e| AiEngineError::Parse(format!("Invalid JSON: {e}")))?;
        
        value["choices"][0]["message"]["content"]
            .as_str()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .ok_or_else(|| AiEngineError::Parse("No content in response".to_string()))
    }
    
    async fn chat_stream(
        &self,
        messages: &[ChatMessage],
        temperature: f32,
        max_tokens: Option<u32>,
        event_tx: mpsc::UnboundedSender<AiStreamEvent>,
    ) -> AiEngineResult<()> {
        let mut body = serde_json::json!({
            "model": &self.model,
            "temperature": temperature,
            "messages": messages,
            "stream": true,
        });
        if let Some(mt) = max_tokens {
            body["max_tokens"] = serde_json::json!(mt);
        }
        
        let response = self.client
            .post(self.chat_url())
            .header("Authorization", format!("Bearer {}", self.api_key))
            .header("Content-Type", "application/json")
            .json(&body)
            .timeout(self.timeout)
            .send()
            .await?;
        
        if !response.status().is_success() {
            let text = response.text().await?;
            let _ = event_tx.send(AiStreamEvent::Error {
                code: "http_error".to_string(),
                message: text,
            });
            return Err(AiEngineError::Provider(format!("HTTP error")));
        }
        
        // 流式读取 SSE
        use futures_util::StreamExt;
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
                        response: crate::models::AiResponse::OutputAnalysis(
                            crate::models::OutputAnalysisData {
                                analysis: full_content.clone(),
                                recovery: String::new(),
                                error_detected: false,
                                error_cue: None,
                                risk_indicators: vec![],
                            }
                        ),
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
        
        Ok(())
    }
    
    fn available_models(&self) -> &[&str] {
        &["deepseek-v4-pro", "deepseek-v4-flash"]
    }
    
    fn default_model(&self) -> &str { &self.model }
    fn fast_model(&self) -> &str { &self.fast_model }
}
```

**验证：** `cargo check -p ai-engine`

---

### Task 2.2: 实现 OpenAI 兼容 Provider

**目标：** 通用 OpenAI API 兼容 Provider，可接入任何兼容接口

**文件：** `crates/ai-engine/src/providers/openai_compatible.rs`

```rust
// 与 DeepSeekProvider 结构类似，chat_url 可配置
// 核心区别：base_url 由用户指定，不做硬编码
// available_models 从配置读取

use async_trait::async_trait;
// ... (完整实现类似 deepseek.rs)
```

**验证：** `cargo check -p ai-engine`

---

## 阶段 3：AI Engine 核心编排

### Task 3.1: 创建 AI Engine 主控制器

**目标：** 统一的 AI 服务入口，管理 Provider、历史、状态

**文件：**
- 创建: `crates/ai-engine/src/engine.rs`
- 创建: `crates/ai-engine/src/prompts.rs` (system prompts 管理)
- 创建: `crates/ai-engine/src/safety.rs` (命令安全分类)

**engine.rs — AiEngine 主结构：**

```rust
use std::sync::Arc;
use tokio::sync::{Mutex, mpsc, RwLock};
use crate::config::{AiEngineConfig, ProviderConfig, BehaviorConfig};
use crate::error::AiEngineResult;
use crate::models::*;
use crate::providers::{AiProvider, create_provider};

pub struct AiEngine {
    config: RwLock<AiEngineConfig>,
    provider: RwLock<Option<Box<dyn AiProvider>>>,
    state: Mutex<EngineState>,
}

struct EngineState {
    conversation_history: Vec<ChatMessage>,
    output_buffer: String,
    is_busy: bool,
    is_configured: bool,
}

impl AiEngine {
    pub fn new(config: AiEngineConfig) -> Self {
        let provider = create_provider(&config.provider)
            .map(|p| (p, true))
            .unwrap_or_else(|_| (None, false))
            .0; // simplified for illustration
        
        Self {
            config: RwLock::new(config),
            provider: RwLock::new(provider),
            state: Mutex::new(EngineState {
                conversation_history: Vec::new(),
                output_buffer: String::new(),
                is_busy: false,
                is_configured: provider_is_some,
            }),
        }
    }
    
    /// 更新 Provider 配置
    pub async fn reconfigure(&self, provider_config: ProviderConfig) -> AiEngineResult<()> {
        let new_provider = create_provider(&provider_config)?;
        let is_configured = new_provider.is_configured();
        *self.provider.write().await = Some(new_provider);
        let mut config = self.config.write().await;
        config.provider = provider_config;
        let mut state = self.state.lock().await;
        state.is_configured = is_configured;
        Ok(())
    }
    
    /// 判断输入类型并路由
    pub async fn process_input(
        &self,
        input: &str,
        terminal_output: &str,
    ) -> AiEngineResult<AiAction> {
        if Self::is_natural_language(input) {
            Ok(AiAction::SuggestCommand {
                user_request: input.to_string(),
            })
        } else {
            Ok(AiAction::ExecuteDirectly {
                command: input.to_string(),
            })
        }
    }
    
    /// 生成命令建议（流式）
    pub async fn suggest_command_stream(
        &self,
        user_request: &str,
        terminal_output: &str,
        event_tx: mpsc::UnboundedSender<AiStreamEvent>,
    ) -> AiEngineResult<()> {
        let provider = self.get_provider().await?;
        let config = self.config.read().await;
        
        let clipped_output = clip_text(terminal_output, config.behavior.max_context_chars);
        
        // 发送 thinking_start
        let _ = event_tx.send(AiStreamEvent::ThinkingStart {
            request_summary: truncate_str(user_request, 88),
        });
        
        let messages = vec![
            ChatMessage {
                role: "system".into(),
                content: prompts::COMMAND_SUGGESTION_SYSTEM_PROMPT.into(),
            },
            ChatMessage {
                role: "user".into(),
                content: serde_json::json!({
                    "query": user_request,
                    "recentTerminalOutput": clipped_output,
                }).to_string(),
            },
        ];
        
        // 使用 response_format json_object 约束输出
        let response = provider.chat(
            &messages,
            config.behavior.command_suggestion_temperature,
            Some(180),
            Some("json_object"),
        ).await?;
        
        let suggestion = parse_command_suggestion(&response)?;
        
        let _ = event_tx.send(AiStreamEvent::Complete {
            response: AiResponse::CommandSuggestion(suggestion),
        });
        
        Ok(())
    }
    
    /// 分析终端输出（流式）
    pub async fn analyze_output_stream(
        &self,
        terminal_output: &str,
        event_tx: mpsc::UnboundedSender<AiStreamEvent>,
    ) -> AiEngineResult<()> {
        let provider = self.get_provider().await?;
        let config = self.config.read().await;
        
        let clipped_output = clip_text_rev(terminal_output, config.behavior.max_terminal_output_chars);
        
        let _ = event_tx.send(AiStreamEvent::ThinkingStart {
            request_summary: "分析终端输出".to_string(),
        });
        
        let messages = vec![
            ChatMessage {
                role: "system".into(),
                content: prompts::OUTPUT_ANALYSIS_SYSTEM_PROMPT.into(),
            },
            ChatMessage {
                role: "user".into(),
                content: format!("Please analyze this SSH terminal output:\n\n{clipped_output}"),
            },
        ];
        
        // 使用流式响应
        provider.chat_stream(
            &messages,
            config.behavior.output_analysis_temperature,
            None,
            event_tx,
        ).await?;
        
        Ok(())
    }
    
    /// 记录 AI 建议到历史
    pub async fn record_suggestion(&self, entry: AiSuggestionHistoryEntry) -> AiEngineResult<()> {
        // 由 store 层实现持久化
        Ok(())
    }
    
    /// 更新终端输出缓冲区
    pub async fn append_output(&self, text: &str) {
        let mut state = self.state.lock().await;
        state.output_buffer.push_str(text);
    }
    
    /// 清空输出缓冲区
    pub async fn clear_output(&self) {
        let mut state = self.state.lock().await;
        state.output_buffer.clear();
    }
    
    // ── Private helpers ──
    
    async fn get_provider(&self) -> AiEngineResult<Box<dyn AiProvider>> {
        // simplified - in real code handle RwLock properly
        self.provider.read().await
            .as_ref()
            .cloned()
            .ok_or_else(|| crate::error::AiEngineError::ApiKeyMissing)
    }
    
    fn is_natural_language(input: &str) -> bool {
        let trimmed = input.trim();
        if trimmed.is_empty() { return false; }
        // 短确认词直接执行
        if matches!(trimmed, "是" | "好" | "嗯" | "可以" | "确认" | "继续" | "取消" | "否" | "不用") {
            return false;
        }
        // 包含中文字符
        trimmed.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
    }
}

fn clip_text(text: &str, max_chars: usize) -> String {
    text.chars().rev().take(max_chars).collect::<String>()
        .chars().rev().collect()
}

fn clip_text_rev(text: &str, max_chars: usize) -> String {
    clip_text(text, max_chars)  // same logic
}

fn truncate_str(s: &str, max_len: usize) -> String {
    if s.chars().count() <= max_len {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(max_len - 1).collect::<String>())
    }
}

#[derive(Debug, Clone)]
pub enum AiAction {
    SuggestCommand { user_request: String },
    ExecuteDirectly { command: String },
}
```

**prompts.rs — System Prompts 管理：**

```rust
pub const COMMAND_SUGGESTION_SYSTEM_PROMPT: &str = 
    "You are a Chinese SSH operations agent. The user describes an operations goal in Chinese. \
     Return JSON only, no Markdown. \
     Shape: {\"command\":\"one shell command\",\"explanation\":\"short Chinese explanation for why this command is suggested\"}. \
     Return exactly one command. Do not return arrays or multi-step plans. Prefer read-only diagnostic commands.";

pub const OUTPUT_ANALYSIS_SYSTEM_PROMPT: &str = 
    "You are a Chinese AI operations assistant. Explain SSH terminal output in Chinese. \
     Prioritize risks, likely causes, and the next read-only diagnostic command. \
     If an action changes server state, remind the user to confirm it explicitly.";
```

**safety.rs — 命令安全分类：**

```rust
/// 从 crates/core/src/models.rs 迁移 classify_ai_command_safety 逻辑
pub struct CommandSafety {
    pub risk_level: String,     // "low" | "medium" | "high"
    pub risk_note: String,
    pub interactive: bool,
    pub interactive_note: String,
}

pub fn classify_command_safety(command: &str) -> CommandSafety {
    // 迁移现有逻辑，增强分类规则
    // ...
}
```

**验证：** `cargo check -p ai-engine`

---

### Task 3.2: 实现持久化存储层

**目标：** 配置和操作历史的文件存储 + DPAPI 加密

**文件：**
- 创建: `crates/ai-engine/src/store.rs`

```rust
use std::path::PathBuf;
use crate::config::ProviderConfig;
use crate::models::LocalOperationsMemory;
use crate::error::AiEngineResult;

pub struct AiStore {
    data_dir: PathBuf,
}

impl AiStore {
    pub fn new(data_dir: PathBuf) -> Self {
        Self { data_dir }
    }
    
    pub fn load_provider_config(&self) -> AiEngineResult<ProviderConfig> {
        // 从 ai-settings.json 读取
        // DPAPI 解密 api_key
    }
    
    pub fn save_provider_config(&self, config: &ProviderConfig) -> AiEngineResult<()> {
        // 保存到 ai-settings.json
        // DPAPI 加密 api_key
    }
    
    pub fn load_memory(&self) -> AiEngineResult<LocalOperationsMemory> {
        // 从 local-operations-memory.json 读取
    }
    
    pub fn save_memory(&self, memory: &LocalOperationsMemory) -> AiEngineResult<()> {
        // 保存（脱敏处理）
    }
    
    pub fn protect_secret(&self, secret: &str) -> AiEngineResult<String> {
        // Windows DPAPI 加密
    }
    
    pub fn unprotect_secret(&self, encrypted: &str) -> AiEngineResult<String> {
        // Windows DPAPI 解密
    }
    
    fn settings_path(&self) -> PathBuf {
        self.data_dir.join("ai-settings.json")
    }
    
    fn memory_path(&self) -> PathBuf {
        self.data_dir.join("local-operations-memory.json")
    }
}
```

**验证：** `cargo check -p ai-engine`

---

## 阶段 4：Tauri 命令重构

### Task 4.1: 在 main.rs 中集成 AiEngine

**目标：** 替换现有 4 个 AI Tauri 命令为新的统一接口

**文件：**
- 修改: `src-tauri/src/main.rs` (AI 命令部分)
- 修改: `src-tauri/Cargo.toml` (添加 ai-engine 依赖)
- 创建: `src-tauri/src/ai_bridge.rs` (AI 桥接层，隔离 main.rs)

**Cargo.toml 新增：**

```toml
[dependencies.ai-engine]
path = "../crates/ai-engine"
```

**ai_bridge.rs — Tauri 命令与 AiEngine 的桥接：**

```rust
use ai_engine::config::{AiEngineConfig, ProviderConfig, BehaviorConfig};
use ai_engine::engine::AiEngine;
use ai_engine::models::*;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};

pub struct AiBridge {
    engine: Arc<AiEngine>,
    app_handle: AppHandle,
}

impl AiBridge {
    pub fn new(app_handle: AppHandle, data_dir: std::path::PathBuf) -> Self {
        let store = ai_engine::store::AiStore::new(data_dir);
        let provider_config = store.load_provider_config().unwrap_or_default();
        let config = AiEngineConfig {
            provider: provider_config,
            behavior: BehaviorConfig::default(),
        };
        Self {
            engine: Arc::new(AiEngine::new(config)),
            app_handle,
        }
    }
    
    pub fn engine(&self) -> &Arc<AiEngine> {
        &self.engine
    }
    
    /// 向前端推送流式事件
    pub fn emit_stream_event(&self, event: &AiStreamEvent) {
        let _ = self.app_handle.emit("ai-stream-event", serde_json::to_value(event).unwrap_or_default());
    }
    
    /// 向前端推送分析结果
    pub fn emit_analysis(&self, analysis: &OutputAnalysisData) {
        let _ = self.app_handle.emit("ai-output-analysis", serde_json::to_value(analysis).unwrap_or_default());
    }
}

// ── Tauri Commands ──

#[tauri::command]
async fn ai_process_input(
    bridge: State<'_, AiBridge>,
    input: String,
    terminal_output: String,
) -> Result<serde_json::Value, String> {
    let engine = bridge.engine();
    let action = engine.process_input(&input, &terminal_output)
        .await
        .map_err(|e| e.to_string())?;
    
    match action {
        AiAction::ExecuteDirectly { command } => Ok(serde_json::json!({
            "type": "execute_directly",
            "command": command,
        })),
        AiAction::SuggestCommand { user_request } => {
            let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
            let engine_clone = engine.clone();
            let bridge_handle = bridge.inner().clone();
            
            // Spawn async task for streaming
            tokio::spawn(async move {
                if let Err(e) = engine_clone.suggest_command_stream(
                    &user_request,
                    &terminal_output,
                    tx,
                ).await {
                    bridge_handle.emit_stream_event(&AiStreamEvent::Error {
                        code: "suggestion_failed".into(),
                        message: e.to_string(),
                    });
                }
            });
            
            // Forward events to frontend
            while let Some(event) = rx.recv().await {
                bridge.emit_stream_event(&event);
            }
            
            Ok(serde_json::json!({"type": "suggestion_requested"}))
        }
    }
}

#[tauri::command]
async fn ai_analyze_output(
    bridge: State<'_, AiBridge>,
    terminal_output: String,
) -> Result<(), String> {
    let engine = bridge.engine();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let engine_clone = engine.clone();
    
    tokio::spawn(async move {
        if let Err(e) = engine_clone.analyze_output_stream(&terminal_output, tx).await {
            // error handling
        }
    });
    
    while let Some(event) = rx.recv().await {
        bridge.emit_stream_event(&event);
    }
    
    Ok(())
}

#[tauri::command]
fn ai_get_config(bridge: State<'_, AiBridge>) -> Result<serde_json::Value, String> {
    let store = ai_engine::store::AiStore::new(get_data_dir());
    let config = store.load_provider_config().map_err(|e| e.to_string())?;
    Ok(serde_json::json!({
        "provider": config.provider_type,
        "baseUrl": config.base_url,
        "model": config.model,
        "fastModel": config.fast_model,
        "configured": config.api_key_encrypted.is_some(),
    }))
}

#[tauri::command]
fn ai_save_config(
    bridge: State<'_, AiBridge>,
    api_key: String,
    model: String,
) -> Result<serde_json::Value, String> {
    let store = ai_engine::store::AiStore::new(get_data_dir());
    let mut config = store.load_provider_config().map_err(|e| e.to_string())?;
    
    let encrypted = if api_key.trim().is_empty() {
        None
    } else {
        Some(store.protect_secret(api_key.trim()).map_err(|e| e.to_string())?)
    };
    
    config.api_key_encrypted = encrypted;
    config.model = model;
    store.save_provider_config(&config).map_err(|e| e.to_string())?;
    
    // Reconfigure engine
    let engine = bridge.engine();
    tokio::task::block_in_place(|| {
        tokio::runtime::Handle::current().block_on(engine.reconfigure(config.clone()))
    }).map_err(|e| e.to_string())?;
    
    Ok(serde_json::json!({
        "configured": config.api_key_encrypted.is_some(),
        "model": config.model,
    }))
}

fn get_data_dir() -> std::path::PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("AI Operations Assistant")
}
```

**main.rs 修改：**

```rust
// 移除旧模块引用
// mod deepseek_client;        → 删除或保留兼容
// mod ai_settings_store;      → 合并到 ai-engine

mod ai_bridge;

// main() 中:
.manage(ai_bridge::AiBridge::new(
    app.handle(),
    get_data_dir(),
))
.invoke_handler(tauri::generate_handler![
    // ... 原有 SSH/文件命令保留 ...
    ai_bridge::ai_process_input,
    ai_bridge::ai_analyze_output,
    ai_bridge::ai_get_config,
    ai_bridge::ai_save_config,
])
```

**验证：** `cargo check` (确保全项目编译通过)

---

## 阶段 5：前端适配

### Task 5.1: 重构前端 AI 客户端

**目标：** 简化 `aiClient.js`，对接新的 Rust API

**文件：**
- 修改: `src/ai/aiClient.js`
- 修改: `src/terminal/terminalWorkspaceRuntime.js`
- 修改: `src/main.js`

**aiClient.js 重构：**

```javascript
export function createAiClient(invokeCommand, listenEvent) {
  // 流式事件监听器
  const streamListeners = new Set();
  
  // 监听 Rust 后端推送的流式事件
  listenEvent('ai-stream-event', (event) => {
    for (const listener of streamListeners) {
      listener(event.payload);
    }
  });
  
  return {
    // ── 配置 ──
    loadConfig() {
      return invokeCommand('ai_get_config');
    },
    async saveConfig(apiKey, model) {
      return invokeCommand('ai_save_config', { apiKey, model });
    },
    
    // ── 输入处理（统一入口）──
    async processInput(input, terminalOutput) {
      return invokeCommand('ai_process_input', { input, terminalOutput });
    },
    
    // ── 输出分析 ──
    async analyzeOutput(terminalOutput) {
      return invokeCommand('ai_analyze_output', { terminalOutput });
    },
    
    // ── 流式事件订阅 ──
    onStreamEvent(listener) {
      streamListeners.add(listener);
      return () => streamListeners.delete(listener);
    },
  };
}
```

**terminalWorkspaceRuntime.js 重构：**

```javascript
// handleNaturalLanguageRequest 简化为:
async function handleNaturalLanguageRequest(input) {
  if (aiBusy) { /* ... */ return; }
  if (!aiConfigured) { /* ... */ return; }
  
  aiBusy = true;
  onAiThinking({ active: true, request: input, message: '正在生成命令...' });
  
  const action = await aiClient.processInput(input, outputBuffer);
  
  if (action.type === 'execute_directly') {
    // 直接发送到 SSH
    await sendTerminalData(`${action.command}\r`);
    aiBusy = false;
    return;
  }
  
  // action.type === 'suggestion_requested'
  // 流式事件会通过 onStreamEvent 推送，在 main.js 中处理
}

// analyzeOutput 简化为:
async function analyzeOutput() {
  if (!aiConfigured) return;
  aiClient.analyzeOutput(outputBuffer);
  // 结果通过流式事件推送
}
```

**main.js 新增流式事件处理：**

```javascript
// 在 main.js 初始化处
aiClient.onStreamEvent((event) => {
  switch (event.event) {
    case 'thinking_start':
      setAiThinking({ active: true, request: event.payload.requestSummary });
      break;
    case 'stream_chunk':
      // 流式输出到 UI
      if (analysisStreamAccumulator !== undefined) {
        analysisStreamAccumulator += event.payload.delta;
        aiBulb?.setBody(formatAnalysisHtml(analysisStreamAccumulator));
      }
      break;
    case 'complete':
      setAiThinking({ active: false });
      if (event.payload.response.type === 'command_suggestion') {
        handleCommandSuggestion(event.payload.response.data);
      } else if (event.payload.response.type === 'output_analysis') {
        handleOutputAnalysis(event.payload.response.data);
      }
      aiBusy = false;
      break;
    case 'error':
      setAiThinking({ active: false });
      toast.error(event.payload.message);
      aiBusy = false;
      break;
  }
});
```

**验证：** `npm run build` + `cargo check`

---

## 阶段 6：测试与验证

### Task 6.1: ai-engine 单元测试

**目标：** 覆盖所有核心模块

**文件：**
- 创建: `crates/ai-engine/tests/provider_tests.rs`
- 创建: `crates/ai-engine/tests/engine_tests.rs`
- 创建: `crates/ai-engine/tests/safety_tests.rs`

### Task 6.2: 端到端集成测试

**目标：** 验证前后端通信完整流程

- 启动 dev 模式：`npm start`
- 验证：配置 API Key → 输入中文 → 获取命令建议 → 确认执行 → 自动分析

---

## 阶段 7：清理与文档

### Task 7.1: 删除旧代码

**删除文件：**
- `src-tauri/src/deepseek_client.rs` (逻辑已合并)
- `src-tauri/src/ai_settings_store.rs` (逻辑已合并)
- `crates/core/src/ai.rs` (逻辑已合并)
- AI 部分从 `crates/core/src/models.rs` 移除

### Task 7.2: 更新文档

- 更新 `SESSION_TECH_NOTE.md` 添加新架构说明
- 更新 `crates/core/src/lib.rs` 移除旧 re-exports

---

## 架构对比

```
重构前                                重构后
─────────                            ─────────
前端 JS:                              前端 JS:
├─ 输入分类 (commandPolicy)           ├─ 输入转发 (一行代码)
├─ AI 编排 (terminalWorkspaceRuntime) ├─ UI 渲染 (popup/dialog/thinking)
├─ 状态管理 (aiBusy/configured)       ├─ 流式事件消费
├─ UI 渲染                             后端 Rust:
└─ 4 个 Tauri invoke                  ├─ AiEngine (统一编排)
                                        │   ├─ 输入分类 (classify)
后端 Rust:                              │   ├─ 命令建议 (suggest_command_stream)
├─ 薄 HTTP 转发                        │   ├─ 输出分析 (analyze_output_stream)
├─ 配置存储                             │   └─ 状态管理 (EngineState)
└─ 请求/响应 序列化                    ├─ Provider trait (多 AI 支持)
                                        │   ├─ DeepSeekProvider
                                        │   └─ OpenAiCompatibleProvider
                                        ├─ AiStore (持久化 + 加密)
                                        └─ 流式 SSE 解析
```

---

## 风险与缓解

| 风险 | 影响 | 缓解 |
|------|------|------|
| 流式 SSE 解析不稳定 | AI 响应丢失 | 实现 fallback 非流式模式 |
| tokio 运行时与 Tauri 冲突 | 死锁/性能 | 使用 `spawn_blocking` 隔离 |
| DPAPI 跨平台不兼容 | Linux/macOS 无法解密 | 添加 `ring` AEAD 加密回退 |
| 前端事件处理复杂化 | UI 卡顿 | 限制事件推送频率，合并更新 |

---

## 工时估算

| 阶段 | 工时 | 累计 |
|------|------|------|
| 1: Crate 骨架 | 3h | 3h |
| 2: Provider 抽象 | 6h | 9h |
| 3: Engine 编排 | 8h | 17h |
| 4: Tauri 命令重构 | 5h | 22h |
| 5: 前端适配 | 4h | 26h |
| 6: 测试 | 4h | 30h |
| 7: 清理文档 | 2h | 32h |
| **总计** | **32h** | |
