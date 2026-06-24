use russh::client;
use russh::keys::ssh_key;
use russh::{ChannelMsg, Disconnect};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, Instant};

pub enum SshEvent {
    Output(String),
    Disconnected(String),
    Connected,
    Status(String),
}

pub enum SshInput {
    Data(String),
    Resize { cols: u16, rows: u16 },
}

pub struct SshSession {
    input_tx: Option<mpsc::Sender<SshInput>>,
    shutdown_tx: Option<mpsc::Sender<()>>,
    pub event_rx: Option<mpsc::Receiver<SshEvent>>,
}

struct NativeClient;

struct RusshSessionParams {
    host: String,
    port: u16,
    username: String,
    password: String,
    cols: u16,
    rows: u16,
}

impl client::Handler for NativeClient {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        _server_public_key: &ssh_key::PublicKey,
    ) -> Result<bool, Self::Error> {
        Ok(true)
    }
}

impl SshSession {
    pub fn connect(
        host: &str,
        port: u16,
        username: &str,
        password: &str,
        cols: u16,
        rows: u16,
    ) -> Result<(Self, mpsc::Sender<SshInput>), String> {
        let (event_tx, event_rx) = mpsc::channel();
        let (input_tx, input_rx) = mpsc::channel::<SshInput>();
        let (shutdown_tx, shutdown_rx) = mpsc::channel::<()>();

        let host = host.to_string();
        let username = username.to_string();
        let password = password.to_string();
        let runtime_input_tx = input_tx.clone();

        thread::Builder::new()
            .name("native-russh-session".to_string())
            .spawn(move || {
                let result = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .map_err(|error| format!("SSH runtime create failed: {error}"))
                    .and_then(|runtime| {
                        runtime.block_on(run_russh_session(
                            RusshSessionParams {
                                host,
                                port,
                                username,
                                password,
                                cols,
                                rows,
                            },
                            input_rx,
                            shutdown_rx,
                            event_tx.clone(),
                        ))
                    });

                if let Err(error) = result {
                    let _ = event_tx.send(SshEvent::Disconnected(error));
                }
            })
            .map_err(|error| format!("SSH thread create failed: {error}"))?;

        Ok((
            Self {
                input_tx: Some(runtime_input_tx),
                shutdown_tx: Some(shutdown_tx),
                event_rx: Some(event_rx),
            },
            input_tx,
        ))
    }
}

async fn run_russh_session(
    params: RusshSessionParams,
    input_rx: mpsc::Receiver<SshInput>,
    shutdown_rx: mpsc::Receiver<()>,
    event_tx: mpsc::Sender<SshEvent>,
) -> Result<(), String> {
    let config = client::Config {
        inactivity_timeout: Some(Duration::from_secs(30)),
        keepalive_interval: Some(Duration::from_secs(15)),
        keepalive_max: 3,
        ..Default::default()
    };
    let started_at = Instant::now();
    let _ = event_tx.send(SshEvent::Status("SSH 正在建立连接".to_string()));
    let mut session = client::connect(
        Arc::new(config),
        (params.host.as_str(), params.port),
        NativeClient,
    )
    .await
    .map_err(|error| format!("SSH connect failed: {error}"))?;
    let connected_at = Instant::now();
    let _ = event_tx.send(SshEvent::Status(format!(
        "SSH 已连接，正在认证（{:.1}s）",
        connected_at.duration_since(started_at).as_secs_f32()
    )));

    let auth = session
        .authenticate_password(params.username, params.password)
        .await
        .map_err(|error| format!("SSH authentication failed: {error}"))?;
    if !auth.success() {
        return Err("SSH authentication failed: invalid username or password".to_string());
    }
    let authenticated_at = Instant::now();
    let _ = event_tx.send(SshEvent::Status(format!(
        "SSH 已认证，正在打开终端（{:.1}s）",
        authenticated_at.duration_since(started_at).as_secs_f32()
    )));

    let mut channel = session
        .channel_open_session()
        .await
        .map_err(|error| format!("SSH session channel create failed: {error}"))?;
    channel
        .request_pty(
            true,
            "xterm-256color",
            params.cols as u32,
            params.rows as u32,
            0,
            0,
            &[],
        )
        .await
        .map_err(|error| format!("PTY request failed: {error}"))?;
    channel
        .request_shell(true)
        .await
        .map_err(|error| format!("Shell start failed: {error}"))?;

    let shell_at = Instant::now();
    let _ = event_tx.send(SshEvent::Status(format!(
        "SSH Shell 已启动（{:.1}s）",
        shell_at.duration_since(started_at).as_secs_f32()
    )));
    let _ = event_tx.send(SshEvent::Connected);

    loop {
        while let Ok(input) = input_rx.try_recv() {
            match input {
                SshInput::Data(text) => {
                    channel
                        .data(text.as_bytes())
                        .await
                        .map_err(|error| format!("SSH write failed: {error}"))?;
                }
                SshInput::Resize { cols, rows } => {
                    channel
                        .window_change(cols as u32, rows as u32, 0, 0)
                        .await
                        .map_err(|error| format!("PTY resize failed: {error}"))?;
                }
            }
        }

        if shutdown_rx.try_recv().is_ok() {
            let _ = channel.close().await;
            let _ = session
                .disconnect(Disconnect::ByApplication, "", "English")
                .await;
            let _ = event_tx.send(SshEvent::Disconnected("Disconnected".to_string()));
            break;
        }

        tokio::select! {
            maybe_msg = channel.wait() => {
                let Some(msg) = maybe_msg else {
                    let _ = event_tx.send(SshEvent::Disconnected("SSH session ended".to_string()));
                    break;
                };
                match msg {
                    ChannelMsg::Data { data } | ChannelMsg::ExtendedData { data, .. } => {
                        let text = String::from_utf8_lossy(&data).to_string();
                        let _ = event_tx.send(SshEvent::Output(text));
                    }
                    ChannelMsg::Eof | ChannelMsg::Close => {
                        let _ = event_tx.send(SshEvent::Disconnected("SSH session ended".to_string()));
                        break;
                    }
                    ChannelMsg::ExitStatus { exit_status } => {
                        let _ = event_tx.send(SshEvent::Disconnected(format!(
                            "SSH session ended with exit status {exit_status}"
                        )));
                        break;
                    }
                    _ => {}
                }
            }
            _ = tokio::time::sleep(Duration::from_millis(12)) => {}
        }
    }

    Ok(())
}

impl Drop for SshSession {
    fn drop(&mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }
        self.input_tx = None;
    }
}
