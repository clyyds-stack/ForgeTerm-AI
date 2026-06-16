use ai_operations_assistant::terminal_output_contains_password_prompt;
use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::Emitter;

#[derive(Default)]
pub struct TerminalSessionManager {
    session_id: Mutex<u64>,
    current_config: Mutex<Option<TerminalConnectConfig>>,
    writer: Mutex<Option<Box<dyn Write + Send>>>,
    child: Mutex<Option<Box<dyn Child + Send + Sync>>>,
    master: Mutex<Option<Box<dyn MasterPty + Send>>>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalConnectConfig {
    pub(crate) host: String,
    pub(crate) port: u16,
    pub(crate) username: String,
    pub(crate) password: String,
    pub(crate) key_path: String,
    pub(crate) proxy_jump: String,
    pub(crate) cols: u16,
    pub(crate) rows: u16,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct TerminalOutputEvent {
    session_id: u64,
    data: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct TerminalEndedEvent {
    session_id: u64,
    message: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteDirectoryEntry {
    pub name: String,
    pub kind: String,
    pub size: u64,
    pub modified_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteDirectoryListing {
    pub path: String,
    pub entries: Vec<RemoteDirectoryEntry>,
}

impl TerminalSessionManager {
    pub fn connect(
        self: &Arc<Self>,
        app: tauri::AppHandle,
        config: TerminalConnectConfig,
    ) -> Result<u64, String> {
        let session_id = {
            let mut guard = self
                .session_id
                .lock()
                .map_err(|_| "session lock poisoned")?;
            *guard = guard.saturating_add(1);
            *guard
        };

        self.clear_existing_session();
        *self
            .current_config
            .lock()
            .map_err(|_| "config lock poisoned")? = Some(config.clone());

        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows: config.rows.max(10),
                cols: config.cols.max(40),
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|error| format!("无法创建 PTY: {error}"))?;

        let mut command = CommandBuilder::new("ssh");
        command.args([
            "-tt",
            "-p",
            &config.port.to_string(),
            "-o",
            "StrictHostKeyChecking=accept-new",
            "-o",
            "ConnectTimeout=8",
        ]);

        if !config.password.is_empty() {
            command.args([
                "-o",
                "BatchMode=no",
                "-o",
                "NumberOfPasswordPrompts=1",
                "-o",
                "PreferredAuthentications=password",
                "-o",
                "PubkeyAuthentication=no",
            ]);
        } else if !config.key_path.trim().is_empty() {
            command.args(["-i", config.key_path.trim()]);
        }

        if !config.proxy_jump.trim().is_empty() {
            command.args(["-J", config.proxy_jump.trim()]);
        }
        command.arg(format!("{}@{}", config.username, config.host));

        let child = pair
            .slave
            .spawn_command(command)
            .map_err(|error| format!("无法启动 ssh: {error}"))?;
        drop(pair.slave);

        let mut reader = pair
            .master
            .try_clone_reader()
            .map_err(|error| format!("无法读取 PTY: {error}"))?;
        let writer = pair
            .master
            .take_writer()
            .map_err(|error| format!("无法写入 PTY: {error}"))?;

        *self.writer.lock().map_err(|_| "writer lock poisoned")? = Some(writer);
        *self.child.lock().map_err(|_| "child lock poisoned")? = Some(child);
        *self.master.lock().map_err(|_| "master lock poisoned")? = Some(pair.master);

        let password = config.password;
        let session = Arc::clone(self);
        std::thread::spawn(move || {
            let mut buffer = [0_u8; 8192];
            let mut password_sent = false;
            loop {
                match reader.read(&mut buffer) {
                    Ok(0) => break,
                    Ok(size) => {
                        let text = String::from_utf8_lossy(&buffer[..size]).to_string();
                        if !password.is_empty()
                            && !password_sent
                            && terminal_output_contains_password_prompt(&text)
                        {
                            password_sent = true;
                            if let Ok(mut guard) = session.writer.lock() {
                                if let Some(writer) = guard.as_mut() {
                                    let _ = writer.write_all(format!("{password}\r").as_bytes());
                                    let _ = writer.flush();
                                }
                            }
                        }
                        let _ = app.emit(
                            "terminal-output",
                            TerminalOutputEvent {
                                session_id,
                                data: text,
                            },
                        );
                    }
                    Err(error) => {
                        let _ = app.emit(
                            "terminal-ended",
                            TerminalEndedEvent {
                                session_id,
                                message: format!("读取失败: {error}"),
                            },
                        );
                        break;
                    }
                }
            }
            let _ = app.emit(
                "terminal-ended",
                TerminalEndedEvent {
                    session_id,
                    message: "SSH 会话结束".to_string(),
                },
            );
        });

        Ok(session_id)
    }

    pub fn write(&self, data: String) -> Result<(), String> {
        let mut guard = self.writer.lock().map_err(|_| "writer lock poisoned")?;
        let Some(writer) = guard.as_mut() else {
            return Err("终端未连接".to_string());
        };
        writer
            .write_all(data.as_bytes())
            .map_err(|error| format!("写入失败: {error}"))?;
        writer.flush().map_err(|error| format!("刷新失败: {error}"))?;
        Ok(())
    }

    pub fn resize(&self, cols: u16, rows: u16) -> Result<(), String> {
        let mut guard = self.master.lock().map_err(|_| "master lock poisoned")?;
        let Some(master) = guard.as_mut() else {
            return Ok(());
        };
        master
            .resize(PtySize {
                rows: rows.max(10),
                cols: cols.max(40),
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|error| format!("调整终端大小失败: {error}"))
    }

    pub fn disconnect(&self) -> Result<(), String> {
        self.clear_existing_session();
        if let Ok(mut config) = self.current_config.lock() {
            *config = None;
        }
        Ok(())
    }

    pub fn list_directory(&self, path: String) -> Result<RemoteDirectoryListing, String> {
        let config = self
            .current_config
            .lock()
            .map_err(|_| "config lock poisoned")?
            .clone()
            .ok_or_else(|| "请先连接服务器".to_string())?;
        let path = normalize_remote_path(&path);
        let command = format!(
            "dir={}; cd -- \"$dir\" && for f in .* *; do [ \"$f\" = \".\" ] || [ \"$f\" = \"..\" ] && continue; [ -e \"$f\" ] || continue; if [ -d \"$f\" ]; then k=dir; elif [ -L \"$f\" ]; then k=link; else k=file; fi; s=$(stat -c %s -- \"$f\" 2>/dev/null || echo 0); m=$(stat -c %y -- \"$f\" 2>/dev/null | cut -d. -f1); printf '%s\\t%s\\t%s\\t%s\\n' \"$k\" \"$s\" \"$m\" \"$f\"; done",
            shell_quote(&path)
        );
        let output = run_ssh_capture(&config, &command, Duration::from_secs(12))?;
        Ok(RemoteDirectoryListing {
            path,
            entries: parse_directory_entries(&output),
        })
    }

    pub fn run_capture_command(&self, command: &str, timeout: Duration) -> Result<String, String> {
        let config = self
            .current_config
            .lock()
            .map_err(|_| "config lock poisoned")?
            .clone()
            .ok_or_else(|| "请先连接服务器".to_string())?;
        run_ssh_capture(&config, command, timeout)
    }

    fn clear_existing_session(&self) {
        if let Ok(mut writer) = self.writer.lock() {
            if let Some(writer) = writer.as_mut() {
                let _ = writer.write_all(b"exit\r");
                let _ = writer.flush();
            }
            *writer = None;
        }
        if let Ok(mut child) = self.child.lock() {
            if let Some(child) = child.as_mut() {
                let _ = child.kill();
            }
            *child = None;
        }
        if let Ok(mut master) = self.master.lock() {
            *master = None;
        }
    }
}

fn normalize_remote_path(path: &str) -> String {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        ".".to_string()
    } else {
        trimmed.to_string()
    }
}

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

fn remote_shell_command(command: &str) -> String {
    format!("sh -lc {}", shell_quote(command))
}

fn run_ssh_capture(
    config: &TerminalConnectConfig,
    remote_command: &str,
    timeout: Duration,
) -> Result<String, String> {
    let pty_system = native_pty_system();
    let pair = pty_system
        .openpty(PtySize {
            rows: 24,
            cols: 120,
            pixel_width: 0,
            pixel_height: 0,
        })
        .map_err(|error| format!("无法创建文件管理 PTY: {error}"))?;

    let mut command = CommandBuilder::new("ssh");
    command.args([
        "-p",
        &config.port.to_string(),
        "-o",
        "StrictHostKeyChecking=accept-new",
        "-o",
        "ConnectTimeout=8",
    ]);

    if !config.password.is_empty() {
        command.args([
            "-o",
            "BatchMode=no",
            "-o",
            "NumberOfPasswordPrompts=1",
            "-o",
            "PreferredAuthentications=password",
            "-o",
            "PubkeyAuthentication=no",
        ]);
    } else if !config.key_path.trim().is_empty() {
        command.args(["-i", config.key_path.trim()]);
    }

    if !config.proxy_jump.trim().is_empty() {
        command.args(["-J", config.proxy_jump.trim()]);
    }

    command.arg(format!("{}@{}", config.username, config.host));
    command.arg(remote_shell_command(remote_command));

    let mut child = pair
        .slave
        .spawn_command(command)
        .map_err(|error| format!("无法启动远程文件列表命令: {error}"))?;
    drop(pair.slave);

    let mut reader = pair
        .master
        .try_clone_reader()
        .map_err(|error| format!("无法读取文件列表输出: {error}"))?;
    let mut writer = pair
        .master
        .take_writer()
        .map_err(|error| format!("无法写入文件列表 PTY: {error}"))?;
    let (output_tx, output_rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut buffer = [0_u8; 4096];
        loop {
            match reader.read(&mut buffer) {
                Ok(0) => {
                    let _ = output_tx.send(Ok(None));
                    break;
                }
                Ok(size) => {
                    let text = String::from_utf8_lossy(&buffer[..size]).to_string();
                    if output_tx.send(Ok(Some(text))).is_err() {
                        break;
                    }
                }
                Err(error) => {
                    let _ = output_tx.send(Err(error.to_string()));
                    break;
                }
            }
        }
    });

    let start = Instant::now();
    let mut child_exited_at: Option<Instant> = None;
    let mut password_sent = false;
    let mut output = String::new();
    loop {
        if start.elapsed() > timeout {
            let _ = child.kill();
            return Err("读取远程目录超时".to_string());
        }
        if child_exited_at.is_some_and(|exited_at| exited_at.elapsed() > Duration::from_millis(500))
        {
            break;
        }

        match output_rx.recv_timeout(Duration::from_millis(50)) {
            Ok(Ok(Some(text))) => {
                if !config.password.is_empty()
                    && !password_sent
                    && terminal_output_contains_password_prompt(&text)
                {
                    password_sent = true;
                    let _ = writer.write_all(format!("{}\r", config.password).as_bytes());
                    let _ = writer.flush();
                }
                output.push_str(&text);
                note_child_exit(&mut child, &mut child_exited_at)?;
            }
            Ok(Ok(None)) => break,
            Ok(Err(error)) => return Err(format!("读取远程目录失败: {error}")),
            Err(mpsc::RecvTimeoutError::Timeout) => {
                note_child_exit(&mut child, &mut child_exited_at)?;
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }

    let _ = child.wait();
    Ok(output)
}

fn note_child_exit(
    child: &mut Box<dyn Child + Send + Sync>,
    child_exited_at: &mut Option<Instant>,
) -> Result<(), String> {
    if child_exited_at.is_none() && child.try_wait().map_err(|error| error.to_string())?.is_some()
    {
        *child_exited_at = Some(Instant::now());
    }
    Ok(())
}

fn parse_directory_entries(output: &str) -> Vec<RemoteDirectoryEntry> {
    let mut entries = Vec::new();
    for line in output.lines() {
        let mut parts = line.splitn(4, '\t');
        let Some(kind) = parts.next() else { continue };
        let Some(size) = parts.next() else { continue };
        let Some(modified_at) = parts.next() else {
            continue;
        };
        let Some(name) = parts.next() else { continue };
        if name.trim().is_empty() {
            continue;
        }
        entries.push(RemoteDirectoryEntry {
            name: name.to_string(),
            kind: kind.to_string(),
            size: size.parse().unwrap_or(0),
            modified_at: modified_at.to_string(),
            path: None,
        });
    }
    entries.sort_by(|left, right| {
        let left_dir = left.kind == "dir";
        let right_dir = right.kind == "dir";
        right_dir
            .cmp(&left_dir)
            .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
    });
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_shell_command_wraps_complex_commands_for_ssh() {
        let command = "dir='/'; cd \"$dir\" && printf '%s\\t%s\\n' \"dir\" \"bin\"";
        let wrapped = remote_shell_command(command);

        assert!(wrapped.starts_with("sh -lc '"));
        assert!(wrapped.contains("cd \"$dir\""));
        assert!(wrapped.contains("printf "));
        assert!(wrapped.contains("\\''/"));
    }

    #[test]
    fn parse_directory_entries_ignores_shell_noise_and_keeps_files() {
        let entries = parse_directory_entries(
            "Welcome to Ubuntu\r\n\
dir\t4096\t2026-06-16 20:00:00\tetc\r\n\
file\t7\t2026-06-16 20:01:00\tissue\r\n",
        );

        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].name, "etc");
        assert_eq!(entries[0].kind, "dir");
        assert_eq!(entries[1].name, "issue");
        assert_eq!(entries[1].kind, "file");
    }
}
