use ai_operations_assistant::terminal_output_contains_password_prompt;
use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};
use tauri::Emitter;

#[derive(Default)]
pub struct TerminalSessionManager {
    session_id: Mutex<u64>,
    writer: Mutex<Option<Box<dyn Write + Send>>>,
    child: Mutex<Option<Box<dyn Child + Send + Sync>>>,
    master: Mutex<Option<Box<dyn MasterPty + Send>>>,
}

#[derive(Debug, Deserialize)]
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
        Ok(())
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
