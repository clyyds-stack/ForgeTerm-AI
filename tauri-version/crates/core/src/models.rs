use serde::{Deserialize, Serialize};
use std::collections::HashMap;

// ── Connection Profiles ──────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedConnectionProfile {
    #[serde(default)]
    pub name: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub key_path: String,
    pub proxy_jump: String,
    pub protected_password: Option<String>,
}

impl SavedConnectionProfile {
    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|error| error.to_string())
    }

    pub fn from_json(json: &str) -> Result<Self, String> {
        serde_json::from_str(json).map_err(|error| error.to_string())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectionProfileStore {
    pub profiles: Vec<SavedConnectionProfile>,
}

impl ConnectionProfileStore {
    pub fn upsert(&mut self, profile: SavedConnectionProfile) {
        if let Some(existing) = self
            .profiles
            .iter_mut()
            .find(|existing| existing.name == profile.name)
        {
            *existing = profile;
        } else {
            self.profiles.push(profile);
        }
    }

    pub fn profile(&self, name: &str) -> Option<&SavedConnectionProfile> {
        self.profiles.iter().find(|profile| profile.name == name)
    }

    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|error| error.to_string())
    }

    pub fn from_json(json: &str) -> Result<Self, String> {
        serde_json::from_str(json).map_err(|error| error.to_string())
    }
}

// ── AI Provider Settings ─────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiProviderSettings {
    pub base_url: String,
    pub anthropic_base_url: String,
    pub model: String,
    pub protected_api_key: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeepSeekTerminalExplainRequest {
    pub url: String,
    pub authorization: String,
    pub body: serde_json::Value,
}

impl Default for AiProviderSettings {
    fn default() -> Self {
        Self {
            base_url: Self::DEEPSEEK_BASE_URL.to_string(),
            anthropic_base_url: Self::DEEPSEEK_ANTHROPIC_BASE_URL.to_string(),
            model: Self::DEFAULT_MODEL.to_string(),
            protected_api_key: None,
        }
    }
}

impl AiProviderSettings {
    pub const DEEPSEEK_BASE_URL: &'static str = "https://api.deepseek.com";
    pub const DEEPSEEK_ANTHROPIC_BASE_URL: &'static str = "https://api.deepseek.com/anthropic";
    pub const DEFAULT_MODEL: &'static str = "deepseek-v4-pro";
    pub const FAST_COMMAND_MODEL: &'static str = "deepseek-v4-flash";
    pub const MODEL_OPTIONS: &'static [&'static str] = &["deepseek-v4-pro", "deepseek-v4-flash"];

    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|error| error.to_string())
    }

    pub fn from_json(json: &str) -> Result<Self, String> {
        serde_json::from_str(json).map_err(|error| error.to_string())
    }

    pub fn is_configured(&self) -> bool {
        self.protected_api_key
            .as_ref()
            .is_some_and(|api_key| !api_key.trim().is_empty())
    }

    pub fn enforce_deepseek_urls(&mut self) {
        self.base_url = Self::DEEPSEEK_BASE_URL.to_string();
        self.anthropic_base_url = Self::DEEPSEEK_ANTHROPIC_BASE_URL.to_string();
    }

    pub fn enforce_supported_model(&mut self) {
        if !Self::MODEL_OPTIONS
            .iter()
            .any(|model| *model == self.model.trim())
        {
            self.model = Self::DEFAULT_MODEL.to_string();
        }
    }

    pub fn enforce_defaults(&mut self) {
        self.enforce_deepseek_urls();
        self.enforce_supported_model();
    }
}

// ── AI Command Types ─────────────────────────────────────────

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalAgentContext {
    pub conversation_id: String,
    pub history_info_summary: String,
    pub recent_terminal_output: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiCommandPlan {
    pub summary: String,
    #[serde(default)]
    pub conversation_id: String,
    #[serde(default)]
    pub history_info_summary: String,
    #[serde(default)]
    pub command_blocks: Vec<AiCommandStep>,
    #[serde(default)]
    pub steps: Vec<AiCommandStep>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiCommandStep {
    pub title: String,
    pub command: String,
    pub risk: String,
    #[serde(default)]
    pub explanation: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiCommandSuggestion {
    pub command: String,
    pub explanation: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiCommandSuggestionView {
    pub command: String,
    pub explanation: String,
    pub risk_level: String,
    pub risk_note: String,
    pub interactive: bool,
    pub interactive_note: String,
}

impl AiCommandSuggestion {
    pub fn with_safety_metadata(self) -> AiCommandSuggestionView {
        let safety = classify_ai_command_safety(&self.command);
        AiCommandSuggestionView {
            command: self.command,
            explanation: self.explanation,
            risk_level: safety.risk_level,
            risk_note: safety.risk_note,
            interactive: safety.interactive,
            interactive_note: safety.interactive_note,
        }
    }
}

// ── AI Command Safety Classification ─────────────────────────

struct AiCommandSafety {
    risk_level: String,
    risk_note: String,
    interactive: bool,
    interactive_note: String,
}

fn classify_ai_command_safety(command: &str) -> AiCommandSafety {
    let normalized = format!(" {} ", command.trim().to_lowercase());
    let interactive = is_interactive_or_streaming_command(&normalized);
    let interactive_note = if interactive {
        "交互式或流式命令，可能需要手动退出或继续输入。".to_string()
    } else {
        String::new()
    };

    let high_risk_fragments = [
        " rm ",
        " rm -",
        " chmod ",
        " chown ",
        " useradd ",
        " userdel ",
        " passwd ",
        " reboot",
        " shutdown",
        " poweroff",
        " docker rm",
        " docker stop",
        " docker restart",
        " systemctl restart ",
        " systemctl stop ",
        " systemctl start ",
        " systemctl enable ",
        " systemctl disable ",
        " sudo systemctl restart ",
        " sudo systemctl stop ",
        " sudo systemctl start ",
        " sudo systemctl enable ",
        " sudo systemctl disable ",
    ];

    if high_risk_fragments
        .iter()
        .any(|fragment| normalized.contains(fragment))
    {
        return AiCommandSafety {
            risk_level: "high".to_string(),
            risk_note:
                "高风险：该命令会修改服务、文件、用户或系统状态。执行前请仔细检查目标和参数。"
                    .to_string(),
            interactive,
            interactive_note,
        };
    }

    if interactive {
        return AiCommandSafety {
            risk_level: "medium".to_string(),
            risk_note: "中风险：该命令可能持续输出或进入交互模式。".to_string(),
            interactive,
            interactive_note,
        };
    }

    AiCommandSafety {
        risk_level: "low".to_string(),
        risk_note: "低风险：该命令看起来是只读诊断命令。".to_string(),
        interactive,
        interactive_note,
    }
}

fn is_interactive_or_streaming_command(normalized_command: &str) -> bool {
    normalized_command.contains(" journalctl -f")
        || normalized_command.contains(" tail -f")
        || normalized_command.contains(" top ")
        || normalized_command.contains(" htop ")
        || normalized_command.contains(" vim ")
        || normalized_command.contains(" vi ")
        || normalized_command.contains(" nano ")
        || normalized_command.contains(" mysql ")
        || normalized_command.contains(" psql ")
        || normalized_command.contains(" ssh ")
        || normalized_command.contains(" sudo su")
}

// ── Local Operations Memory ──────────────────────────────────

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalOperationsMemory {
    #[serde(default)]
    pub recent_connections: Vec<RecentConnection>,
    #[serde(default)]
    pub ai_suggestion_history: Vec<AiSuggestionHistoryEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentConnectionInput {
    pub name: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    pub protected_password: Option<String>,
    pub key_path: String,
    pub proxy_jump: String,
    pub connected_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiSuggestionHistoryInput {
    pub user_request: String,
    pub command: String,
    pub explanation: String,
    pub risk_level: String,
    pub outcome: String,
    pub connection_target: String,
    pub created_at: String,
    pub terminal_output: String,
    pub api_key: String,
}

impl LocalOperationsMemory {
    pub const RECENT_CONNECTION_LIMIT: usize = 20;
    pub const AI_SUGGESTION_HISTORY_LIMIT: usize = 20;

    pub fn record_recent_connection(&mut self, input: RecentConnectionInput) {
        let recent_connection = RecentConnection {
            name: input.name.trim().to_string(),
            host: input.host.trim().to_string(),
            port: input.port,
            username: input.username.trim().to_string(),
            password: String::new(),
            protected_password: input.protected_password,
            last_connected_at: input.connected_at,
        };

        self.recent_connections.retain(|existing| {
            !(existing.host == recent_connection.host
                && existing.port == recent_connection.port
                && existing.username == recent_connection.username)
        });
        self.recent_connections.insert(0, recent_connection);
        self.recent_connections
            .truncate(Self::RECENT_CONNECTION_LIMIT);
    }

    pub fn remove_recent_connection(&mut self, host: &str, port: u16, username: &str) -> bool {
        let host = host.trim();
        let username = username.trim();
        let before = self.recent_connections.len();
        self.recent_connections.retain(|existing| {
            !(existing.host == host && existing.port == port && existing.username == username)
        });
        self.recent_connections.len() != before
    }

    pub fn remove_recent_connection_at(&mut self, index: usize) -> bool {
        if index >= self.recent_connections.len() {
            return false;
        }
        self.recent_connections.remove(index);
        true
    }

    pub fn record_ai_suggestion(&mut self, input: AiSuggestionHistoryInput) {
        self.ai_suggestion_history.insert(
            0,
            AiSuggestionHistoryEntry {
                user_request: input.user_request,
                command: input.command,
                explanation: input.explanation,
                risk_level: input.risk_level,
                outcome: input.outcome,
                connection_target: input.connection_target,
                created_at: input.created_at,
            },
        );
        self.ai_suggestion_history
            .truncate(Self::AI_SUGGESTION_HISTORY_LIMIT);
    }

    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|error| error.to_string())
    }

    pub fn to_storage_json(&self) -> Result<String, String> {
        let mut memory = self.clone();
        for connection in &mut memory.recent_connections {
            connection.password.clear();
        }
        serde_json::to_string_pretty(&memory).map_err(|error| error.to_string())
    }

    pub fn from_json(json: &str) -> Result<Self, String> {
        serde_json::from_str(json).map_err(|error| error.to_string())
    }
}

// ── Server Metrics ───────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerMetrics {
    pub cpu_usage_percent: String,
    pub cpu_cores: String,
    pub memory_used_gib: String,
    pub memory_total_gib: String,
    pub disk_used_gib: String,
    pub disk_total_gib: String,
    pub load1: String,
    pub network_rx_kib_per_sec: String,
    pub network_tx_kib_per_sec: String,
}

impl ServerMetrics {
    pub fn parse(output: &str) -> Result<Self, String> {
        let mut values = HashMap::new();
        for line in output.lines() {
            if let Some((key, value)) = line.split_once('=') {
                values.insert(key.trim().to_string(), value.trim().to_string());
            }
        }

        Ok(Self {
            cpu_usage_percent: required_metric(&values, "cpu_usage")?,
            cpu_cores: required_metric(&values, "cpu_cores")?,
            memory_used_gib: required_metric(&values, "mem_used_gib")?,
            memory_total_gib: required_metric(&values, "mem_total_gib")?,
            disk_used_gib: required_metric(&values, "disk_used_gib")?,
            disk_total_gib: required_metric(&values, "disk_total_gib")?,
            load1: required_metric(&values, "load1")?,
            network_rx_kib_per_sec: required_metric(&values, "net_rx_kib_s")?,
            network_tx_kib_per_sec: required_metric(&values, "net_tx_kib_s")?,
        })
    }
}

fn required_metric(values: &HashMap<String, String>, key: &str) -> Result<String, String> {
    values
        .get(key)
        .cloned()
        .ok_or_else(|| format!("missing metric: {key}"))
}

// ── System Services & Processes ──────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SystemdService {
    pub name: String,
    pub load: String,
    pub active: String,
    pub sub: String,
    pub description: String,
}

impl SystemdService {
    pub fn parse_list_units(output: &str) -> Vec<Self> {
        output
            .lines()
            .filter_map(|line| {
                if line.contains('|') {
                    let mut parts = line.splitn(5, '|');
                    Some(Self {
                        name: parts.next()?.trim().to_string(),
                        load: parts.next()?.trim().to_string(),
                        active: parts.next()?.trim().to_string(),
                        sub: parts.next()?.trim().to_string(),
                        description: parts.next().unwrap_or_default().trim().to_string(),
                    })
                } else {
                    let mut parts = line.splitn(5, char::is_whitespace);
                    Some(Self {
                        name: parts.next()?.trim().to_string(),
                        load: parts.next()?.trim().to_string(),
                        active: parts.next()?.trim().to_string(),
                        sub: parts.next()?.trim().to_string(),
                        description: parts.next().unwrap_or_default().trim().to_string(),
                    })
                }
            })
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProcessSnapshot {
    pub pid: String,
    pub user: String,
    pub cpu_percent: String,
    pub memory_percent: String,
    pub state: String,
    pub command: String,
}

impl ProcessSnapshot {
    pub fn parse_ps(output: &str) -> Vec<Self> {
        output
            .lines()
            .filter_map(|line| {
                if line.contains('|') {
                    let mut parts = line.splitn(6, '|');
                    Some(Self {
                        pid: parts.next()?.trim().to_string(),
                        user: parts.next()?.trim().to_string(),
                        cpu_percent: parts.next()?.trim().to_string(),
                        memory_percent: parts.next()?.trim().to_string(),
                        state: parts.next()?.trim().to_string(),
                        command: parts.next().unwrap_or_default().trim().to_string(),
                    })
                } else {
                    let mut parts = line.splitn(6, char::is_whitespace);
                    Some(Self {
                        pid: parts.next()?.trim().to_string(),
                        user: parts.next()?.trim().to_string(),
                        cpu_percent: parts.next()?.trim().to_string(),
                        memory_percent: parts.next()?.trim().to_string(),
                        state: parts.next()?.trim().to_string(),
                        command: parts.next().unwrap_or_default().trim().to_string(),
                    })
                }
            })
            .collect()
    }
}

// ── SSH Connection Types ─────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SshCredential {
    Agent,
    KeyPath(String),
    PasswordReference(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SshConnection {
    pub name: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub credential: SshCredential,
    pub proxy_jump: Option<String>,
}

impl SshConnection {
    pub fn connection_test_command(&self) -> Vec<String> {
        let mut command = vec!["ssh".to_string(), "-p".to_string(), self.port.to_string()];

        if let SshCredential::KeyPath(key_path) = &self.credential {
            command.push("-i".to_string());
            command.push(key_path.clone());
        }

        if let Some(proxy_jump) = &self.proxy_jump {
            command.push("-J".to_string());
            command.push(proxy_jump.clone());
        }

        command.extend([
            "-o".to_string(),
            "BatchMode=yes".to_string(),
            "-o".to_string(),
            "NumberOfPasswordPrompts=0".to_string(),
            "-o".to_string(),
            "StrictHostKeyChecking=accept-new".to_string(),
            "-o".to_string(),
            "ConnectTimeout=8".to_string(),
            format!("{}@{}", self.username, self.host),
            "echo AI_OPS_CONNECTED && uname -s && systemctl --version".to_string(),
        ]);

        command
    }
}

// ── Execution Types ──────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandIntent {
    ReadOnlyStateCollection,
    StateChangingCommand,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProposedCommand {
    pub intent: CommandIntent,
    pub command: String,
    pub targets: Vec<String>,
    pub user_confirmed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditRecord {
    pub target_server: String,
    pub command: String,
    pub confirmed: bool,
    pub exit_code: i32,
    pub risk_level: String,
    pub risk_reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionSummary {
    pub target_server: String,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionResult {
    pub audit_records: Vec<AuditRecord>,
    pub execution_summaries: Vec<ExecutionSummary>,
    pub paused_after_failure: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandOutput {
    pub exit_code: i32,
    pub output: String,
}
