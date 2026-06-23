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

use crate::remote_files::{
    self, FileTransferDirection, FileTransferEvent, RemoteDirectoryListing, RemoteFileEntry,
    RemoteTextFile, SftpWorkerRequest,
};
use crate::remote_status::{self, ServerMetrics};
use crate::tunnel::{self, TunnelEvent, TunnelHandle, TunnelRequest};
use crate::workspace::{FileWorkspace, ServerWorkspace};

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

pub struct FileManagerState {
    pub current_path: String,
    pub entries: Vec<RemoteFileEntry>,
    pub root_entries: Vec<RemoteFileEntry>,
    pub selected_entry: Option<RemoteFileEntry>,
    pub loading: bool,
    pub creating_dir: bool,
    pub new_dir_name: String,
    pub renaming_entry: Option<RemoteFileEntry>,
    pub rename_name: String,
}

pub enum FileEditorResult {
    Opened(Result<RemoteTextFile, String>),
    Saved(Result<(), String>),
}

#[derive(Default)]
pub struct FileEditorState {
    pub open: bool,
    pub loading: bool,
    pub saving: bool,
    pub path: String,
    pub name: String,
    pub content: String,
    pub original_content: String,
    pub status: String,
    pub rx: Option<mpsc::Receiver<FileEditorResult>>,
}

impl FileEditorState {
    pub fn dirty(&self) -> bool {
        self.content != self.original_content
    }
}

impl Default for FileManagerState {
    fn default() -> Self {
        Self {
            current_path: String::new(),
            entries: Vec::new(),
            root_entries: Vec::new(),
            selected_entry: None,
            loading: false,
            creating_dir: false,
            new_dir_name: String::new(),
            renaming_entry: None,
            rename_name: String::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct TransferProgressState {
    pub direction: FileTransferDirection,
    pub file_name: String,
    pub transferred: u64,
    pub total: Option<u64>,
    pub finished: bool,
    pub failed: bool,
    pub finished_at: Option<Instant>,
}

impl TransferProgressState {
    pub fn ratio(&self) -> Option<f32> {
        let total = self.total?;
        if total == 0 {
            return Some(1.0);
        }
        Some((self.transferred as f32 / total as f32).clamp(0.0, 1.0))
    }
}

fn apply_listing_to_files(files: &mut FileWorkspace, listing: RemoteDirectoryListing) {
    let path = listing.path;
    let entries = listing.entries;
    let listing_for_cache = RemoteDirectoryListing {
        path: path.clone(),
        entries: entries.clone(),
    };
    files.cache.insert(path.clone(), listing_for_cache);
    if path == "/" {
        files.state.root_entries = entries.clone();
    }
    files.state.current_path = path;
    files.state.entries = entries;
    files.state.selected_entry = None;
    files.state.loading = false;
    files.state.creating_dir = false;
    files.state.new_dir_name.clear();
    files.state.renaming_entry = None;
    files.state.rename_name.clear();
    files.pending_list = None;
}

fn sanitize_ai_explanation(mut explanation: OutputAnalysisData) -> OutputAnalysisData {
    explanation.analysis = compact_ai_text(&explanation.analysis);
    explanation.recovery = String::new();
    explanation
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

    let Some(index) = cut_at else {
        return None;
    };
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
    pub tunnel_draft: TunnelDraft,
    pub tunnel_active: bool,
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
    ai_rx: Option<mpsc::Receiver<Result<CommandSuggestionData, String>>>,
    ai_explanation_rx: Option<mpsc::Receiver<Result<OutputAnalysisData, String>>>,
    model_list_rx: Option<mpsc::Receiver<Result<Vec<String>, String>>>,
    last_model_fetch_base_url: Option<String>,
    status_rx: Option<mpsc::Receiver<(usize, Result<ServerMetrics, String>)>>,
    deferred_connection_refreshes: Vec<DeferredConnectionRefresh>,
    tunnel_handle: Option<TunnelHandle>,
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
        let ai_configured = ai_config.api_key_encrypted.is_some();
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
            tunnel_draft: TunnelDraft::default(),
            tunnel_active: false,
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
            ai_rx: None,
            ai_explanation_rx: None,
            model_list_rx: None,
            last_model_fetch_base_url: None,
            status_rx: None,
            deferred_connection_refreshes: Vec::new(),
            tunnel_handle: None,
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

    pub fn current_files(&self) -> Option<&FileWorkspace> {
        self.current_workspace().map(|workspace| &workspace.files)
    }

    pub fn current_files_mut(&mut self) -> Option<&mut FileWorkspace> {
        self.current_workspace_mut()
            .map(|workspace| &mut workspace.files)
    }

    pub fn current_file_state(&self) -> Option<&FileManagerState> {
        self.current_files().map(|files| &files.state)
    }

    pub fn current_file_state_mut(&mut self) -> Option<&mut FileManagerState> {
        self.current_files_mut().map(|files| &mut files.state)
    }

    pub fn current_file_editor(&self) -> Option<&FileEditorState> {
        self.current_files().map(|files| &files.editor)
    }

    pub fn current_file_editor_mut(&mut self) -> Option<&mut FileEditorState> {
        self.current_files_mut().map(|files| &mut files.editor)
    }

    pub fn current_transfer_progress(&self) -> Option<&TransferProgressState> {
        self.current_files()
            .and_then(|files| files.transfer_progress.as_ref())
    }

    pub fn select_server_page(&mut self, index: usize, connected: bool) {
        if index >= self.servers.len() {
            self.status_message = "请选择有效服务器".to_string();
            return;
        }
        self.selected_server = Some(index);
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
                .map(|workspace| workspace.files.state.current_path.is_empty())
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
        let Some(workspace) = self.workspaces.get_mut(index) else {
            self.status_message = "请选择有效服务器".to_string();
            return;
        };
        if let Some(terminal) = workspace.selected_terminal_mut() {
            terminal.connect(&server.host, server.port, &server.username, &server.password);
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
            terminal.connect(&server.host, server.port, &server.username, &server.password);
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
                self.refresh_server_metrics(server_index);
                changed = true;
            }
            if now >= self.deferred_connection_refreshes[index].files_at
                && !self.deferred_connection_refreshes[index].files_started
            {
                self.deferred_connection_refreshes[index].files_started = true;
                self.refresh_files("/");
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
        self.deferred_connection_refreshes.push(DeferredConnectionRefresh {
            server_index,
            metrics_at: now + Duration::from_millis(250),
            files_at: now + Duration::from_millis(700),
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
            self.stop_tunnel();
            self.clear_file_manager();
            self.show_server_form = false;
        }
        self.status_message = "服务器已删除".to_string();
    }

    pub fn request_delete_server(&mut self, index: usize) {
        let Some(server_name) = self.servers.get(index).map(|server| server.name.clone()) else {
            self.status_message = "请选择有效服务器".to_string();
            return;
        };
        self.close_popups();
        self.confirm_dialog = Some(ConfirmDialog {
            title: "删除服务器".to_string(),
            message: format!("确定删除服务器「{}」吗？该操作会断开对应 SSH 会话。", server_name),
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
        self.show_command_dialog = false;
        self.show_ai_explanation_dialog = false;
        self.error_dialog = None;
        self.confirm_dialog = None;
    }


    pub fn refresh_files_current_path(&mut self) {
        let path = self
            .current_file_state()
            .map(|state| {
                if state.current_path.is_empty() {
                    "/".to_string()
                } else {
                    state.current_path.clone()
                }
            })
            .unwrap_or_else(|| "/".to_string());
        self.refresh_files_uncached(path);
    }

    pub fn open_remote_directory(&mut self, path: String) {
        if let Some(state) = self.current_file_state_mut() {
            state.selected_entry = None;
        }
        self.refresh_files(path);
    }

    pub fn select_remote_entry(&mut self, entry: RemoteFileEntry) {
        if let Some(state) = self.current_file_state_mut() {
            state.selected_entry = Some(entry);
        }
    }

    pub fn open_remote_file_editor(&mut self, entry: RemoteFileEntry) {
        if entry.is_dir {
            self.open_remote_directory(entry.path);
            return;
        }
        if entry.size_bytes.is_some_and(|size| size > 1024 * 1024) {
            self.error_dialog = Some("文件过大，暂不支持编辑超过 1 MB 的文件。".to_string());
            self.status_message = "文件过大".to_string();
            return;
        }
        let Some(server_index) = self.selected_server else {
            self.status_message = "请先选择服务器".to_string();
            return;
        };
        let Some(server) = self.servers.get(server_index).cloned() else {
            self.status_message = "请选择有效服务器".to_string();
            return;
        };
        let (tx, rx) = mpsc::channel();
        if let Some(editor) = self.current_file_editor_mut() {
            editor.open = true;
            editor.loading = true;
            editor.saving = false;
            editor.path = entry.path.clone();
            editor.name = entry.name.clone();
            editor.content.clear();
            editor.original_content.clear();
            editor.status = "正在打开".to_string();
            editor.rx = Some(rx);
        }
        self.status_message = "正在打开文件".to_string();
        thread::Builder::new()
            .name("remote-file-editor-open".to_string())
            .spawn(move || {
                let result = remote_files::read_text_file(server, entry.path, entry.name);
                let _ = tx.send(FileEditorResult::Opened(result));
            })
            .ok();
    }

    pub fn save_open_file_editor(&mut self) {
        let Some((path, content)) = self.current_file_editor().and_then(|editor| {
            editor.open.then(|| (editor.path.clone(), editor.content.clone()))
        }) else {
            return;
        };
        let Some(server_index) = self.selected_server else {
            self.status_message = "请先选择服务器".to_string();
            return;
        };
        let Some(server) = self.servers.get(server_index).cloned() else {
            self.status_message = "请选择有效服务器".to_string();
            return;
        };
        let (tx, rx) = mpsc::channel();
        if let Some(editor) = self.current_file_editor_mut() {
            editor.saving = true;
            editor.status = "正在保存".to_string();
            editor.rx = Some(rx);
        }
        self.status_message = "正在保存文件".to_string();
        thread::Builder::new()
            .name("remote-file-editor-save".to_string())
            .spawn(move || {
                let result = remote_files::write_text_file(server, path, content);
                let _ = tx.send(FileEditorResult::Saved(result));
            })
            .ok();
    }

    pub fn close_file_editor(&mut self) {
        if let Some(editor) = self.current_file_editor_mut() {
            *editor = FileEditorState::default();
        }
    }

    pub fn delete_selected_remote_entry(&mut self) {
        let Some(entry) = self
            .current_file_state()
            .and_then(|state| state.selected_entry.clone())
        else {
            self.status_message = "请先选择文件".to_string();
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
        let Some(server_index) = self.selected_server else {
            self.status_message = "请先选择服务器".to_string();
            return;
        };
        let Some(server) = self.servers.get(server_index).cloned() else {
            self.status_message = "请选择有效服务器".to_string();
            return;
        };
        let parent_path = self
            .current_file_state()
            .map(|state| {
                if state.current_path.is_empty() {
                    "/".to_string()
                } else {
                    state.current_path.clone()
                }
            })
            .unwrap_or_else(|| "/".to_string());
        let file_name = local_path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_string();
        let total = std::fs::metadata(&local_path)
            .ok()
            .map(|metadata| metadata.len());
        let (tx, rx) = mpsc::channel();
        if let Some(files) = self.current_files_mut() {
            files.transfer_rx = Some(rx);
            files.state.loading = true;
            files.cache.clear();
            files.transfer_progress = Some(TransferProgressState {
                direction: FileTransferDirection::Upload,
                file_name: file_name.clone(),
                transferred: 0,
                total,
                finished: false,
                failed: false,
                finished_at: None,
            });
        }
        self.status_message = "正在上传".to_string();
        thread::Builder::new()
            .name("remote-file-upload".to_string())
            .spawn(move || {
                let result = remote_files::upload_file(
                    server,
                    parent_path,
                    local_path,
                    Some(tx.clone()),
                );
                let _ = tx.send(FileTransferEvent::Finished(result));
            })
            .ok();
    }

    pub fn download_selected_remote_file(&mut self, local_path: PathBuf) {
        let Some(entry) = self
            .current_file_state()
            .and_then(|state| state.selected_entry.clone())
        else {
            self.status_message = "请先选择文件".to_string();
            return;
        };
        if entry.is_dir {
            self.status_message = "暂不支持下载目录".to_string();
            return;
        }
        let Some(server_index) = self.selected_server else {
            self.status_message = "请先选择服务器".to_string();
            return;
        };
        let Some(server) = self.servers.get(server_index).cloned() else {
            self.status_message = "请选择有效服务器".to_string();
            return;
        };
        let (tx, rx) = mpsc::channel();
        if let Some(files) = self.current_files_mut() {
            files.transfer_rx = Some(rx);
            files.state.loading = true;
            files.cache.clear();
            files.transfer_progress = Some(TransferProgressState {
                direction: FileTransferDirection::Download,
                file_name: entry.name.clone(),
                transferred: 0,
                total: entry.size_bytes,
                finished: false,
                failed: false,
                finished_at: None,
            });
        }
        self.status_message = "正在下载".to_string();
        thread::Builder::new()
            .name("remote-file-download".to_string())
            .spawn(move || {
                let result = remote_files::download_file(
                    server,
                    entry.path,
                    local_path,
                    entry.name,
                    entry.size_bytes,
                    Some(tx.clone()),
                );
                let _ = tx.send(FileTransferEvent::Finished(result));
            })
            .ok();
    }
    pub fn open_parent_directory(&mut self) {
        let current = self
            .current_file_state()
            .map(|state| {
                if state.current_path.is_empty() {
                    "/".to_string()
                } else {
                    state.current_path.clone()
                }
            })
            .unwrap_or_else(|| "/".to_string());
        self.refresh_files(remote_files::parent_path(&current));
    }

    pub fn create_remote_directory(&mut self) {
        let name = self
            .current_file_state()
            .map(|state| state.new_dir_name.trim().to_string())
            .unwrap_or_default();
        if name.is_empty() {
            self.status_message = "状态已更新".to_string();
            return;
        }
        if name.contains('/') || name.contains('\\') {
            self.status_message = "状态已更新".to_string();
            return;
        }
        let Some(server_index) = self.selected_server else {
            self.status_message = "状态已更新".to_string();
            return;
        };
        let Some(server) = self.servers.get(server_index).cloned() else {
            self.status_message = "状态已更新".to_string();
            return;
        };
        let parent_path = self
            .current_file_state()
            .map(|state| {
                if state.current_path.is_empty() {
                    "/".to_string()
                } else {
                    state.current_path.clone()
                }
            })
            .unwrap_or_else(|| "/".to_string());
        let (tx, rx) = mpsc::channel();
        if let Some(files) = self.current_files_mut() {
            files.pending_list = Some(rx);
            files.state.loading = true;
            files.cache.clear();
        }
        self.status_message = "状态已更新".to_string();
        thread::Builder::new()
            .name("remote-file-mkdir".to_string())
            .spawn(move || {
                let _ = tx.send(remote_files::create_directory(server, parent_path, name));
            })
            .ok();
    }

    pub fn delete_remote_entry(&mut self, entry: RemoteFileEntry) {
        let Some(server_index) = self.selected_server else {
            self.status_message = "状态已更新".to_string();
            return;
        };
        let Some(server) = self.servers.get(server_index).cloned() else {
            self.status_message = "状态已更新".to_string();
            return;
        };
        let parent_path = self
            .current_file_state()
            .map(|state| {
                if state.current_path.is_empty() {
                    "/".to_string()
                } else {
                    state.current_path.clone()
                }
            })
            .unwrap_or_else(|| "/".to_string());
        let (tx, rx) = mpsc::channel();
        if let Some(files) = self.current_files_mut() {
            files.pending_list = Some(rx);
            files.state.loading = true;
            files.cache.clear();
        }
        self.status_message = "状态已更新".to_string();
        thread::Builder::new()
            .name("remote-file-delete".to_string())
            .spawn(move || {
                let _ = tx.send(remote_files::delete_path(
                    server,
                    parent_path,
                    entry.path,
                    entry.is_dir,
                ));
            })
            .ok();
    }

    pub fn begin_rename_remote_entry(&mut self, entry: RemoteFileEntry) {
        if let Some(state) = self.current_file_state_mut() {
            state.creating_dir = false;
            state.new_dir_name.clear();
            state.selected_entry = Some(entry.clone());
            state.rename_name = entry.name.clone();
            state.renaming_entry = Some(entry);
        }
    }

    pub fn submit_remote_rename(&mut self) {
        let Some((entry, new_name)) = self.current_file_state().and_then(|state| {
            state
                .renaming_entry
                .clone()
                .map(|entry| (entry, state.rename_name.trim().to_string()))
        }) else {
            return;
        };
        self.rename_remote_entry(entry, new_name);
    }

    pub fn rename_remote_entry(&mut self, entry: RemoteFileEntry, new_name: String) {
        let new_name = new_name.trim().to_string();
        if new_name.is_empty() {
            self.status_message = "状态已更新".to_string();
            return;
        }
        if new_name.contains('/') || new_name.contains('\\') {
            self.status_message = "状态已更新".to_string();
            return;
        }
        let Some(server_index) = self.selected_server else {
            self.status_message = "状态已更新".to_string();
            return;
        };
        let Some(server) = self.servers.get(server_index).cloned() else {
            self.status_message = "状态已更新".to_string();
            return;
        };
        let parent_path = self
            .current_file_state()
            .map(|state| {
                if state.current_path.is_empty() {
                    "/".to_string()
                } else {
                    state.current_path.clone()
                }
            })
            .unwrap_or_else(|| "/".to_string());
        let (tx, rx) = mpsc::channel();
        if let Some(files) = self.current_files_mut() {
            files.pending_list = Some(rx);
            files.state.loading = true;
            files.cache.clear();
        }
        self.status_message = "状态已更新".to_string();
        thread::Builder::new()
            .name("remote-file-rename".to_string())
            .spawn(move || {
                let _ = tx.send(remote_files::rename_path(
                    server,
                    parent_path,
                    entry.path,
                    new_name,
                ));
            })
            .ok();
    }


    pub fn poll_file_manager(&mut self) {
        self.poll_transfer_progress();
        self.poll_file_editor();
        let Some(files) = self.current_files_mut() else {
            return;
        };
        let Some(rx) = &files.pending_list else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(listing)) => {
                apply_listing_to_files(files, listing);
                self.status_message = "目录已刷新".to_string();
            }
            Ok(Err(error)) => {
                files.state.loading = false;
                files.pending_list = None;
                self.status_message = format!("操作失败：{error}");
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => {
                files.state.loading = false;
                files.pending_list = None;
                self.status_message = "目录刷新失败".to_string();
            }
        }
    }

    fn poll_file_editor(&mut self) {
        let Some(files) = self.current_files_mut() else {
            return;
        };
        let Some(rx) = &files.editor.rx else {
            return;
        };
        let result = match rx.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => {
                files.editor.loading = false;
                files.editor.saving = false;
                files.editor.rx = None;
                self.status_message = "文件操作失败".to_string();
                return;
            }
        };
        files.editor.rx = None;
        match result {
            FileEditorResult::Opened(Ok(file)) => {
                files.editor.open = true;
                files.editor.loading = false;
                files.editor.saving = false;
                files.editor.path = file.path;
                files.editor.name = file.name;
                files.editor.content = file.content.clone();
                files.editor.original_content = file.content;
                files.editor.status = "已打开".to_string();
                self.status_message = "文件已打开".to_string();
            }
            FileEditorResult::Opened(Err(error)) => {
                files.editor.loading = false;
                files.editor.saving = false;
                files.editor.open = false;
                self.error_dialog = Some(error.clone());
                self.status_message = format!("操作失败：{error}");
            }
            FileEditorResult::Saved(Ok(())) => {
                files.editor.saving = false;
                files.editor.original_content = files.editor.content.clone();
                files.editor.status = "已保存".to_string();
                self.status_message = "文件已保存".to_string();
            }
            FileEditorResult::Saved(Err(error)) => {
                files.editor.saving = false;
                files.editor.status = "保存失败".to_string();
                self.error_dialog = Some(error.clone());
                self.status_message = format!("操作失败：{error}");
            }
        }
    }

    fn poll_transfer_progress(&mut self) {
        let Some(files) = self.current_files_mut() else {
            return;
        };
        let Some(rx) = &files.transfer_rx else {
            if files
                .transfer_progress
                .as_ref()
                .and_then(|progress| progress.finished_at)
                .is_some_and(|finished_at| finished_at.elapsed() > Duration::from_secs(2))
            {
                files.transfer_progress = None;
            }
            return;
        };
        let mut finished = None;
        while let Ok(event) = rx.try_recv() {
            match event {
                FileTransferEvent::Progress {
                    direction,
                    file_name,
                    transferred,
                    total,
                } => {
                    files.transfer_progress = Some(TransferProgressState {
                        direction,
                        file_name,
                        transferred,
                        total,
                        finished: false,
                        failed: false,
                        finished_at: None,
                    });
                }
                FileTransferEvent::Finished(result) => {
                    finished = Some(result);
                }
            }
        }

        let Some(result) = finished else {
            return;
        };

        files.transfer_rx = None;
        match result {
            Ok(listing) => {
                apply_listing_to_files(files, listing);
                if let Some(progress) = &mut files.transfer_progress {
                    if let Some(total) = progress.total {
                        progress.transferred = total;
                    }
                    progress.finished = true;
                    progress.failed = false;
                    progress.finished_at = Some(Instant::now());
                }
                self.status_message = "SFTP 传输完成".to_string();
            }
            Err(error) => {
                files.state.loading = false;
                if let Some(progress) = &mut files.transfer_progress {
                    progress.finished = true;
                    progress.failed = true;
                    progress.finished_at = Some(Instant::now());
                }
                self.status_message = format!("SFTP 传输失败：{error}");
            }
        }
    }

    pub fn start_tunnel(&mut self) {
        let Some(server_index) = self.selected_server else {
            self.status_message = "请先选择服务器".to_string();
            return;
        };
        let Some(server) = self.servers.get(server_index).cloned() else {
            self.status_message = "请先选择服务器".to_string();
            return;
        };

        let local_port = match self.tunnel_draft.local_port.trim().parse::<u16>() {
            Ok(port) if port > 0 => port,
            _ => {
                self.status_message = "本地端口无效".to_string();
                return;
            }
        };
        let remote_host = self.tunnel_draft.remote_host.trim().to_string();
        if remote_host.is_empty() {
            self.status_message = "远程主机不能为空".to_string();
            return;
        }
        let remote_port = match self.tunnel_draft.remote_port.trim().parse::<u16>() {
            Ok(port) if port > 0 => port,
            _ => {
                self.status_message = "远程端口无效".to_string();
                return;
            }
        };

        self.stop_tunnel();
        let request = TunnelRequest {
            server,
            local_port,
            remote_host: remote_host.clone(),
            remote_port,
        };
        match tunnel::start_local_forward(request) {
            Ok(handle) => {
                self.tunnel_handle = Some(handle);
                self.tunnel_active = true;
                self.status_message =
                    format!("隧道已启动：127.0.0.1:{local_port} -> {remote_host}:{remote_port}");
            }
            Err(error) => {
                self.tunnel_handle = None;
                self.tunnel_active = false;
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
        self.tunnel_handle = None;
        self.tunnel_active = false;
        self.status_message = "隧道已停止".to_string();
    }

    pub fn poll_tunnel_events(&mut self) -> bool {
        let mut event = None;
        if let Some(handle) = &self.tunnel_handle {
            match handle.event_rx.try_recv() {
                Ok(received) => event = Some(received),
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => event = Some(TunnelEvent::Stopped),
            }
        }

        let Some(event) = event else {
            return false;
        };

        match event {
            TunnelEvent::Stopped => {
                self.tunnel_handle = None;
                self.tunnel_active = false;
                self.status_message = "隧道已停止".to_string();
            }
            TunnelEvent::ConnectionFailed(error) => {
                self.status_message = format!("隧道连接失败：{error}");
            }
        }
        true
    }
    pub fn poll_ai_events(&mut self) -> bool {
        let mut finished = None;
        if let Some(rx) = &self.ai_rx {
            if let Ok(result) = rx.try_recv() {
                finished = Some(result);
            }
        }

        let Some(result) = finished else {
            return false;
        };

        self.ai_busy = false;
        self.ai_rx = None;
        match result {
            Ok(suggestion) => {
                self.editable_command = suggestion.command.clone();
                self.pending_suggestion = Some(suggestion);
                self.pending_ai_request.clear();
                self.close_popups();
                self.show_command_dialog = true;
                self.status_message = "状态已更新".to_string();
            }
            Err(error) => {
                self.pending_ai_request.clear();
                let message = if error.contains("AI 未按要求返回命令 JSON")
                    || error.contains("AI 鏈寜瑕佹眰杩斿洖鍛戒护 JSON")
                    || error.contains("AI response did not contain JSON")
                {
                    "AI 没按要求返回可执行命令，请重试一次。".to_string()
                } else {
                    format!("操作失败：{error}")
                };
                self.error_dialog = Some(message.clone());
                self.status_message = message;
            }
        }
        true
    }

    pub fn poll_ai_explanation_events(&mut self) -> bool {
        let mut finished = None;
        if let Some(rx) = &self.ai_explanation_rx {
            if let Ok(result) = rx.try_recv() {
                finished = Some(result);
            }
        }

        let Some(result) = finished else {
            return false;
        };

        self.ai_busy = false;
        self.ai_explanation_rx = None;
        match result {
            Ok(explanation) => {
                self.ai_explanation = Some(sanitize_ai_explanation(explanation));
                self.close_popups();
                self.show_ai_explanation_dialog = false;
                self.status_message = "AI 解释完成".to_string();
            }
            Err(error) => {
                self.error_dialog = Some(format!("AI 解释失败：{error}"));
                self.status_message = format!("AI 解释失败：{error}");
            }
        }
        true
    }

    pub fn cancel_pending_command(&mut self) {
        self.show_command_dialog = false;
        self.pending_suggestion = None;
        self.pending_ai_request.clear();
        self.status_message = "状态已更新".to_string();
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
        self.ai_configured = false;
        self.save_ai_config_without_new_key();
    }

    pub fn fetch_available_models(&mut self) {
        let store = AiStore::new(app_data_dir());
        let config = self.ai_config.clone();
        let api_key = if !self.ai_key_input.trim().is_empty() {
            self.ai_key_input.trim().to_string()
        } else {
            match store.decrypt_config_api_key(&config) {
                Ok(Some(api_key)) if !api_key.trim().is_empty() => api_key,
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
        if self.ai_key_input.trim().is_empty() && self.ai_config.api_key_encrypted.is_none() {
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
        if !self.ai_busy {
            self.active_ai_model = model;
        }
    }


    pub fn refresh_files(&mut self, path: impl Into<String>) {
        let Some(server_index) = self.selected_server else {
            self.status_message = "请先选择服务器".to_string();
            return;
        };
        if server_index >= self.workspaces.len() {
            self.status_message = "请选择有效服务器".to_string();
            return;
        }
        let path = path.into();
        if let Some(cached) = self.workspaces[server_index].files.cache.get(&path).cloned() {
            let files = &mut self.workspaces[server_index].files;
            files.state.current_path = cached.path;
            files.state.entries = cached.entries;
            files.state.selected_entry = None;
            files.state.loading = false;
            if files.state.current_path == "/" {
                files.state.root_entries = files.state.entries.clone();
            }
            return;
        }
        let Some(worker) = self.ensure_sftp_worker_for(server_index) else {
            self.status_message = "请先连接服务器".to_string();
            return;
        };
        let (tx, rx) = mpsc::channel();
        if let Some(files) = self.workspaces.get_mut(server_index).map(|workspace| &mut workspace.files) {
            files.pending_list = Some(rx);
            files.state.loading = true;
        }
        self.status_message = "正在刷新".to_string();
        if worker
            .send(SftpWorkerRequest::List { path, reply: tx })
            .is_err()
        {
            if let Some(files) = self.workspaces.get_mut(server_index).map(|workspace| &mut workspace.files) {
                if let Some(worker) = files.sftp_worker.take() {
                    let _ = worker.send(SftpWorkerRequest::Shutdown);
                }
                files.state.loading = false;
            }
            self.status_message = "SFTP 刷新失败".to_string();
        }
    }

    fn refresh_files_uncached(&mut self, path: impl Into<String>) {
        let path = path.into();
        if let Some(files) = self.current_files_mut() {
            files.cache.remove(&path);
        }
        self.refresh_files(path);
    }

    fn ensure_sftp_worker_for(&mut self, server_index: usize) -> Option<crate::remote_files::SftpWorkerTx> {
        if let Some(worker) = self.workspaces.get(server_index)?.files.sftp_worker.as_ref() {
            return Some(worker.clone());
        }
        let server = self.servers.get(server_index)?.clone();
        let worker = remote_files::start_worker(server);
        self.workspaces.get_mut(server_index)?.files.sftp_worker = Some(worker.clone());
        Some(worker)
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
                self.ai_configured = self.ai_config.api_key_encrypted.is_some();
                if !self.ai_busy {
                    self.active_ai_model = self.ai_config.model.clone();
                }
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
        let api_key = match store.decrypt_config_api_key(&config) {
            Ok(Some(api_key)) if !api_key.trim().is_empty() => api_key,
            Ok(_) => {
                self.ai_configured = false;
                self.close_popups();
                self.error_dialog = Some("请先配置 AI 后再使用中文执行命令。".to_string());
                self.status_message = "请先配置 AI".to_string();
                return;
            }
            Err(error) => {
                self.close_popups();
                self.error_dialog = Some(format!("AI 配置读取失败：{error}"));
                self.status_message = "操作失败".to_string();
                return;
            }
        };

        let request = input.clone();
        let (tx, rx) = mpsc::channel();
        self.ai_rx = Some(rx);
        self.ai_busy = true;
        self.active_ai_model = config.model.clone();
        self.pending_ai_request = input;
        self.status_message = "正在生成命令".to_string();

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
                Err(error) => Err(format!("AI 运行时失败：{error}")),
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
                .map(|workspace| workspace.files.state.current_path.clone()),
            &terminal_visible_output,
        )
    }

    pub fn start_ai_explanation(&mut self, selected_text: String) {
        let selected_text = selected_text.trim().to_string();
        if selected_text.is_empty() {
            self.status_message = "请先选择要解释的终端文本".to_string();
            return;
        }
        if self.ai_busy {
            self.status_message = "AI 正在处理".to_string();
            return;
        }
        let store = AiStore::new(app_data_dir());
        let config = self.ai_config.clone();
        let api_key = match store.decrypt_config_api_key(&config) {
            Ok(Some(api_key)) if !api_key.trim().is_empty() => api_key,
            Ok(_) => {
                self.ai_configured = false;
                self.close_popups();
                self.error_dialog = Some("请先配置 AI 后再解释终端内容。".to_string());
                self.status_message = "请先配置 AI".to_string();
                return;
            }
            Err(error) => {
                self.close_popups();
                self.error_dialog = Some(format!("AI 配置读取失败：{error}"));
                self.status_message = "AI 配置读取失败".to_string();
                return;
            }
        };

        let (tx, rx) = mpsc::channel();
        self.ai_explanation_rx = Some(rx);
        self.ai_busy = true;
        self.pending_ai_request.clear();
        self.pending_suggestion = None;
        self.show_command_dialog = false;
        self.active_ai_model = config.model.clone();
        self.ai_explanation = None;
        self.show_ai_explanation_dialog = false;
        self.status_message = "AI 正在解释选中文本".to_string();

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
                        Err("AI 未返回解释内容".to_string())
                    }
                }),
                Err(error) => Err(format!("AI 运行时失败：{error}")),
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
                .map(|encrypted| store.unprotect_secret(encrypted).map_err(|error| error.to_string()))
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
        let text = "这是错误日志，服务启动失败。\n建议：检查端口是否被占用。\n建议下一步执行很多命令";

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
