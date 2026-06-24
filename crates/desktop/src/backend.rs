use ai_engine::config::{AiEngineConfig, ProviderConfig};
use ai_engine::engine::AiEngine;
use ai_engine::fetch_model_ids;
use ai_engine::models::{
    AiResponse, AiStreamEvent, CommandSuggestionData, OutputAnalysisData, TerminalAgentContext,
};
use ai_engine::store::AiStore;
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

pub use crate::file_manager::{FileEditorState, FileManagerState, TransferProgressState};
use crate::remote_files::RemoteFileEntry;
use crate::remote_status::{self, ServerMetrics};
use crate::tunnel::{self, TunnelEvent, TunnelRequest};
use crate::workspace::{FileWorkspace, ServerAiState, ServerWorkspace};

struct DeferredConnectionRefresh {
    server_index: usize,
    metrics_at: Instant,
    files_at: Instant,
    metrics_started: bool,
    files_started: bool,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct ServerProfile {
    pub name: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    #[serde(skip)]
    pub password: String,
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct StoredServerProfile {
    name: String,
    host: String,
    port: u16,
    username: String,
    password_encrypted: Option<String>,
}

pub struct ServerDraft {
    pub name: String,
    pub host: String,
    pub port: String,
    pub username: String,
    pub password: String,
}

impl Default for ServerDraft {
    fn default() -> Self {
        Self {
            name: String::new(),
            host: String::new(),
            port: "22".to_string(),
            username: String::new(),
            password: String::new(),
        }
    }
}

#[derive(Clone)]
pub struct TunnelDraft {
    pub local_port: String,
    pub remote_host: String,
    pub remote_port: String,
}

impl Default for TunnelDraft {
    fn default() -> Self {
        Self {
            local_port: "8080".to_string(),
            remote_host: "127.0.0.1".to_string(),
            remote_port: "80".to_string(),
        }
    }
}

fn sanitize_ai_explanation(mut explanation: OutputAnalysisData) -> OutputAnalysisData {
    explanation.analysis = compact_ai_text(&explanation.analysis);
    explanation.recovery = String::new();
    explanation
}

fn provider_allows_empty_api_key(config: &ProviderConfig) -> bool {
    config.provider_type == "custom"
}

fn format_ai_error(error: &str) -> String {
    if error.contains("API key not configured") {
        "AI API Key 未配置，请在 AI 设置中填写，或使用允许空 Key 的自定义服务".to_string()
    } else if error.contains("Unknown provider type") {
        format!("AI Provider 配置不支持：{error}")
    } else if error.contains("AI response did not contain JSON") {
        "AI 返回格式不正确，请重试或切换模型".to_string()
    } else {
        format!("AI 操作失败：{error}")
    }
}

fn compact_ai_text(text: &str) -> String {
    let mut lines = Vec::new();
    let mut in_code_block = false;
    for raw_line in text.lines() {
        if raw_line.trim().starts_with("```") {
            in_code_block = !in_code_block;
            continue;
        }
        if in_code_block {
            continue;
        }
        let line = raw_line
            .trim()
            .trim_start_matches('#')
            .trim_start_matches(['-', '*', '•', '>', '|'])
            .trim()
            .trim_matches('`')
            .trim()
            .to_string();
        if line.is_empty() {
            continue;
        }
        let Some(line) = trim_ai_meta_advice(&line) else {
            continue;
        };
        for sentence in clean_ai_explanation_sentences(&line) {
            if is_irrelevant_context_sentence(&sentence) {
                continue;
            }
            if sentence.starts_with("建议") && !sentence.starts_with("建议：") {
                continue;
            }
            lines.push(sentence);
            if lines.len() >= 4 {
                break;
            }
        }
        if lines.len() >= 4 {
            break;
        }
    }

    lines.join("\n")
}

fn clean_ai_explanation_sentences(line: &str) -> Vec<String> {
    split_chinese_sentences(line)
        .into_iter()
        .filter_map(|sentence| {
            let sentence = sentence.trim();
            if sentence.is_empty() || is_ai_instruction_echo(sentence) {
                None
            } else {
                Some(sentence.to_string())
            }
        })
        .collect()
}

fn split_chinese_sentences(text: &str) -> Vec<String> {
    let mut sentences = Vec::new();
    let mut current = String::new();
    for character in text.chars() {
        current.push(character);
        if matches!(character, '。' | '！' | '？' | ';' | '；') {
            sentences.push(current.trim().to_string());
            current.clear();
        }
    }
    let tail = current.trim();
    if !tail.is_empty() {
        sentences.push(tail.to_string());
    }
    sentences
}

fn is_ai_instruction_echo(line: &str) -> bool {
    let normalized = line
        .replace('，', ",")
        .replace('。', ".")
        .replace('：', ":")
        .to_lowercase();
    if normalized.starts_with("由于没有错误")
        || normalized.starts_with("因为没有错误")
        || normalized.starts_with("由于没有异常")
        || normalized.starts_with("因为没有异常")
    {
        return true;
    }
    let instruction_markers = [
        "我们需要",
        "我们被问到",
        "被问到",
        "我需要",
        "需要用",
        "需要分析",
        "需要解释",
        "要求",
        "按照指令",
        "按照要求",
        "所以回答",
        "注意:",
        "注意",
        "1-2句",
        "1到2句",
        "不要输出",
        "不要 markdown",
        "no markdown",
        "plain chinese",
        "selected output",
    ];
    let has_instruction_marker = instruction_markers
        .iter()
        .any(|marker| normalized.contains(marker));
    let talks_about_answer_shape = normalized.contains("解释")
        || normalized.contains("输出")
        || normalized.contains("建议")
        || normalized.contains("markdown")
        || normalized.contains("句");
    has_instruction_marker && talks_about_answer_shape
}

fn is_irrelevant_context_sentence(line: &str) -> bool {
    let normalized = line
        .trim()
        .replace('，', ",")
        .replace('。', "")
        .replace('：', ":")
        .to_lowercase();
    let user_context = [
        "所以回答",
        "最终回答",
        "回答:",
        "答案是",
        "用户是",
        "当前用户是",
        "user is",
        "current user is",
        "登录用户是",
    ];
    if user_context
        .iter()
        .any(|prefix| normalized.starts_with(prefix))
    {
        return true;
    }
    let environment_context = [
        "主机是",
        "当前主机是",
        "host is",
        "当前目录是",
        "current directory is",
        "工作目录是",
        "选择的文本",
        "选中的文本",
        "这段选中内容",
    ];
    environment_context
        .iter()
        .any(|prefix| normalized.starts_with(prefix))
}

fn trim_ai_meta_advice(line: &str) -> Option<String> {
    let has_advice = line.contains("建议");
    let no_advice_needed = ["不需要", "无需", "不用", "不必"]
        .iter()
        .any(|word| line.contains(word));
    if !has_advice || !no_advice_needed {
        return Some(line.to_string());
    }

    if ["因此", "所以", "故", "不需要", "无需", "不用", "不必"]
        .iter()
        .any(|prefix| line.starts_with(prefix))
    {
        return None;
    }

    let cut_at = [
        "因此不需要",
        "所以不需要",
        "因此无需",
        "所以无需",
        "不需要添加建议",
        "无需添加建议",
        "不用添加建议",
        "不必添加建议",
        "不需要建议",
        "无需建议",
        "不用建议",
        "不必建议",
    ]
    .iter()
    .filter_map(|marker| line.find(marker))
    .min();

    let index = cut_at?;
    let trimmed = line[..index]
        .trim()
        .trim_end_matches(['，', ',', '。', '.', '；', ';', '：', ':'])
        .trim()
        .to_string();
    (!trimmed.is_empty()).then_some(trimmed)
}

fn build_ai_command_context(
    server: Option<ServerProfile>,
    metrics: Option<ServerMetrics>,
    terminal_state: Option<(bool, String, u16, u16)>,
    current_remote_path: Option<String>,
    terminal_visible_output: &str,
) -> String {
    let mut lines = Vec::new();
    lines.push("当前环境上下文：".to_string());
    if let Some(server) = server {
        lines.push(format!(
            "服务器：{} ({}@{}:{})",
            server.name, server.username, server.host, server.port
        ));
    } else {
        lines.push("服务器：未选择".to_string());
    }
    if let Some((connected, status, cols, rows)) = terminal_state {
        lines.push(format!(
            "终端：{}，状态：{}，尺寸：{}x{}",
            if connected { "已连接" } else { "未连接" },
            status,
            cols,
            rows
        ));
    }
    if let Some(path) = current_remote_path.filter(|path| !path.trim().is_empty()) {
        lines.push(format!("文件管理当前目录：{path}"));
    }
    if let Some(metrics) = metrics {
        lines.push(format!(
            "服务器状态：CPU {}，内存 {}，磁盘 {}，负载 {}，下行 {}，上行 {}",
            percent_text(metrics.cpu_percent),
            percent_text(metrics.memory_percent),
            percent_text(metrics.disk_percent),
            metrics.load_average.unwrap_or_else(|| "未知".to_string()),
            rate_text(metrics.rx_bytes_per_sec),
            rate_text(metrics.tx_bytes_per_sec),
        ));
    }

    let terminal_text = terminal_visible_output.trim();
    if !terminal_text.is_empty() {
        lines.push("当前终端可见内容：".to_string());
        lines.push(terminal_text.to_string());
    }
    lines.join("\n")
}

fn percent_text(value: Option<f32>) -> String {
    value
        .map(|value| format!("{value:.1}%"))
        .unwrap_or_else(|| "未知".to_string())
}

fn rate_text(bytes_per_sec: Option<f32>) -> String {
    let Some(bytes) = bytes_per_sec else {
        return "未知".to_string();
    };
    if bytes >= 1024.0 * 1024.0 {
        format!("{:.1} MB/s", bytes / 1024.0 / 1024.0)
    } else if bytes >= 1024.0 {
        format!("{:.1} KB/s", bytes / 1024.0)
    } else {
        format!("{bytes:.0} B/s")
    }
}

pub struct DesktopBackend {
    pub servers: Vec<ServerProfile>,
    pub workspaces: Vec<ServerWorkspace>,
    pub selected_server: Option<usize>,
    pub server_search: String,
    pub show_server_form: bool,
    pub editing_server: Option<usize>,
    pub server_draft: ServerDraft,
    pub show_tunnel_dialog: bool,
    pub show_ai_settings: bool,
    pub ai_config: ProviderConfig,
    pub ai_key_input: String,
    pub ai_configured: bool,
    pub ai_busy: bool,
    pub active_ai_model: String,
    pub model_list_loading: bool,
    pub available_models: Vec<String>,
    pub pending_ai_request: String,
    pub pending_suggestion: Option<CommandSuggestionData>,
    pub editable_command: String,
    pub show_command_dialog: bool,
    pub show_ai_explanation_dialog: bool,
    pub ai_explanation: Option<OutputAnalysisData>,
    pub error_dialog: Option<String>,
    pub confirm_dialog: Option<ConfirmDialog>,
    pub status_message: String,
    model_list_rx: Option<mpsc::Receiver<Result<Vec<String>, String>>>,
    last_model_fetch_base_url: Option<String>,
    status_rx: Option<mpsc::Receiver<(usize, Result<ServerMetrics, String>)>>,
    deferred_connection_refreshes: Vec<DeferredConnectionRefresh>,
}

#[derive(Clone)]
pub enum ConfirmAction {
    DeleteServer(usize),
    DeleteRemoteEntry(RemoteFileEntry),
}

#[derive(Clone)]
pub struct ConfirmDialog {
    pub title: String,
    pub message: String,
    pub confirm_label: String,
    pub action: ConfirmAction,
}

impl DesktopBackend {
    pub fn new() -> Self {
        let data_dir = app_data_dir();
        let store = AiStore::new(data_dir.clone());
        let ai_config = store.load_provider_config().unwrap_or_default();
        let ai_configured =
            ai_config.api_key_encrypted.is_some() || provider_allows_empty_api_key(&ai_config);
        let active_ai_model = ai_config.model.clone();
        let (servers, status_message) = match load_servers(&store, data_dir.join("servers.json")) {
            Ok(servers) => (servers, "未连接".to_string()),
            Err(error) => (Vec::new(), format!("加载服务器失败：{error}")),
        };
        let workspaces = servers
            .iter()
            .cloned()
            .map(ServerWorkspace::new)
            .collect::<Vec<_>>();

        Self {
            servers,
            workspaces,
            selected_server: None,
            server_search: String::new(),
            show_server_form: false,
            editing_server: None,
            server_draft: ServerDraft::default(),
            show_tunnel_dialog: false,
            show_ai_settings: false,
            ai_config,
            ai_key_input: String::new(),
            ai_configured,
            ai_busy: false,
            active_ai_model,
            model_list_loading: false,
            available_models: Vec::new(),
            pending_ai_request: String::new(),
            pending_suggestion: None,
            editable_command: String::new(),
            show_command_dialog: false,
            show_ai_explanation_dialog: false,
            ai_explanation: None,
            error_dialog: None,
            confirm_dialog: None,
            status_message,
            model_list_rx: None,
            last_model_fetch_base_url: None,
            status_rx: None,
            deferred_connection_refreshes: Vec::new(),
        }
    }

    pub fn sync_server_state(&mut self) {
        while self.workspaces.len() < self.servers.len() {
            let Some(server) = self.servers.get(self.workspaces.len()).cloned() else {
                break;
            };
            self.workspaces.push(ServerWorkspace::new(server));
        }
        while self.workspaces.len() > self.servers.len() {
            if let Some(mut workspace) = self.workspaces.pop() {
                workspace.disconnect_all_sessions();
                workspace.clear_file_workspace();
            }
        }
        for (workspace, server) in self.workspaces.iter_mut().zip(self.servers.iter()) {
            workspace.server = server.clone();
        }
    }

    pub fn visible_ai_model(&self) -> &str {
        if !self.ai_configured {
            return "AI 未配置";
        }
        if self.active_ai_model.trim().is_empty() {
            &self.ai_config.model
        } else {
            &self.active_ai_model
        }
    }

    pub fn filtered_servers(&self) -> Vec<(usize, ServerProfile)> {
        let query = self.server_search.trim().to_lowercase();
        self.servers
            .iter()
            .cloned()
            .enumerate()
            .filter(|(_, server)| {
                query.is_empty()
                    || server.name.to_lowercase().contains(&query)
                    || server.host.to_lowercase().contains(&query)
                    || server.username.to_lowercase().contains(&query)
            })
            .collect()
    }

    pub fn current_workspace(&self) -> Option<&ServerWorkspace> {
        self.selected_server
            .and_then(|index| self.workspaces.get(index))
    }

    pub fn current_workspace_mut(&mut self) -> Option<&mut ServerWorkspace> {
        let index = self.selected_server?;
        self.workspaces.get_mut(index)
    }

    pub fn current_tunnel_draft(&self) -> Option<&TunnelDraft> {
        self.current_workspace()
            .map(|workspace| &workspace.tunnel.draft)
    }

    pub fn current_tunnel_draft_mut(&mut self) -> Option<&mut TunnelDraft> {
        self.current_workspace_mut()
            .map(|workspace| &mut workspace.tunnel.draft)
    }

    pub fn current_tunnel_active(&self) -> bool {
        self.current_workspace()
            .is_some_and(|workspace| workspace.tunnel.active)
    }

    pub fn current_tunnel_status_detail(&self) -> Option<String> {
        let workspace = self.current_workspace()?;
        let tunnel = &workspace.tunnel;
        if tunnel.active {
            let draft = &tunnel.draft;
            let mut detail = format!(
                "127.0.0.1:{} -> {}:{}",
                draft.local_port, draft.remote_host, draft.remote_port
            );
            if tunnel.active_connections > 0 {
                detail.push_str(&format!("，连接 {}", tunnel.active_connections));
            }
            Some(detail)
        } else {
            tunnel
                .last_error
                .as_ref()
                .map(|error| format!("上次错误：{error}"))
        }
    }

    pub fn current_files(&self) -> Option<&FileWorkspace> {
        self.current_workspace().map(|workspace| &workspace.files)
    }

    pub fn current_files_mut(&mut self) -> Option<&mut FileWorkspace> {
        self.current_workspace_mut()
            .map(|workspace| &mut workspace.files)
    }

    pub fn current_file_state(&self) -> Option<&FileManagerState> {
        self.current_files().map(|files| files.manager.state())
    }

    pub fn current_file_state_mut(&mut self) -> Option<&mut FileManagerState> {
        self.current_files_mut()
            .map(|files| files.manager.state_mut())
    }

    pub fn current_file_editor(&self) -> Option<&FileEditorState> {
        self.current_files().map(|files| files.manager.editor())
    }

    pub fn current_file_editor_mut(&mut self) -> Option<&mut FileEditorState> {
        self.current_files_mut()
            .map(|files| files.manager.editor_mut())
    }

    pub fn current_transfer_progress(&self) -> Option<&TransferProgressState> {
        self.current_files()
            .and_then(|files| files.manager.transfer_progress())
    }

    fn current_ai_state(&self) -> Option<&ServerAiState> {
        self.selected_server
            .and_then(|index| self.workspaces.get(index))
            .map(|workspace| &workspace.ai)
    }

    fn current_ai_state_mut(&mut self) -> Option<&mut ServerAiState> {
        self.selected_server
            .and_then(|index| self.workspaces.get_mut(index))
            .map(|workspace| &mut workspace.ai)
    }

    pub fn sync_current_ai_projection(&mut self) {
        if let Some(ai) = self.current_ai_state() {
            let busy = ai.busy;
            let active_model = if ai.active_model.trim().is_empty() {
                self.ai_config.model.clone()
            } else {
                ai.active_model.clone()
            };
            let pending_request = ai.pending_request.clone();
            let pending_suggestion = ai.pending_suggestion.clone();
            let editable_command = ai.editable_command.clone();
            let show_command_dialog = ai.show_command_dialog;
            let show_explanation_dialog = ai.show_explanation_dialog;
            let explanation = ai.explanation.clone();

            self.ai_busy = busy;
            self.active_ai_model = active_model;
            self.pending_ai_request = pending_request;
            self.pending_suggestion = pending_suggestion;
            self.editable_command = editable_command;
            self.show_command_dialog = show_command_dialog;
            self.show_ai_explanation_dialog = show_explanation_dialog;
            self.ai_explanation = explanation;
        } else {
            self.ai_busy = false;
            self.active_ai_model = self.ai_config.model.clone();
            self.pending_ai_request.clear();
            self.pending_suggestion = None;
            self.editable_command.clear();
            self.show_command_dialog = false;
            self.show_ai_explanation_dialog = false;
            self.ai_explanation = None;
        }
    }

    fn update_current_ai_state(&mut self, update: impl FnOnce(&mut ServerAiState)) -> bool {
        let Some(ai) = self.current_ai_state_mut() else {
            self.sync_current_ai_projection();
            return false;
        };
        update(ai);
        self.sync_current_ai_projection();
        true
    }

    fn current_server(&self) -> Option<ServerProfile> {
        self.selected_server
            .and_then(|index| self.servers.get(index))
            .cloned()
    }

    pub fn select_server_page(&mut self, index: usize, connected: bool) {
        if index >= self.servers.len() {
            self.status_message = "请选择有效服务器".to_string();
            return;
        }
        self.selected_server = Some(index);
        self.sync_current_ai_projection();
        if connected {
            if self
                .workspaces
                .get(index)
                .and_then(|workspace| workspace.metrics.as_ref())
                .is_none()
            {
                self.refresh_server_metrics(index);
            }
            let needs_initial_files = self
                .workspaces
                .get(index)
                .map(|workspace| workspace.files.manager.state().current_path.is_empty())
                .unwrap_or(false);
            if needs_initial_files {
                self.refresh_files("/");
            }
            self.status_message = "已切换服务器".to_string();
        } else {
            self.clear_file_manager();
            self.status_message = "未连接".to_string();
        }
    }

    pub fn connect_server_session(&mut self, index: usize) {
        let Some(server) = self.servers.get(index).cloned() else {
            self.status_message = "请选择有效服务器".to_string();
            return;
        };
        self.selected_server = Some(index);
        self.sync_current_ai_projection();
        let Some(workspace) = self.workspaces.get_mut(index) else {
            self.status_message = "请选择有效服务器".to_string();
            return;
        };
        if let Some(terminal) = workspace.selected_terminal_mut() {
            terminal.connect(
                &server.host,
                server.port,
                &server.username,
                &server.password,
            );
            self.status_message = format!("正在连接 {}", server.host);
        }
    }

    pub fn create_and_connect_session(&mut self) {
        let Some(server_index) = self.selected_server else {
            return;
        };
        let Some(server) = self.servers.get(server_index).cloned() else {
            return;
        };
        let Some(workspace) = self.workspaces.get_mut(server_index) else {
            return;
        };
        if !workspace.can_create_session() {
            self.status_message = "请先连接当前会话".to_string();
            return;
        }
        workspace.create_session();
        if let Some(terminal) = workspace.selected_terminal_mut() {
            terminal.connect(
                &server.host,
                server.port,
                &server.username,
                &server.password,
            );
        }
        self.status_message = format!("正在连接 {}", server.host);
    }

    pub fn close_terminal_session(&mut self, server_index: usize, session_index: usize) {
        if let Some(workspace) = self.workspaces.get_mut(server_index) {
            workspace.close_session(session_index);
            self.status_message = "已删除会话".to_string();
        }
    }

    pub fn select_terminal_session(&mut self, server_index: usize, session_index: usize) {
        if let Some(workspace) = self.workspaces.get_mut(server_index) {
            workspace.select_session(session_index);
        }
    }

    pub fn poll_terminal_events(&mut self, ctx: &egui::Context) -> bool {
        let mut connected_servers = Vec::new();
        for (server_index, workspace) in self.workspaces.iter_mut().enumerate() {
            for terminal in &mut workspace.sessions {
                if terminal.poll_events(ctx) {
                    connected_servers.push(server_index);
                }
            }
        }
        connected_servers.sort_unstable();
        connected_servers.dedup();
        let mut changed = false;
        for server_index in connected_servers {
            if self.selected_server == Some(server_index) {
                self.schedule_connection_refresh(server_index);
                self.status_message = "SSH 已连接".to_string();
                changed = true;
            }
        }
        changed
    }

    pub fn poll_deferred_connection_refreshes(&mut self) -> bool {
        let now = Instant::now();
        let mut changed = false;
        let mut index = 0;
        while index < self.deferred_connection_refreshes.len() {
            let server_index = self.deferred_connection_refreshes[index].server_index;
            if now >= self.deferred_connection_refreshes[index].metrics_at
                && !self.deferred_connection_refreshes[index].metrics_started
            {
                self.deferred_connection_refreshes[index].metrics_started = true;
                if self
                    .workspaces
                    .get(server_index)
                    .and_then(|workspace| workspace.metrics.as_ref())
                    .is_none()
                {
                    self.refresh_server_metrics(server_index);
                }
                changed = true;
            }
            if now >= self.deferred_connection_refreshes[index].files_at
                && !self.deferred_connection_refreshes[index].files_started
            {
                self.deferred_connection_refreshes[index].files_started = true;
                self.refresh_server_files(server_index, "/");
                changed = true;
            }
            if self.deferred_connection_refreshes[index].metrics_started
                && self.deferred_connection_refreshes[index].files_started
            {
                self.deferred_connection_refreshes.remove(index);
            } else {
                index += 1;
            }
        }
        changed
    }

    pub fn has_deferred_connection_refreshes(&self) -> bool {
        !self.deferred_connection_refreshes.is_empty()
    }

    fn schedule_connection_refresh(&mut self, server_index: usize) {
        self.deferred_connection_refreshes
            .retain(|refresh| refresh.server_index != server_index);
        let now = Instant::now();
        self.deferred_connection_refreshes
            .push(DeferredConnectionRefresh {
                server_index,
                metrics_at: now + Duration::from_secs(2),
                files_at: now + Duration::from_secs(4),
                metrics_started: false,
                files_started: false,
            });
    }

    pub fn open_server_form(&mut self) {
        self.close_popups();
        self.server_draft = ServerDraft::default();
        self.editing_server = None;
        self.show_server_form = true;
    }

    pub fn open_edit_server_form(&mut self, index: usize) {
        let Some(server) = self.servers.get(index).cloned() else {
            self.status_message = "请选择有效服务器".to_string();
            return;
        };
        self.close_popups();
        self.server_draft = ServerDraft {
            name: server.name.clone(),
            host: server.host.clone(),
            port: server.port.to_string(),
            username: server.username.clone(),
            password: server.password.clone(),
        };
        self.editing_server = Some(index);
        self.selected_server = Some(index);
        self.show_server_form = true;
    }

    pub fn save_server_from_draft(&mut self) {
        let host = self.server_draft.host.trim().to_string();
        let username = self.server_draft.username.trim().to_string();
        if host.is_empty() || username.is_empty() {
            self.status_message = "主机和用户名不能为空".to_string();
            return;
        }

        let port = match self.server_draft.port.trim().parse::<u16>() {
            Ok(port) if port > 0 => port,
            _ => {
                self.status_message = "端口必须在 1-65535 之间".to_string();
                return;
            }
        };

        let name = if self.server_draft.name.trim().is_empty() {
            host.clone()
        } else {
            self.server_draft.name.trim().to_string()
        };
        let server = ServerProfile {
            name,
            host,
            port,
            username,
            password: self.server_draft.password.clone(),
        };

        let old_servers = self.servers.clone();
        let is_editing = self.editing_server.is_some();
        let selected_index = if let Some(index) = self.editing_server {
            if index >= self.servers.len() {
                self.status_message = "请选择有效服务器".to_string();
                return;
            }
            self.servers[index] = server;
            if let Some(workspace) = self.workspaces.get_mut(index) {
                workspace.server = self.servers[index].clone();
                workspace.metrics = None;
            }
            index
        } else {
            self.workspaces.push(ServerWorkspace::new(server.clone()));
            self.servers.push(server);
            self.servers.len() - 1
        };

        if let Err(error) = self.persist_servers() {
            self.servers = old_servers;
            self.workspaces = self
                .servers
                .iter()
                .cloned()
                .map(ServerWorkspace::new)
                .collect();
            self.status_message = format!("操作失败：{error}");
            return;
        }

        self.selected_server = Some(selected_index);
        self.server_draft = ServerDraft::default();
        self.editing_server = None;
        self.show_server_form = false;
        self.status_message = if is_editing {
            "服务器已更新".to_string()
        } else {
            "服务器已添加".to_string()
        };
    }

    pub fn cancel_server_form(&mut self) {
        self.server_draft = ServerDraft::default();
        self.editing_server = None;
        self.show_server_form = false;
    }

    pub fn delete_server(&mut self, index: usize) {
        if index >= self.servers.len() {
            self.status_message = "请选择有效服务器".to_string();
            return;
        }

        let old_servers = self.servers.clone();
        let old_selected = self.selected_server;
        let was_selected = self.selected_server == Some(index);
        self.clear_server_runtime_cache(index);
        if index < self.workspaces.len() {
            let mut workspace = self.workspaces.remove(index);
            workspace.disconnect_all_sessions();
            workspace.clear_file_workspace();
        }
        self.servers.remove(index);
        self.selected_server = match self.selected_server {
            Some(selected) if selected == index => None,
            Some(selected) if selected > index => Some(selected - 1),
            selected => selected,
        };

        if let Err(error) = self.persist_servers() {
            self.servers = old_servers;
            self.workspaces = self
                .servers
                .iter()
                .cloned()
                .map(ServerWorkspace::new)
                .collect();
            self.selected_server = old_selected;
            self.status_message = format!("操作失败：{error}");
            return;
        }

        if was_selected {
            self.clear_file_manager();
            self.show_server_form = false;
        }
        self.sync_current_ai_projection();
        self.status_message = "服务器已删除".to_string();
    }

    fn clear_server_runtime_cache(&mut self, index: usize) {
        self.deferred_connection_refreshes.retain_mut(|refresh| {
            if refresh.server_index == index {
                return false;
            }
            if refresh.server_index > index {
                refresh.server_index -= 1;
            }
            true
        });
        self.status_rx = None;
        if let Some(workspace) = self.workspaces.get_mut(index) {
            workspace.metrics = None;
            workspace.last_metrics_refresh = None;
            workspace.ai = ServerAiState::default();
            workspace.clear_file_workspace();
        }
    }

    pub fn request_delete_server(&mut self, index: usize) {
        let Some(server_name) = self.servers.get(index).map(|server| server.name.clone()) else {
            self.status_message = "请选择有效服务器".to_string();
            return;
        };
        self.close_popups();
        self.confirm_dialog = Some(ConfirmDialog {
            title: "删除服务器".to_string(),
            message: format!(
                "确定删除服务器「{}」吗？该操作会断开对应 SSH 会话。",
                server_name
            ),
            confirm_label: "删除".to_string(),
            action: ConfirmAction::DeleteServer(index),
        });
    }

    pub fn cancel_confirm_dialog(&mut self) {
        self.confirm_dialog = None;
    }

    pub fn confirm_pending_action(&mut self) {
        let Some(dialog) = self.confirm_dialog.take() else {
            return;
        };
        match dialog.action {
            ConfirmAction::DeleteServer(index) => self.delete_server(index),
            ConfirmAction::DeleteRemoteEntry(entry) => self.delete_remote_entry(entry),
        }
    }

    pub fn poll_server_status(&mut self) -> bool {
        let Some(rx) = &self.status_rx else {
            return false;
        };
        match rx.try_recv() {
            Ok((index, Ok(metrics))) => {
                if let Some(workspace) = self.workspaces.get_mut(index) {
                    workspace.metrics = Some(metrics);
                }
                self.status_rx = None;
                self.status_message = "状态已更新".to_string();
                true
            }
            Ok((index, Err(error))) => {
                if let Some(workspace) = self.workspaces.get_mut(index) {
                    workspace.metrics = None;
                }
                self.status_rx = None;
                self.status_message = format!("操作失败：{error}");
                true
            }
            Err(mpsc::TryRecvError::Empty) => false,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.status_rx = None;
                self.status_message = "状态已更新".to_string();
                true
            }
        }
    }
    pub fn open_tunnel_dialog(&mut self) {
        self.close_popups();
        let server_host = self.current_server().map(|server| server.host);
        if let (Some(host), Some(draft)) = (server_host, self.current_tunnel_draft_mut()) {
            draft.remote_host = host;
        }
        self.show_tunnel_dialog = true;
    }

    pub fn open_ai_settings(&mut self) {
        self.close_popups();
        self.load_saved_ai_key_into_input();
        self.show_ai_settings = true;
    }

    fn close_popups(&mut self) {
        self.show_server_form = false;
        self.show_tunnel_dialog = false;
        self.show_ai_settings = false;
        let _ = self.update_current_ai_state(|ai| {
            ai.show_command_dialog = false;
            ai.show_explanation_dialog = false;
        });
        self.error_dialog = None;
        self.confirm_dialog = None;
    }

    pub fn refresh_files_current_path(&mut self) {
        let Some(server) = self.current_server() else {
            self.status_message = "???????".to_string();
            return;
        };
        match self
            .current_files_mut()
            .map(|files| files.manager.refresh_current_path(server))
        {
            Some(Ok(message)) => self.status_message = message,
            Some(Err(error)) => self.status_message = format!("SFTP ?????{error}"),
            None => self.status_message = "???????".to_string(),
        }
    }

    pub fn open_remote_directory(&mut self, path: String) {
        let Some(server) = self.current_server() else {
            self.status_message = "???????".to_string();
            return;
        };
        match self
            .current_files_mut()
            .map(|files| files.manager.open_directory(server, path))
        {
            Some(Ok(message)) => self.status_message = message,
            Some(Err(error)) => self.status_message = format!("SFTP ?????{error}"),
            None => self.status_message = "???????".to_string(),
        }
    }

    pub fn select_remote_entry(&mut self, entry: RemoteFileEntry) {
        if let Some(files) = self.current_files_mut() {
            files.manager.select_entry(entry);
        }
    }

    pub fn open_remote_file_editor(&mut self, entry: RemoteFileEntry) {
        if entry.is_dir {
            self.open_remote_directory(entry.path);
            return;
        }
        if entry.size_bytes.is_some_and(|size| size > 1024 * 1024) {
            self.error_dialog = Some("????????????? 1 MB ????".to_string());
            self.status_message = "????".to_string();
            return;
        }
        let Some(server) = self.current_server() else {
            self.status_message = "???????".to_string();
            return;
        };
        if let Some(files) = self.current_files_mut() {
            self.status_message = files.manager.open_file_editor(server, entry);
        }
    }

    pub fn save_open_file_editor(&mut self) {
        let Some(server) = self.current_server() else {
            self.status_message = "???????".to_string();
            return;
        };
        if let Some(message) = self
            .current_files_mut()
            .and_then(|files| files.manager.save_open_file_editor(server))
        {
            self.status_message = message;
        }
    }

    pub fn close_file_editor(&mut self) {
        if let Some(files) = self.current_files_mut() {
            files.manager.close_file_editor();
        }
    }

    pub fn delete_selected_remote_entry(&mut self) {
        let Some(entry) = self
            .current_files()
            .and_then(|files| files.manager.selected_entry())
        else {
            self.status_message = "??????".to_string();
            return;
        };
        self.request_delete_remote_entry(entry);
    }

    pub fn request_delete_remote_entry(&mut self, entry: RemoteFileEntry) {
        let kind = if entry.is_dir { "目录" } else { "文件" };
        self.close_popups();
        self.confirm_dialog = Some(ConfirmDialog {
            title: format!("删除{kind}"),
            message: format!("确定删除{kind}「{}」吗？", entry.name),
            confirm_label: "删除".to_string(),
            action: ConfirmAction::DeleteRemoteEntry(entry),
        });
    }

    pub fn upload_local_file(&mut self, local_path: PathBuf) {
        let Some(server) = self.current_server() else {
            self.status_message = "???????".to_string();
            return;
        };
        if let Some(files) = self.current_files_mut() {
            self.status_message = files.manager.upload_local_file(server, local_path);
        }
    }

    pub fn download_selected_remote_file(&mut self, local_path: PathBuf) {
        let Some(server) = self.current_server() else {
            self.status_message = "???????".to_string();
            return;
        };
        match self
            .current_files_mut()
            .map(|files| files.manager.download_selected_file(server, local_path))
        {
            Some(Ok(message)) => self.status_message = message,
            Some(Err(error)) => self.status_message = error,
            None => self.status_message = "???????".to_string(),
        }
    }

    pub fn open_parent_directory(&mut self) {
        let Some(server) = self.current_server() else {
            self.status_message = "???????".to_string();
            return;
        };
        match self
            .current_files_mut()
            .map(|files| files.manager.open_parent_directory(server))
        {
            Some(Ok(message)) => self.status_message = message,
            Some(Err(error)) => self.status_message = format!("SFTP ?????{error}"),
            None => self.status_message = "???????".to_string(),
        }
    }

    pub fn create_remote_directory(&mut self) {
        let Some(server) = self.current_server() else {
            self.status_message = "?????".to_string();
            return;
        };
        match self
            .current_files_mut()
            .map(|files| files.manager.create_directory(server))
        {
            Some(Ok(message)) => self.status_message = message,
            Some(Err(error)) => self.status_message = format!("?????{error}"),
            None => self.status_message = "?????".to_string(),
        }
    }

    pub fn delete_remote_entry(&mut self, entry: RemoteFileEntry) {
        let Some(server) = self.current_server() else {
            self.status_message = "?????".to_string();
            return;
        };
        match self
            .current_files_mut()
            .map(|files| files.manager.delete_entry(server, entry))
        {
            Some(Ok(message)) => self.status_message = message,
            Some(Err(error)) => self.status_message = format!("?????{error}"),
            None => self.status_message = "?????".to_string(),
        }
    }

    pub fn begin_rename_remote_entry(&mut self, entry: RemoteFileEntry) {
        if let Some(files) = self.current_files_mut() {
            files.manager.begin_rename_entry(entry);
        }
    }

    pub fn submit_remote_rename(&mut self) {
        let Some(server) = self.current_server() else {
            self.status_message = "?????".to_string();
            return;
        };
        match self
            .current_files_mut()
            .map(|files| files.manager.submit_rename(server))
        {
            Some(Ok(message)) => self.status_message = message,
            Some(Err(error)) => self.status_message = format!("?????{error}"),
            None => self.status_message = "?????".to_string(),
        }
    }

    pub fn poll_file_manager(&mut self) {
        let Some(files) = self.current_files_mut() else {
            return;
        };
        let poll = files.manager.poll();
        if let Some(message) = poll.status_message {
            self.status_message = message;
        }
        if let Some(error) = poll.error_dialog {
            self.error_dialog = Some(error);
        }
    }

    pub fn start_tunnel(&mut self) {
        let Some(server_index) = self.selected_server else {
            self.status_message = "请选择服务器".to_string();
            return;
        };
        let Some(server) = self.servers.get(server_index).cloned() else {
            self.status_message = "请选择服务器".to_string();
            return;
        };
        let Some(draft) = self
            .workspaces
            .get(server_index)
            .map(|workspace| workspace.tunnel.draft.clone())
        else {
            self.status_message = "请选择服务器".to_string();
            return;
        };

        // Snapshot the draft before starting so UI edits do not race the tunnel request.
        let local_port = match draft.local_port.trim().parse::<u16>() {
            Ok(port) if port > 0 => port,
            _ => {
                self.status_message = "本地端口无效".to_string();
                return;
            }
        };
        let remote_host = draft.remote_host.trim().to_string();
        if remote_host.is_empty() {
            self.status_message = "远程主机不能为空".to_string();
            return;
        }
        let remote_port = match draft.remote_port.trim().parse::<u16>() {
            Ok(port) if port > 0 => port,
            _ => {
                self.status_message = "远程端口无效".to_string();
                return;
            }
        };

        self.stop_tunnel_for_server(server_index);
        let request = TunnelRequest {
            server,
            local_port,
            remote_host: remote_host.clone(),
            remote_port,
        };
        match tunnel::start_local_forward(request) {
            Ok(handle) => {
                if let Some(workspace) = self.workspaces.get_mut(server_index) {
                    workspace.tunnel.handle = Some(handle);
                    workspace.tunnel.active = true;
                    workspace.tunnel.active_connections = 0;
                    workspace.tunnel.last_error = None;
                }
                self.status_message =
                    format!("隧道已启动：127.0.0.1:{local_port} -> {remote_host}:{remote_port}");
            }
            Err(error) => {
                if let Some(workspace) = self.workspaces.get_mut(server_index) {
                    workspace.tunnel.handle = None;
                    workspace.tunnel.active = false;
                    workspace.tunnel.active_connections = 0;
                    workspace.tunnel.last_error = Some(error.clone());
                }
                self.status_message = format!("隧道启动失败：{error}");
            }
        }
    }

    pub fn poll_realtime_server_metrics(&mut self) -> bool {
        if self.status_rx.is_some() {
            return false;
        }
        let Some(index) = self.selected_server else {
            return false;
        };
        let Some(workspace) = self.workspaces.get(index) else {
            return false;
        };
        if !workspace
            .selected_terminal()
            .is_some_and(|terminal| terminal.connected)
        {
            return false;
        }
        let should_refresh = workspace
            .last_metrics_refresh
            .map(|last| last.elapsed() >= Duration::from_secs(1))
            .unwrap_or(true);
        if !should_refresh {
            return false;
        }
        self.refresh_server_metrics_silent(index);
        true
    }

    pub fn stop_tunnel(&mut self) {
        let Some(server_index) = self.selected_server else {
            return;
        };
        self.stop_tunnel_for_server(server_index);
        self.status_message = "隧道已停止".to_string();
    }

    fn stop_tunnel_for_server(&mut self, server_index: usize) {
        if let Some(workspace) = self.workspaces.get_mut(server_index) {
            workspace.tunnel.handle = None;
            workspace.tunnel.active = false;
            workspace.tunnel.active_connections = 0;
        }
    }

    pub fn poll_tunnel_events(&mut self) -> bool {
        let mut received_event = None;
        // Poll one tunnel event per frame; each workspace owns its server's tunnel handle.
        for (index, workspace) in self.workspaces.iter().enumerate() {
            if let Some(handle) = &workspace.tunnel.handle {
                match handle.event_rx.try_recv() {
                    Ok(event) => {
                        received_event = Some((index, event));
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => {}
                    Err(mpsc::TryRecvError::Disconnected) => {
                        received_event = Some((index, TunnelEvent::Stopped));
                        break;
                    }
                }
            }
        }

        let Some((server_index, event)) = received_event else {
            return false;
        };

        match event {
            TunnelEvent::Stopped => {
                if let Some(workspace) = self.workspaces.get_mut(server_index) {
                    workspace.tunnel.handle = None;
                    workspace.tunnel.active = false;
                    workspace.tunnel.active_connections = 0;
                }
                if self.selected_server == Some(server_index) {
                    self.status_message = "隧道已停止".to_string();
                }
            }
            TunnelEvent::ConnectionOpened => {
                if let Some(workspace) = self.workspaces.get_mut(server_index) {
                    workspace.tunnel.active_connections += 1;
                    workspace.tunnel.last_error = None;
                }
            }
            TunnelEvent::ConnectionClosed => {
                if let Some(workspace) = self.workspaces.get_mut(server_index) {
                    workspace.tunnel.active_connections =
                        workspace.tunnel.active_connections.saturating_sub(1);
                }
            }
            TunnelEvent::ConnectionFailed(error) => {
                if let Some(workspace) = self.workspaces.get_mut(server_index) {
                    workspace.tunnel.last_error = Some(error.clone());
                }
                if self.selected_server == Some(server_index) {
                    self.status_message = format!("隧道连接失败：{error}");
                }
            }
        }
        true
    }
    pub fn poll_ai_events(&mut self) -> bool {
        let mut finished = None;
        if let Some(rx) = self
            .current_ai_state()
            .and_then(|ai| ai.suggestion_rx.as_ref())
        {
            if let Ok(result) = rx.try_recv() {
                finished = Some(result);
            }
        }

        let Some(result) = finished else {
            return false;
        };

        match result {
            Ok(suggestion) => {
                let _ = self.update_current_ai_state(|ai| {
                    ai.busy = false;
                    ai.suggestion_rx = None;
                    ai.editable_command = suggestion.command.clone();
                    ai.pending_suggestion = Some(suggestion);
                    ai.pending_request.clear();
                    ai.show_command_dialog = true;
                });
                self.status_message = "?????".to_string();
            }
            Err(error) => {
                let _ = self.update_current_ai_state(|ai| {
                    ai.busy = false;
                    ai.suggestion_rx = None;
                    ai.pending_request.clear();
                });
                let message = format_ai_error(&error);
                self.error_dialog = Some(message.clone());
                self.status_message = message;
            }
        }
        true
    }

    pub fn poll_ai_explanation_events(&mut self) -> bool {
        let mut finished = None;
        if let Some(rx) = self
            .current_ai_state()
            .and_then(|ai| ai.explanation_rx.as_ref())
        {
            if let Ok(result) = rx.try_recv() {
                finished = Some(result);
            }
        }

        let Some(result) = finished else {
            return false;
        };

        match result {
            Ok(explanation) => {
                let explanation = sanitize_ai_explanation(explanation);
                let _ = self.update_current_ai_state(|ai| {
                    ai.busy = false;
                    ai.explanation_rx = None;
                    ai.explanation = Some(explanation);
                    ai.show_explanation_dialog = false;
                });
                self.status_message = "AI ????".to_string();
            }
            Err(error) => {
                let _ = self.update_current_ai_state(|ai| {
                    ai.busy = false;
                    ai.explanation_rx = None;
                });
                let message = format_ai_error(&error);
                self.error_dialog = Some(message.clone());
                self.status_message = message;
            }
        }
        true
    }

    pub fn cancel_pending_command(&mut self) {
        let _ = self.update_current_ai_state(|ai| {
            ai.show_command_dialog = false;
            ai.pending_suggestion = None;
            ai.pending_request.clear();
        });
        self.status_message = "?????".to_string();
    }

    pub fn dismiss_pending_command(&mut self) {
        let _ = self.update_current_ai_state(|ai| {
            ai.show_command_dialog = false;
            ai.pending_suggestion = None;
        });
    }

    pub fn clear_ai_explanation_for_current_server(&mut self) {
        let _ = self.update_current_ai_state(|ai| {
            ai.explanation = None;
            ai.show_explanation_dialog = false;
        });
    }

    pub fn save_ai_config(&mut self) {
        let store = AiStore::new(app_data_dir());
        if !self.ai_key_input.trim().is_empty() {
            match store.protect_secret(self.ai_key_input.trim()) {
                Ok(secret) => self.ai_config.api_key_encrypted = Some(secret),
                Err(error) => {
                    self.status_message = format!("操作失败：{error}");
                    return;
                }
            }
        }
        self.save_ai_config_without_new_key();
        if self.ai_configured {
            self.load_saved_ai_key_into_input();
        }
    }

    fn load_saved_ai_key_into_input(&mut self) {
        let store = AiStore::new(app_data_dir());
        match store.decrypt_config_api_key(&self.ai_config) {
            Ok(Some(api_key)) => self.ai_key_input = api_key,
            Ok(None) => self.ai_key_input.clear(),
            Err(error) => {
                self.ai_key_input.clear();
                self.status_message = format!("操作失败：{error}");
            }
        }
    }

    pub fn clear_ai_key(&mut self) {
        self.ai_key_input.clear();
        self.ai_config.api_key_encrypted = None;
        self.ai_configured = provider_allows_empty_api_key(&self.ai_config);
        self.save_ai_config_without_new_key();
    }

    fn resolve_ai_api_key(&mut self, store: &AiStore, config: &ProviderConfig) -> Option<String> {
        match store.decrypt_config_api_key(config) {
            Ok(Some(api_key)) if !api_key.trim().is_empty() => Some(api_key),
            Ok(_) if provider_allows_empty_api_key(config) => Some(String::new()),
            Ok(_) => {
                self.ai_configured = false;
                self.close_popups();
                let message = format_ai_error("API key not configured");
                self.error_dialog = Some(message.clone());
                self.status_message = message;
                None
            }
            Err(error) => {
                self.close_popups();
                let message = format!("AI 配置读取失败：{error}");
                self.error_dialog = Some(message.clone());
                self.status_message = message;
                None
            }
        }
    }

    pub fn fetch_available_models(&mut self) {
        let store = AiStore::new(app_data_dir());
        let config = self.ai_config.clone();
        let api_key = if !self.ai_key_input.trim().is_empty() {
            self.ai_key_input.trim().to_string()
        } else {
            match store.decrypt_config_api_key(&config) {
                Ok(Some(api_key)) if !api_key.trim().is_empty() => api_key,
                Ok(_) if provider_allows_empty_api_key(&config) => String::new(),
                Ok(_) => {
                    self.status_message = "状态已更新".to_string();
                    return;
                }
                Err(error) => {
                    self.status_message = format!("操作失败：{error}");
                    return;
                }
            }
        };

        let (tx, rx) = mpsc::channel();
        self.last_model_fetch_base_url = Some(config.base_url.trim().to_string());
        self.model_list_rx = Some(rx);
        self.model_list_loading = true;
        self.status_message = "状态已更新".to_string();
        thread::spawn(move || {
            let result = match tokio::runtime::Runtime::new() {
                Ok(runtime) => runtime.block_on(fetch_model_ids(
                    &config.base_url,
                    &api_key,
                    config.timeout_seconds,
                )),
                Err(error) => Err(format!("AI 运行时失败：{error}")),
            };
            let _ = tx.send(result);
        });
    }

    pub fn auto_fetch_models_for_current_base_url(&mut self) {
        let base_url = self.ai_config.base_url.trim().to_string();
        if base_url.is_empty() || self.model_list_loading {
            return;
        }
        if !provider_allows_empty_api_key(&self.ai_config)
            && self.ai_key_input.trim().is_empty()
            && self.ai_config.api_key_encrypted.is_none()
        {
            return;
        }
        if self.last_model_fetch_base_url.as_deref() == Some(base_url.as_str()) {
            return;
        }
        self.available_models.clear();
        self.fetch_available_models();
    }

    pub fn poll_model_list(&mut self) {
        let Some(rx) = &self.model_list_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(models)) => {
                let count = models.len();
                self.available_models = models;
                if !self.available_models.is_empty()
                    && !self
                        .available_models
                        .iter()
                        .any(|model| model == &self.ai_config.model)
                {
                    self.set_model_from_list(self.available_models[0].clone());
                }
                self.model_list_loading = false;
                self.model_list_rx = None;
                self.status_message = format!("已获取 {count} 个模型");
            }
            Ok(Err(error)) => {
                self.model_list_loading = false;
                self.model_list_rx = None;
                self.status_message = format!("操作失败：{error}");
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => {
                self.model_list_loading = false;
                self.model_list_rx = None;
                self.status_message = "状态已更新".to_string();
            }
        }
    }

    pub fn set_model_from_list(&mut self, model: String) {
        self.ai_config.model = model.clone();
        let _ = self.update_current_ai_state(|ai| {
            if !ai.busy {
                ai.active_model = model;
            }
        });
    }

    pub fn refresh_files(&mut self, path: impl Into<String>) {
        let Some(server) = self.current_server() else {
            self.status_message = "???????".to_string();
            return;
        };
        match self
            .current_files_mut()
            .map(|files| files.manager.refresh(server, path.into()))
        {
            Some(Ok(message)) => self.status_message = message,
            Some(Err(error)) => self.status_message = format!("SFTP ?????{error}"),
            None => self.status_message = "???????".to_string(),
        }
    }

    fn refresh_server_files(&mut self, server_index: usize, path: impl Into<String>) {
        let Some(server) = self.servers.get(server_index).cloned() else {
            self.status_message = "请选择有效服务器".to_string();
            return;
        };
        let Some(files) = self
            .workspaces
            .get_mut(server_index)
            .map(|workspace| &mut workspace.files)
        else {
            self.status_message = "请选择有效服务器".to_string();
            return;
        };
        match files.manager.refresh(server, path.into()) {
            Ok(message) if self.selected_server == Some(server_index) => {
                self.status_message = message;
            }
            Ok(_) => {}
            Err(error) if self.selected_server == Some(server_index) => {
                self.status_message = format!("SFTP 刷新失败：{error}");
            }
            Err(_) => {}
        }
    }

    pub fn refresh_server_metrics(&mut self, index: usize) {
        self.start_server_metrics_refresh(index, true);
    }

    fn refresh_server_metrics_silent(&mut self, index: usize) {
        self.start_server_metrics_refresh(index, false);
    }

    fn start_server_metrics_refresh(&mut self, index: usize, update_status: bool) {
        if self.status_rx.is_some() {
            return;
        }
        let Some(server) = self.servers.get(index).cloned() else {
            self.status_message = "状态已更新".to_string();
            return;
        };
        let (tx, rx) = mpsc::channel();
        self.status_rx = Some(rx);
        if let Some(workspace) = self.workspaces.get_mut(index) {
            workspace.last_metrics_refresh = Some(Instant::now());
        }
        if update_status {
            self.status_message = "状态已更新".to_string();
        }
        thread::Builder::new()
            .name("remote-server-status".to_string())
            .spawn(move || {
                let _ = tx.send((index, remote_status::fetch_metrics(server)));
            })
            .ok();
    }
    fn clear_file_manager(&mut self) {
        if let Some(files) = self.current_files_mut() {
            files.clear();
        }
    }

    fn save_ai_config_without_new_key(&mut self) {
        let store = AiStore::new(app_data_dir());
        match store.save_provider_config(&self.ai_config) {
            Ok(()) => {
                self.ai_configured = self.ai_config.api_key_encrypted.is_some()
                    || provider_allows_empty_api_key(&self.ai_config);
                let model = self.ai_config.model.clone();
                let _ = self.update_current_ai_state(|ai| {
                    if !ai.busy {
                        ai.active_model = model;
                    }
                });
                self.status_message = if self.ai_configured {
                    "AI 设置已保存".to_string()
                } else {
                    "AI Key 未配置".to_string()
                };
            }
            Err(error) => {
                self.status_message = format!("操作失败：{error}");
            }
        }
    }

    fn persist_servers(&self) -> Result<(), String> {
        let store = AiStore::new(app_data_dir());
        let stored = self
            .servers
            .iter()
            .map(|server| {
                let password_encrypted = if server.password.trim().is_empty() {
                    None
                } else {
                    Some(
                        store
                            .protect_secret(&server.password)
                            .map_err(|error| error.to_string())?,
                    )
                };
                Ok(StoredServerProfile {
                    name: server.name.clone(),
                    host: server.host.clone(),
                    port: server.port,
                    username: server.username.clone(),
                    password_encrypted,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let json = serde_json::to_string_pretty(&stored).map_err(|error| error.to_string())?;
        let path = servers_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        std::fs::write(path, json).map_err(|error| error.to_string())
    }

    pub fn start_ai_suggestion(&mut self, input: String, terminal_output: String) {
        let store = AiStore::new(app_data_dir());
        let config = self.ai_config.clone();
        let Some(api_key) = self.resolve_ai_api_key(&store, &config) else {
            return;
        };

        let request = input.clone();
        let (tx, rx) = mpsc::channel();
        if !self.update_current_ai_state(|ai| {
            ai.suggestion_rx = Some(rx);
            ai.busy = true;
            ai.active_model = config.model.clone();
            ai.pending_request = input;
            ai.pending_suggestion = None;
            ai.editable_command.clear();
            ai.show_command_dialog = false;
        }) {
            self.status_message = "???????".to_string();
            return;
        }
        self.status_message = "??????".to_string();

        thread::spawn(move || {
            let result = match tokio::runtime::Runtime::new() {
                Ok(runtime) => runtime.block_on(async move {
                    let engine = AiEngine::new(
                        AiEngineConfig {
                            provider: config,
                            behavior: Default::default(),
                        },
                        Some(api_key),
                    );
                    let context = TerminalAgentContext {
                        conversation_id: String::new(),
                        history_info_summary: String::new(),
                        recent_terminal_output: terminal_output,
                    };
                    engine
                        .suggest_command(&request, &context)
                        .await
                        .map_err(|error| error.to_string())
                }),
                Err(error) => Err(format!("AI ??????{error}")),
            };
            let _ = tx.send(result);
        });
    }

    pub fn build_ai_command_context(&self, terminal_visible_output: String) -> String {
        build_ai_command_context(
            self.selected_server
                .and_then(|index| self.servers.get(index))
                .cloned(),
            self.selected_server
                .and_then(|index| self.workspaces.get(index))
                .and_then(|workspace| workspace.metrics.clone()),
            self.selected_server
                .and_then(|index| self.workspaces.get(index))
                .and_then(|workspace| workspace.selected_terminal())
                .map(|terminal| {
                    (
                        terminal.connected,
                        terminal.status.clone(),
                        terminal.term_cols(),
                        terminal.term_rows(),
                    )
                }),
            self.selected_server
                .and_then(|index| self.workspaces.get(index))
                .map(|workspace| workspace.files.manager.state().current_path.clone()),
            &terminal_visible_output,
        )
    }

    pub fn start_ai_explanation(&mut self, selected_text: String) {
        let selected_text = selected_text.trim().to_string();
        if selected_text.is_empty() {
            self.status_message = "????????????".to_string();
            return;
        }
        if self.current_ai_state().is_some_and(|ai| ai.busy) {
            self.status_message = "AI ????".to_string();
            return;
        }
        let store = AiStore::new(app_data_dir());
        let config = self.ai_config.clone();
        let Some(api_key) = self.resolve_ai_api_key(&store, &config) else {
            return;
        };

        let (tx, rx) = mpsc::channel();
        if !self.update_current_ai_state(|ai| {
            ai.explanation_rx = Some(rx);
            ai.busy = true;
            ai.pending_request.clear();
            ai.pending_suggestion = None;
            ai.show_command_dialog = false;
            ai.active_model = config.model.clone();
            ai.explanation = None;
            ai.show_explanation_dialog = false;
        }) {
            self.status_message = "???????".to_string();
            return;
        }
        self.status_message = "AI ????????".to_string();

        thread::spawn(move || {
            let result = match tokio::runtime::Runtime::new() {
                Ok(runtime) => runtime.block_on(async move {
                    let engine = AiEngine::new(
                        AiEngineConfig {
                            provider: config,
                            behavior: Default::default(),
                        },
                        Some(api_key),
                    );
                    let (event_tx, mut event_rx) = tokio::sync::mpsc::unbounded_channel();
                    engine
                        .analyze_output_stream(&selected_text, event_tx)
                        .await
                        .map_err(|error| error.to_string())?;

                    let mut analysis = String::new();
                    let mut final_data = None;
                    while let Ok(event) = event_rx.try_recv() {
                        match event {
                            AiStreamEvent::StreamChunk { delta } => analysis.push_str(&delta),
                            AiStreamEvent::Complete {
                                response: AiResponse::OutputAnalysis(data),
                            } => final_data = Some(data),
                            AiStreamEvent::Error { message, .. } => return Err(message),
                            _ => {}
                        }
                    }

                    if let Some(data) = final_data {
                        Ok(data)
                    } else if !analysis.trim().is_empty() {
                        Ok(OutputAnalysisData {
                            analysis,
                            recovery: String::new(),
                            error_detected: false,
                            error_cue: None,
                            risk_indicators: Vec::new(),
                        })
                    } else {
                        Err("AI ???????".to_string())
                    }
                }),
                Err(error) => Err(format!("AI ??????{error}")),
            };
            let _ = tx.send(result);
        });
    }
}

fn load_servers(store: &AiStore, path: PathBuf) -> Result<Vec<ServerProfile>, String> {
    let json = match std::fs::read_to_string(path) {
        Ok(json) => json,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.to_string()),
    };
    let stored: Vec<StoredServerProfile> =
        serde_json::from_str(&json).map_err(|error| error.to_string())?;
    stored
        .into_iter()
        .map(|server| {
            let password = server
                .password_encrypted
                .as_deref()
                .map(|encrypted| {
                    store
                        .unprotect_secret(encrypted)
                        .map_err(|error| error.to_string())
                })
                .transpose()?
                .unwrap_or_default();
            Ok(ServerProfile {
                name: server.name,
                host: server.host,
                port: server.port,
                username: server.username,
                password,
            })
        })
        .collect()
}

fn app_data_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("AI Operations Assistant")
}

fn servers_path() -> PathBuf {
    app_data_dir().join("servers.json")
}

fn is_natural_language_request(input: &str) -> bool {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return false;
    }
    trimmed
        .chars()
        .any(|character| ('\u{4e00}'..='\u{9fff}').contains(&character))
}

pub fn is_ai_request(input: &str) -> bool {
    is_natural_language_request(input)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_ai_text_removes_markdown_noise() {
        let text = "### 解释\n- 这是磁盘使用情况，整体正常。\n\n```bash\ndf -h\n```";

        assert_eq!(compact_ai_text(text), "解释\n这是磁盘使用情况，整体正常。");
    }

    #[test]
    fn compact_ai_text_keeps_only_short_suggestion_line() {
        let text =
            "这是错误日志，服务启动失败。\n建议：检查端口是否被占用。\n建议下一步执行很多命令";

        assert_eq!(
            compact_ai_text(text),
            "这是错误日志，服务启动失败。\n建议：检查端口是否被占用。"
        );
    }

    #[test]
    fn compact_ai_text_removes_irrelevant_user_context() {
        let text = "输出是 df -h 命令，显示磁盘空间使用情况。\n用户是 root。\n当前目录是 /root。\noverlay 文件系统来自 Docker 容器层。";

        assert_eq!(
            compact_ai_text(text),
            "输出是 df -h 命令，显示磁盘空间使用情况。\noverlay 文件系统来自 Docker 容器层。"
        );
    }

    #[test]
    fn compact_ai_text_keeps_main_information_without_character_truncation() {
        let text = "根分区 /dev/vda3 容量 40G，已用 18G，可用 21G，使用率 47%。\n/var/lib/docker/overlay2 下有多个 overlay 挂载，属于 Docker 容器层视图。\n没有看到 90% 以上的高占用分区。";

        assert_eq!(
            compact_ai_text(text),
            "根分区 /dev/vda3 容量 40G，已用 18G，可用 21G，使用率 47%。\n/var/lib/docker/overlay2 下有多个 overlay 挂载，属于 Docker 容器层视图。\n没有看到 90% 以上的高占用分区。"
        );
    }

    #[test]
    fn compact_ai_text_removes_no_advice_meta_sentence() {
        let text = "这段输出表示目录列表读取成功，因此不需要添加建议。\n无需建议。";

        assert_eq!(compact_ai_text(text), "这段输出表示目录列表读取成功");
    }

    #[test]
    fn compact_ai_text_removes_prompt_echo() {
        let text = "文件系统的磁盘使用情况，用户输入只有命令和输出，没有错误或警告。\n我们需要用1-2句中文解释输出内容。由于没有错误或异常，不需要添加建议。";

        assert_eq!(
            compact_ai_text(text),
            "文件系统的磁盘使用情况，用户输入只有命令和输出，没有错误或警告。"
        );
    }

    #[test]
    fn compact_ai_text_removes_reasoning_process_echo() {
        let text = "我们被问到：分析SSH终端输出。输出是df-h命令的结果，显示磁盘使用情况。需要分析并给出简短解释。注意：输出中有overlay文件系统，这是Docker的overlayfs。总体看，根分区/dev/vda3使用45%，系统正常，没有错误或警告。按照指令，如果正常则只解释不添加建议。所以回答：磁盘使用正常。";

        assert_eq!(
            compact_ai_text(text),
            "输出是df-h命令的结果，显示磁盘使用情况。\n总体看，根分区/dev/vda3使用45%，系统正常，没有错误或警告。"
        );
    }

    #[test]
    fn ai_command_context_includes_server_status_and_terminal_without_password() {
        let context = build_ai_command_context(
            Some(ServerProfile {
                name: "生产环境".to_string(),
                host: "10.0.0.8".to_string(),
                port: 22,
                username: "root".to_string(),
                password: "secret-password".to_string(),
            }),
            Some(ServerMetrics {
                cpu_percent: Some(12.3),
                memory_percent: Some(45.6),
                disk_percent: Some(78.9),
                rx_bytes_per_sec: Some(2048.0),
                tx_bytes_per_sec: Some(1024.0 * 1024.0),
                load_average: Some("0.11 0.22 0.33".to_string()),
                updated_at_epoch: 1,
            }),
            Some((true, "已连接".to_string(), 120, 32)),
            Some("/var/log".to_string()),
            "root@server:~# df -h",
        );

        assert!(context.contains("生产环境"));
        assert!(context.contains("root@10.0.0.8:22"));
        assert!(context.contains("CPU 12.3%"));
        assert!(context.contains("文件管理当前目录：/var/log"));
        assert!(context.contains("root@server:~# df -h"));
        assert!(!context.contains("secret-password"));
    }

    #[test]
    fn connection_refresh_reuses_cached_server_metrics() {
        let mut backend = DesktopBackend::new();
        backend.servers = vec![ServerProfile {
            name: "cached".to_string(),
            host: "127.0.0.1".to_string(),
            port: 22,
            username: "root".to_string(),
            password: "pw".to_string(),
        }];
        backend.sync_server_state();
        backend.selected_server = Some(0);
        backend.workspaces[0].metrics = Some(ServerMetrics {
            cpu_percent: Some(1.0),
            memory_percent: Some(2.0),
            disk_percent: Some(3.0),
            rx_bytes_per_sec: None,
            tx_bytes_per_sec: None,
            load_average: None,
            updated_at_epoch: 1,
        });

        backend.schedule_connection_refresh(0);
        for refresh in &mut backend.deferred_connection_refreshes {
            refresh.metrics_at = Instant::now() - Duration::from_secs(1);
            refresh.files_at = Instant::now() + Duration::from_secs(60);
        }
        backend.poll_deferred_connection_refreshes();

        assert!(backend.status_rx.is_none());
        assert_eq!(
            backend.workspaces[0].metrics.as_ref().unwrap().cpu_percent,
            Some(1.0)
        );
    }

    #[test]
    fn deleting_server_clears_cached_workspace_and_pending_refresh() {
        let mut backend = DesktopBackend::new();
        backend.servers = vec![ServerProfile {
            name: "cached".to_string(),
            host: "127.0.0.1".to_string(),
            port: 22,
            username: "root".to_string(),
            password: "pw".to_string(),
        }];
        backend.sync_server_state();
        backend.selected_server = Some(0);
        backend.workspaces[0].metrics = Some(ServerMetrics {
            cpu_percent: Some(1.0),
            memory_percent: Some(2.0),
            disk_percent: Some(3.0),
            rx_bytes_per_sec: None,
            tx_bytes_per_sec: None,
            load_average: None,
            updated_at_epoch: 1,
        });
        backend.workspaces[0].ai.busy = true;
        backend.schedule_connection_refresh(0);
        let (_tx, rx) = mpsc::channel();
        backend.status_rx = Some(rx);

        backend.clear_server_runtime_cache(0);

        assert!(backend.deferred_connection_refreshes.is_empty());
        assert!(backend.status_rx.is_none());
        assert!(backend.workspaces[0].metrics.is_none());
        assert!(!backend.workspaces[0].ai.busy);
    }

    #[test]
    fn deleting_server_reindexes_pending_refreshes_after_deleted_server() {
        let mut backend = DesktopBackend::new();
        backend.servers = vec![
            ServerProfile {
                name: "deleted".to_string(),
                host: "127.0.0.1".to_string(),
                port: 22,
                username: "root".to_string(),
                password: "pw".to_string(),
            },
            ServerProfile {
                name: "remaining".to_string(),
                host: "127.0.0.2".to_string(),
                port: 22,
                username: "root".to_string(),
                password: "pw".to_string(),
            },
        ];
        backend.sync_server_state();
        backend.schedule_connection_refresh(1);

        backend.clear_server_runtime_cache(0);

        assert_eq!(backend.deferred_connection_refreshes.len(), 1);
        assert_eq!(backend.deferred_connection_refreshes[0].server_index, 0);
    }

    #[test]
    fn deferred_file_refresh_targets_connected_server_not_current_selection() {
        let mut backend = DesktopBackend::new();
        backend.servers = vec![
            ServerProfile {
                name: "connected".to_string(),
                host: "127.0.0.1".to_string(),
                port: 22,
                username: "root".to_string(),
                password: "pw".to_string(),
            },
            ServerProfile {
                name: "selected".to_string(),
                host: "127.0.0.2".to_string(),
                port: 22,
                username: "root".to_string(),
                password: "pw".to_string(),
            },
        ];
        backend.sync_server_state();
        backend.selected_server = Some(1);
        backend.schedule_connection_refresh(0);
        for refresh in &mut backend.deferred_connection_refreshes {
            refresh.metrics_started = true;
            refresh.files_at = Instant::now() - Duration::from_secs(1);
        }

        backend.poll_deferred_connection_refreshes();

        assert!(backend.workspaces[0].files.manager.state().loading);
        assert!(!backend.workspaces[1].files.manager.state().loading);
    }

    #[test]
    fn connection_followup_refreshes_wait_for_terminal_to_settle() {
        let mut backend = DesktopBackend::new();

        backend.schedule_connection_refresh(0);

        let refresh = backend.deferred_connection_refreshes.first().unwrap();
        assert!(refresh.metrics_at > Instant::now() + Duration::from_millis(1500));
        assert!(refresh.files_at > Instant::now() + Duration::from_millis(3500));
    }

    #[test]
    fn tunnel_dialog_uses_selected_server_host_as_remote_host() {
        let mut backend = DesktopBackend::new();
        backend.servers = vec![ServerProfile {
            name: "selected".to_string(),
            host: "10.0.0.8".to_string(),
            port: 22,
            username: "root".to_string(),
            password: "pw".to_string(),
        }];
        backend.sync_server_state();
        backend.selected_server = Some(0);
        backend.current_tunnel_draft_mut().unwrap().remote_host = "127.0.0.1".to_string();

        backend.open_tunnel_dialog();

        assert_eq!(
            backend.current_tunnel_draft().unwrap().remote_host,
            "10.0.0.8"
        );
        assert!(backend.show_tunnel_dialog);
    }

    #[test]
    fn tunnel_drafts_are_isolated_per_server() {
        let mut backend = DesktopBackend::new();
        backend.servers = vec![
            ServerProfile {
                name: "a".to_string(),
                host: "10.0.0.8".to_string(),
                port: 22,
                username: "root".to_string(),
                password: "pw".to_string(),
            },
            ServerProfile {
                name: "b".to_string(),
                host: "10.0.0.9".to_string(),
                port: 22,
                username: "root".to_string(),
                password: "pw".to_string(),
            },
        ];
        backend.sync_server_state();

        backend.selected_server = Some(0);
        backend.current_tunnel_draft_mut().unwrap().local_port = "18080".to_string();
        backend.open_tunnel_dialog();
        backend.selected_server = Some(1);
        backend.current_tunnel_draft_mut().unwrap().local_port = "28080".to_string();
        backend.open_tunnel_dialog();

        assert_eq!(backend.workspaces[0].tunnel.draft.local_port, "18080");
        assert_eq!(backend.workspaces[0].tunnel.draft.remote_host, "10.0.0.8");
        assert_eq!(backend.workspaces[1].tunnel.draft.local_port, "28080");
        assert_eq!(backend.workspaces[1].tunnel.draft.remote_host, "10.0.0.9");
    }
}
