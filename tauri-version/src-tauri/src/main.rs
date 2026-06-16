#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use ai_operations_assistant::{
    build_deepseek_terminal_agent_request, build_deepseek_terminal_explain_request,
    parse_deepseek_command_suggestion_response, parse_deepseek_terminal_explain_response,
    server_metrics_collection_command, AiCommandSuggestionView, AiSuggestionHistoryInput,
    LocalOperationsMemory, ServerMetrics,
    RecentConnectionInput, TerminalAgentContext,
};
use ai_settings_store::{
    load_ai_provider_settings, load_local_operations_memory, protect_secret,
    save_ai_provider_settings, save_local_operations_memory, unprotect_secret,
};
use deepseek_client::send_deepseek_request;
use terminal_session::{RemoteDirectoryListing, TerminalConnectConfig, TerminalSessionManager};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tauri::State;

mod ai_settings_store;
mod deepseek_client;
mod terminal_session;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct AiSettingsView {
    base_url: String,
    anthropic_base_url: String,
    model: String,
    configured: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SaveAiSettingsRequest {
    api_key: String,
    model: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RecordAiSuggestionRequest {
    user_request: String,
    command: String,
    explanation: String,
    risk_level: String,
    outcome: String,
    connection_target: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SaveServerProfileRequest {
    name: String,
    host: String,
    port: u16,
    username: String,
    password: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DeleteServerProfileRequest {
    host: String,
    port: u16,
    username: String,
    index: Option<usize>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RemoteDirectoryListRequest {
    path: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LocalDirectoryListRequest {
    path: String,
}

#[tauri::command]
async fn terminal_connect(
    app: tauri::AppHandle,
    state: State<'_, Arc<TerminalSessionManager>>,
    config: TerminalConnectConfig,
) -> Result<u64, String> {
    let manager = Arc::clone(state.inner());
    tauri::async_runtime::spawn_blocking(move || {
        let recent_connection = RecentConnectionInput {
            name: String::new(),
            host: config.host.clone(),
            port: config.port,
            username: config.username.clone(),
            password: config.password.clone(),
            protected_password: protect_optional_secret(&config.password)?,
            key_path: config.key_path.clone(),
            proxy_jump: config.proxy_jump.clone(),
            connected_at: current_timestamp(),
        };
        let session_id = manager.connect(app, config)?;
        let mut memory = load_local_operations_memory().unwrap_or_default();
        memory.record_recent_connection(recent_connection);
        save_local_operations_memory(&memory)?;
        Ok(session_id)
    })
    .await
    .map_err(|error| format!("连接任务失败: {error}"))?
}

#[tauri::command]
fn terminal_write(
    state: State<'_, Arc<TerminalSessionManager>>,
    data: String,
) -> Result<(), String> {
    state.write(data)
}

#[tauri::command]
fn terminal_resize(
    state: State<'_, Arc<TerminalSessionManager>>,
    cols: u16,
    rows: u16,
) -> Result<(), String> {
    state.resize(cols, rows)
}

#[tauri::command]
fn terminal_disconnect(state: State<'_, Arc<TerminalSessionManager>>) -> Result<(), String> {
    state.disconnect()
}

#[tauri::command]
async fn remote_directory_list(
    state: State<'_, Arc<TerminalSessionManager>>,
    request: RemoteDirectoryListRequest,
) -> Result<RemoteDirectoryListing, String> {
    let manager = Arc::clone(state.inner());
    tauri::async_runtime::spawn_blocking(move || manager.list_directory(request.path))
        .await
        .map_err(|error| format!("读取远程目录任务失败: {error}"))?
}

#[tauri::command]
fn local_directory_list(request: LocalDirectoryListRequest) -> Result<RemoteDirectoryListing, String> {
    let requested = if request.path.trim().is_empty() {
        default_local_directory_path()
    } else {
        request.path.trim().to_string()
    };
    if requested == "windows://home" {
        return Ok(RemoteDirectoryListing {
            path: requested,
            entries: windows_home_entries(),
        });
    }
    let path = PathBuf::from(&requested);
    let entries = fs::read_dir(&path)
        .map_err(|error| format!("读取本地目录失败: {error}"))?
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let metadata = entry.metadata().ok()?;
            let file_type = entry.file_type().ok()?;
            let name = entry.file_name().to_string_lossy().to_string();
            let kind = if file_type.is_dir() {
                "dir"
            } else if file_type.is_symlink() {
                "link"
            } else {
                "file"
            };
            let modified_at = metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|duration| duration.as_secs().to_string())
                .unwrap_or_default();
            Some(terminal_session::RemoteDirectoryEntry {
                name,
                kind: kind.to_string(),
                size: metadata.len(),
                modified_at,
                path: Some(entry.path().to_string_lossy().to_string()),
            })
        })
        .collect();

    Ok(RemoteDirectoryListing {
        path: path.to_string_lossy().to_string(),
        entries,
    })
}

fn default_local_directory_path() -> String {
    if cfg!(windows) {
        "windows://home".to_string()
    } else {
        ".".to_string()
    }
}

fn windows_home_entries() -> Vec<terminal_session::RemoteDirectoryEntry> {
    let mut entries = Vec::new();
    if let Ok(user_profile) = std::env::var("USERPROFILE") {
        for (name, path) in [
            ("桌面", "Desktop"),
            ("下载", "Downloads"),
            ("文档", "Documents"),
            ("图片", "Pictures"),
            ("视频", "Videos"),
            ("音乐", "Music"),
        ] {
            let full_path = PathBuf::from(&user_profile).join(path);
            if full_path.exists() {
                entries.push(local_shortcut_entry(name, full_path));
            }
        }
        entries.push(local_shortcut_entry("用户目录", PathBuf::from(user_profile)));
    }

    for drive in b'A'..=b'Z' {
        let root = format!("{}:\\", drive as char);
        if PathBuf::from(&root).exists() {
            entries.push(local_shortcut_entry(&format!("{} 盘", drive as char), PathBuf::from(root)));
        }
    }

    entries
}

fn local_shortcut_entry(
    name: &str,
    path: PathBuf,
) -> terminal_session::RemoteDirectoryEntry {
    terminal_session::RemoteDirectoryEntry {
        name: name.to_string(),
        kind: "dir".to_string(),
        size: 0,
        modified_at: String::new(),
        path: Some(path.to_string_lossy().to_string()),
    }
}

#[tauri::command]
async fn server_metrics_current(
    state: State<'_, Arc<TerminalSessionManager>>,
) -> Result<ServerMetrics, String> {
    let manager = Arc::clone(state.inner());
    tauri::async_runtime::spawn_blocking(move || {
        let output =
            manager.run_capture_command(server_metrics_collection_command(), Duration::from_secs(15))?;
        ServerMetrics::parse(&output)
    })
    .await
    .map_err(|error| format!("读取服务器状态任务失败: {error}"))?
}

#[tauri::command]
async fn terminal_explain(output: String) -> Result<String, String> {
    let mut settings = load_ai_provider_settings().unwrap_or_default();
    settings.enforce_defaults();
    let Some(protected_api_key) = settings.protected_api_key.clone() else {
        return Err("请先在左侧填写并保存 DeepSeek API Key。".to_string());
    };
    let api_key = unprotect_secret(&protected_api_key)?;
    let request = build_deepseek_terminal_explain_request(&settings, &api_key, &output)?;
    let text = send_deepseek_request(request).await?;
    parse_deepseek_terminal_explain_response(&text)
}

#[tauri::command]
async fn terminal_command_suggestion(
    user_request: String,
    output: String,
) -> Result<AiCommandSuggestionView, String> {
    let mut settings = load_ai_provider_settings().unwrap_or_default();
    settings.enforce_defaults();
    let Some(protected_api_key) = settings.protected_api_key.clone() else {
        return Err("Please configure the DeepSeek API Key first.".to_string());
    };
    let api_key = unprotect_secret(&protected_api_key)?;
    let context = TerminalAgentContext {
        conversation_id: String::new(),
        history_info_summary: String::new(),
        recent_terminal_output: output,
    };
    let request =
        build_deepseek_terminal_agent_request(&settings, &api_key, &user_request, &context)?;
    let text = send_deepseek_request(request).await?;
    parse_deepseek_command_suggestion_response(&text)
}

#[tauri::command]
fn ai_settings_load() -> AiSettingsView {
    let mut settings = load_ai_provider_settings().unwrap_or_default();
    settings.enforce_defaults();
    let configured = settings.is_configured();
    AiSettingsView {
        base_url: settings.base_url,
        anthropic_base_url: settings.anthropic_base_url,
        model: settings.model,
        configured,
    }
}

#[tauri::command]
fn ai_settings_save(request: SaveAiSettingsRequest) -> Result<AiSettingsView, String> {
    let mut settings = load_ai_provider_settings().unwrap_or_default();
    settings.model = request.model;
    settings.enforce_defaults();
    settings.protected_api_key = if request.api_key.trim().is_empty() {
        None
    } else {
        Some(protect_secret(request.api_key.trim())?)
    };

    save_ai_provider_settings(&settings)?;
    let configured = settings.is_configured();

    Ok(AiSettingsView {
        base_url: settings.base_url,
        anthropic_base_url: settings.anthropic_base_url,
        model: settings.model,
        configured,
    })
}

#[tauri::command]
fn local_operations_memory_load() -> LocalOperationsMemory {
    let mut memory = load_local_operations_memory().unwrap_or_default();
    hydrate_recent_connection_passwords(&mut memory);
    memory
}

#[tauri::command]
fn server_profile_save(request: SaveServerProfileRequest) -> Result<LocalOperationsMemory, String> {
    let host = request.host.trim();
    let username = request.username.trim();
    if host.is_empty() {
        return Err("主机不能为空".to_string());
    }
    if username.is_empty() {
        return Err("用户不能为空".to_string());
    }

    let mut memory = load_local_operations_memory().unwrap_or_default();
    let port = if request.port == 0 { 22 } else { request.port };
    let protected_password = match protect_optional_secret(&request.password)? {
        Some(protected) => Some(protected),
        None => memory
            .recent_connections
            .iter()
            .find(|connection| {
                connection.host == host
                    && connection.port == port
                    && connection.username == username
            })
            .and_then(|connection| connection.protected_password.clone()),
    };
    memory.record_recent_connection(RecentConnectionInput {
        name: request.name.trim().to_string(),
        host: host.to_string(),
        port,
        username: username.to_string(),
        password: request.password,
        protected_password,
        key_path: String::new(),
        proxy_jump: String::new(),
        connected_at: current_timestamp(),
    });
    save_local_operations_memory(&memory)?;
    hydrate_recent_connection_passwords(&mut memory);
    Ok(memory)
}

#[tauri::command]
fn server_profile_delete(
    request: DeleteServerProfileRequest,
) -> Result<LocalOperationsMemory, String> {
    let host = request.host.trim();
    let username = request.username.trim();
    let mut memory = load_local_operations_memory().unwrap_or_default();
    let port = if request.port == 0 { 22 } else { request.port };
    let removed_by_target = !host.is_empty()
        && !username.is_empty()
        && memory.remove_recent_connection(host, port, username);
    let removed = removed_by_target
        || request
            .index
            .is_some_and(|index| memory.remove_recent_connection_at(index));
    if !removed {
        return Err("未找到要删除的服务器".to_string());
    }
    save_local_operations_memory(&memory)?;
    Ok(memory)
}

#[tauri::command]
fn ai_suggestion_history_record(request: RecordAiSuggestionRequest) -> Result<LocalOperationsMemory, String> {
    let mut memory = load_local_operations_memory().unwrap_or_default();
    memory.record_ai_suggestion(AiSuggestionHistoryInput {
        user_request: request.user_request,
        command: request.command,
        explanation: request.explanation,
        risk_level: request.risk_level,
        outcome: request.outcome,
        connection_target: request.connection_target,
        created_at: current_timestamp(),
        terminal_output: String::new(),
        api_key: String::new(),
    });
    save_local_operations_memory(&memory)?;
    Ok(memory)
}

fn current_timestamp() -> String {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs().to_string())
        .unwrap_or_else(|_| "0".to_string())
}

fn protect_optional_secret(secret: &str) -> Result<Option<String>, String> {
    let trimmed = secret.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    protect_secret(trimmed).map(Some)
}

fn hydrate_recent_connection_passwords(memory: &mut LocalOperationsMemory) {
    for connection in &mut memory.recent_connections {
        let Some(protected_password) = connection.protected_password.as_deref() else {
            continue;
        };
        if let Ok(password) = unprotect_secret(protected_password) {
            connection.password = password;
        }
    }
}

fn main() {
    tauri::Builder::default()
        .manage(Arc::new(TerminalSessionManager::default()))
        .invoke_handler(tauri::generate_handler![
            terminal_connect,
            terminal_write,
            terminal_resize,
            terminal_disconnect,
            remote_directory_list,
            local_directory_list,
            server_metrics_current,
            terminal_explain,
            terminal_command_suggestion,
            ai_settings_load,
            ai_settings_save,
            local_operations_memory_load,
            server_profile_save,
            server_profile_delete,
            ai_suggestion_history_record
        ])
        .run(tauri::generate_context!())
        .expect("failed to run tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_directory_entries_include_real_navigation_paths() {
        let listing = local_directory_list(LocalDirectoryListRequest {
            path: ".".to_string(),
        })
        .expect("local directory should load");

        assert!(
            listing.entries.iter().all(|entry| entry.path.is_some()),
            "local file manager entries need explicit paths for Windows navigation"
        );
    }
}
