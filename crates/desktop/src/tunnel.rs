use std::net::SocketAddr;
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::Duration;

use russh::client;
use russh::keys::ssh_key;
use russh::{ChannelMsg, Disconnect};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use crate::backend::ServerProfile;

pub struct TunnelRequest {
    pub server: ServerProfile,
    pub local_port: u16,
    pub remote_host: String,
    pub remote_port: u16,
}

pub enum TunnelEvent {
    Stopped,
    ConnectionOpened,
    ConnectionClosed,
    ConnectionFailed(String),
}

pub struct TunnelHandle {
    shutdown_tx: Option<mpsc::Sender<()>>,
    pub event_rx: mpsc::Receiver<TunnelEvent>,
}

impl TunnelHandle {
    fn new(shutdown_tx: mpsc::Sender<()>, event_rx: mpsc::Receiver<TunnelEvent>) -> Self {
        Self {
            shutdown_tx: Some(shutdown_tx),
            event_rx,
        }
    }
}

impl Drop for TunnelHandle {
    fn drop(&mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }
    }
}

struct TunnelClient;

impl client::Handler for TunnelClient {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        _server_public_key: &ssh_key::PublicKey,
    ) -> Result<bool, Self::Error> {
        Ok(true)
    }
}

pub fn start_local_forward(request: TunnelRequest) -> Result<TunnelHandle, String> {
    let (event_tx, event_rx) = mpsc::channel();
    let (shutdown_tx, shutdown_rx) = mpsc::channel();
    let (startup_tx, startup_rx) = mpsc::sync_channel(1);

    // Run the async tunnel on its own thread so the egui frame loop never blocks.
    thread::Builder::new()
        .name("ssh-local-tunnel".to_string())
        .spawn(move || {
            let result = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|error| format!("隧道运行时创建失败：{error}"))
                .and_then(|runtime| {
                    runtime.block_on(run_local_forward(
                        request,
                        shutdown_rx,
                        startup_tx,
                        event_tx.clone(),
                    ))
                });

            if let Err(error) = result {
                let _ = event_tx.send(TunnelEvent::ConnectionFailed(error));
            }
            let _ = event_tx.send(TunnelEvent::Stopped);
        })
        .map_err(|error| format!("隧道线程创建失败：{error}"))?;

    match startup_rx.recv_timeout(Duration::from_secs(8)) {
        Ok(Ok(())) => Ok(TunnelHandle::new(shutdown_tx, event_rx)),
        Ok(Err(error)) => Err(error),
        Err(_) => Err("隧道启动超时".to_string()),
    }
}

async fn run_local_forward(
    request: TunnelRequest,
    shutdown_rx: mpsc::Receiver<()>,
    startup_tx: mpsc::SyncSender<Result<(), String>>,
    event_tx: mpsc::Sender<TunnelEvent>,
) -> Result<(), String> {
    // Report startup success only after local bind and SSH authentication both work.
    let listener = match prepare_local_forward(&request).await {
        Ok(listener) => listener,
        Err(error) => {
            let _ = startup_tx.send(Err(error.clone()));
            return Err(error);
        }
    };
    let _ = startup_tx.send(Ok(()));

    loop {
        if shutdown_rx.try_recv().is_ok() {
            break;
        }

        tokio::select! {
            accepted = listener.accept() => {
                let (stream, originator_addr) =
                    accepted.map_err(|error| format!("隧道接收连接失败：{error}"))?;
                let server = request.server.clone();
                let remote_host = request.remote_host.clone();
                let remote_port = request.remote_port;
                let event_tx = event_tx.clone();
                tokio::spawn(async move {
                    let _ = event_tx.send(TunnelEvent::ConnectionOpened);
                    if let Err(error) = forward_connection(
                        stream,
                        originator_addr,
                        server,
                        remote_host,
                        remote_port,
                    )
                    .await
                    {
                        let _ = event_tx.send(TunnelEvent::ConnectionFailed(error));
                    }
                    let _ = event_tx.send(TunnelEvent::ConnectionClosed);
                });
            }
            _ = tokio::time::sleep(Duration::from_millis(50)) => {}
        }
    }

    Ok(())
}

async fn prepare_local_forward(request: &TunnelRequest) -> Result<TcpListener, String> {
    let bind_addr = SocketAddr::from(([127, 0, 0, 1], request.local_port));
    let listener = TcpListener::bind(bind_addr)
        .await
        .map_err(|error| format!("本地端口绑定失败：{error}"))?;
    let session = connect_ssh(&request.server).await?;
    let _ = session
        .disconnect(Disconnect::ByApplication, "", "English")
        .await;
    Ok(listener)
}

async fn forward_connection(
    mut stream: TcpStream,
    originator_addr: SocketAddr,
    server: ServerProfile,
    remote_host: String,
    remote_port: u16,
) -> Result<(), String> {
    let session = connect_ssh(&server).await?;
    // direct-tcpip asks the SSH server to open the remote side of this local tunnel.
    let mut channel = session
        .channel_open_direct_tcpip(
            remote_host.clone(),
            remote_port as u32,
            originator_addr.ip().to_string(),
            originator_addr.port() as u32,
        )
        .await
        .map_err(|error| format!("远程转发通道打开失败：{error}"))?;

    let mut stream_closed = false;
    let mut buffer = vec![0_u8; 64 * 1024];
    loop {
        tokio::select! {
            read = stream.read(&mut buffer), if !stream_closed => {
                match read {
                    Ok(0) => {
                        stream_closed = true;
                        channel.eof().await.map_err(|error| format!("隧道关闭失败：{error}"))?;
                    }
                    Ok(n) => {
                        channel
                            .data(&buffer[..n])
                            .await
                            .map_err(|error| format!("隧道写入失败：{error}"))?;
                    }
                    Err(error) => return Err(format!("本地连接读取失败：{error}")),
                }
            }
            maybe_msg = channel.wait() => {
                let Some(msg) = maybe_msg else {
                    break;
                };
                match msg {
                    ChannelMsg::Data { data } | ChannelMsg::ExtendedData { data, .. } => {
                        stream
                            .write_all(&data)
                            .await
                            .map_err(|error| format!("本地连接写入失败：{error}"))?;
                    }
                    ChannelMsg::Eof | ChannelMsg::Close => {
                        if !stream_closed {
                            let _ = channel.eof().await;
                        }
                        break;
                    }
                    _ => {}
                }
            }
        }
    }

    let _ = channel.close().await;
    let _ = session
        .disconnect(Disconnect::ByApplication, "", "English")
        .await;
    Ok(())
}

async fn connect_ssh(server: &ServerProfile) -> Result<client::Handle<TunnelClient>, String> {
    let config = client::Config {
        inactivity_timeout: Some(Duration::from_secs(30)),
        keepalive_interval: Some(Duration::from_secs(15)),
        keepalive_max: 3,
        ..Default::default()
    };
    let mut session = client::connect(
        Arc::new(config),
        (server.host.as_str(), server.port),
        TunnelClient,
    )
    .await
    .map_err(|error| format!("SSH 连接失败：{error}"))?;

    let auth = session
        .authenticate_password(server.username.clone(), server.password.clone())
        .await
        .map_err(|error| format!("SSH 认证失败：{error}"))?;
    if !auth.success() {
        return Err("SSH 认证失败：用户名或密码错误".to_string());
    }
    Ok(session)
}
