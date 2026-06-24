use crate::backend::ServerProfile;
use russh::client;
use russh::keys::ssh_key;
use russh::Disconnect;
use russh_sftp::client::SftpSession;
use russh_sftp::protocol::{FileAttributes, FileType};
use std::path::PathBuf;
use std::sync::{mpsc, Arc};
use std::time::{Duration, UNIX_EPOCH};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[derive(Clone, Debug, Default)]
pub struct RemoteFileEntry {
    pub name: String,
    pub path: String,
    pub size: String,
    pub size_bytes: Option<u64>,
    pub kind: String,
    pub owner_group: String,
    pub permissions: String,
    pub modified: String,
    pub is_dir: bool,
}

#[derive(Clone, Debug, Default)]
pub struct RemoteDirectoryListing {
    pub path: String,
    pub entries: Vec<RemoteFileEntry>,
}

#[derive(Clone, Debug)]
pub struct RemoteTextFile {
    pub path: String,
    pub name: String,
    pub content: String,
}

pub enum SftpWorkerRequest {
    List {
        path: String,
        reply: mpsc::Sender<Result<RemoteDirectoryListing, String>>,
    },
    Shutdown,
}

pub type SftpWorkerTx = mpsc::Sender<SftpWorkerRequest>;

#[derive(Clone, Debug)]
pub enum FileTransferDirection {
    Upload,
    Download,
}

#[derive(Clone, Debug)]
pub enum FileTransferEvent {
    Progress {
        direction: FileTransferDirection,
        file_name: String,
        transferred: u64,
        total: Option<u64>,
    },
    Finished(Result<RemoteDirectoryListing, String>),
}

pub type FileTransferProgressTx = mpsc::Sender<FileTransferEvent>;

struct FileClient;

struct SftpConnection {
    session: client::Handle<FileClient>,
    sftp: SftpSession,
}

impl client::Handler for FileClient {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        _server_public_key: &ssh_key::PublicKey,
    ) -> Result<bool, Self::Error> {
        Ok(true)
    }
}

pub fn start_worker(server: ServerProfile) -> SftpWorkerTx {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("remote-sftp-worker".to_string())
        .spawn(move || {
            let runtime = match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(runtime) => runtime,
                Err(error) => {
                    while let Ok(request) = rx.recv() {
                        if let SftpWorkerRequest::List { reply, .. } = request {
                            let _ =
                                reply.send(Err(format!("File manager runtime failed: {error}")));
                        }
                    }
                    return;
                }
            };
            runtime.block_on(async move {
                let mut connection = None;
                while let Ok(request) = rx.recv() {
                    match request {
                        SftpWorkerRequest::List { path, reply } => {
                            if connection.is_none() {
                                match connect_sftp(&server).await {
                                    Ok(new_connection) => connection = Some(new_connection),
                                    Err(error) => {
                                        let _ = reply.send(Err(error));
                                        continue;
                                    }
                                }
                            }
                            let result = if let Some(active_connection) = connection.as_ref() {
                                list_directory_with_sftp(&active_connection.sftp, path.clone())
                                    .await
                            } else {
                                Err("SFTP connection failed".to_string())
                            };
                            if result.is_err() {
                                if let Some(active_connection) = connection.take() {
                                    active_connection.close().await;
                                }
                            }
                            let _ = reply.send(result);
                        }
                        SftpWorkerRequest::Shutdown => break,
                    }
                }
                if let Some(connection) = connection.take() {
                    connection.close().await;
                }
            });
        })
        .ok();
    tx
}

pub fn create_directory(
    server: ServerProfile,
    parent_path: String,
    name: String,
) -> Result<RemoteDirectoryListing, String> {
    block_sftp(async move {
        let connection = connect_sftp(&server).await?;
        let parent = normalize_remote_path(&parent_path);
        let target = join_remote_path(&parent, name.trim());
        connection
            .sftp
            .create_dir(target)
            .await
            .map_err(|error| format!("SFTP create directory failed: {error}"))?;
        connection.close().await;
        list_directory_async(server, parent).await
    })
}

pub fn delete_path(
    server: ServerProfile,
    parent_path: String,
    target_path: String,
    is_dir: bool,
) -> Result<RemoteDirectoryListing, String> {
    block_sftp(async move {
        let connection = connect_sftp(&server).await?;
        if is_dir {
            connection
                .sftp
                .remove_dir(target_path)
                .await
                .map_err(|error| format!("SFTP remove directory failed: {error}"))?;
        } else {
            connection
                .sftp
                .remove_file(target_path)
                .await
                .map_err(|error| format!("SFTP remove file failed: {error}"))?;
        }
        connection.close().await;
        list_directory_async(server, parent_path).await
    })
}

pub fn upload_file(
    server: ServerProfile,
    parent_path: String,
    local_path: PathBuf,
    progress_tx: Option<FileTransferProgressTx>,
) -> Result<RemoteDirectoryListing, String> {
    block_sftp(async move {
        let parent = normalize_remote_path(&parent_path);
        let file_name = local_path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| "Cannot read local file name".to_string())?
            .to_string();
        let total = tokio::fs::metadata(&local_path)
            .await
            .ok()
            .map(|metadata| metadata.len());
        let remote_path = join_remote_path(&parent, &file_name);
        let mut local = tokio::fs::File::open(&local_path)
            .await
            .map_err(|error| format!("Open local file failed: {error}"))?;
        let connection = connect_sftp(&server).await?;
        let mut remote = connection
            .sftp
            .create(remote_path)
            .await
            .map_err(|error| format!("SFTP create remote file failed: {error}"))?;
        copy_with_progress(
            &mut local,
            &mut remote,
            FileTransferDirection::Upload,
            file_name.clone(),
            total,
            progress_tx.as_ref(),
        )
        .await
        .map_err(|error| format!("SFTP upload failed: {error}"))?;
        remote
            .shutdown()
            .await
            .map_err(|error| format!("SFTP close remote file failed: {error}"))?;
        connection.close().await;
        list_directory_async(server, parent).await
    })
}

pub fn download_file(
    server: ServerProfile,
    remote_path: String,
    local_path: PathBuf,
    file_name: String,
    total: Option<u64>,
    progress_tx: Option<FileTransferProgressTx>,
) -> Result<RemoteDirectoryListing, String> {
    block_sftp(async move {
        let parent = parent_path(&remote_path);
        let connection = connect_sftp(&server).await?;
        let mut remote = connection
            .sftp
            .open(remote_path)
            .await
            .map_err(|error| format!("SFTP open remote file failed: {error}"))?;
        let mut local = tokio::fs::File::create(&local_path)
            .await
            .map_err(|error| format!("Create local file failed: {error}"))?;
        copy_with_progress(
            &mut remote,
            &mut local,
            FileTransferDirection::Download,
            file_name,
            total,
            progress_tx.as_ref(),
        )
        .await
        .map_err(|error| format!("SFTP download failed: {error}"))?;
        local
            .shutdown()
            .await
            .map_err(|error| format!("Write local file failed: {error}"))?;
        connection.close().await;
        list_directory_async(server, parent).await
    })
}

pub fn read_text_file(
    server: ServerProfile,
    remote_path: String,
    file_name: String,
) -> Result<RemoteTextFile, String> {
    block_sftp_value(async move {
        let connection = connect_sftp(&server).await?;
        let mut remote = connection
            .sftp
            .open(remote_path.clone())
            .await
            .map_err(|error| format!("SFTP open remote file failed: {error}"))?;
        let mut bytes = Vec::new();
        remote
            .read_to_end(&mut bytes)
            .await
            .map_err(|error| format!("SFTP read remote file failed: {error}"))?;
        connection.close().await;
        decode_text_file(remote_path, file_name, bytes)
    })
}

pub fn write_text_file(
    server: ServerProfile,
    remote_path: String,
    content: String,
) -> Result<(), String> {
    block_sftp_value(async move {
        let connection = connect_sftp(&server).await?;
        let mut remote = connection
            .sftp
            .create(remote_path)
            .await
            .map_err(|error| format!("SFTP create remote file failed: {error}"))?;
        remote
            .write_all(content.as_bytes())
            .await
            .map_err(|error| format!("SFTP write remote file failed: {error}"))?;
        remote
            .shutdown()
            .await
            .map_err(|error| format!("SFTP close remote file failed: {error}"))?;
        connection.close().await;
        Ok(())
    })
}

async fn copy_with_progress<R, W>(
    reader: &mut R,
    writer: &mut W,
    direction: FileTransferDirection,
    file_name: String,
    total: Option<u64>,
    progress_tx: Option<&FileTransferProgressTx>,
) -> Result<u64, std::io::Error>
where
    R: tokio::io::AsyncRead + Unpin,
    W: tokio::io::AsyncWrite + Unpin,
{
    let mut buffer = [0_u8; 64 * 1024];
    let mut transferred = 0_u64;
    send_transfer_progress(
        progress_tx,
        direction.clone(),
        file_name.clone(),
        transferred,
        total,
    );
    loop {
        let read = reader.read(&mut buffer).await?;
        if read == 0 {
            break;
        }
        writer.write_all(&buffer[..read]).await?;
        transferred += read as u64;
        send_transfer_progress(
            progress_tx,
            direction.clone(),
            file_name.clone(),
            transferred,
            total,
        );
    }
    Ok(transferred)
}

fn send_transfer_progress(
    progress_tx: Option<&FileTransferProgressTx>,
    direction: FileTransferDirection,
    file_name: String,
    transferred: u64,
    total: Option<u64>,
) {
    if let Some(tx) = progress_tx {
        let _ = tx.send(FileTransferEvent::Progress {
            direction,
            file_name,
            transferred,
            total,
        });
    }
}
#[allow(dead_code)]
pub fn rename_path(
    server: ServerProfile,
    parent_path: String,
    old_path: String,
    new_name: String,
) -> Result<RemoteDirectoryListing, String> {
    block_sftp(async move {
        let parent = normalize_remote_path(&parent_path);
        let new_path = join_remote_path(&parent, new_name.trim());
        let connection = connect_sftp(&server).await?;
        connection
            .sftp
            .rename(old_path, new_path)
            .await
            .map_err(|error| format!("SFTP read directory failed: {error}"))?;
        connection.close().await;
        list_directory_async(server, parent).await
    })
}

fn block_sftp<F>(future: F) -> Result<RemoteDirectoryListing, String>
where
    F: std::future::Future<Output = Result<RemoteDirectoryListing, String>>,
{
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| format!("File manager runtime failed: {error}"))?
        .block_on(future)
}

fn block_sftp_value<F, T>(future: F) -> Result<T, String>
where
    F: std::future::Future<Output = Result<T, String>>,
{
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| format!("File manager runtime failed: {error}"))?
        .block_on(future)
}

fn decode_text_file(path: String, name: String, bytes: Vec<u8>) -> Result<RemoteTextFile, String> {
    const MAX_TEXT_FILE_BYTES: usize = 1024 * 1024;
    if bytes.len() > MAX_TEXT_FILE_BYTES {
        return Err("文件过大，暂不支持编辑超过 1 MB 的文件".to_string());
    }
    if bytes.contains(&0) {
        return Err("二进制文件不能打开".to_string());
    }
    let content =
        String::from_utf8(bytes).map_err(|_| "文件不是 UTF-8 文本，暂不支持打开".to_string())?;
    Ok(RemoteTextFile {
        path,
        name,
        content,
    })
}

async fn list_directory_async(
    server: ServerProfile,
    requested_path: String,
) -> Result<RemoteDirectoryListing, String> {
    let connection = connect_sftp(&server).await?;
    let listing = list_directory_with_sftp(&connection.sftp, requested_path).await?;
    connection.close().await;
    Ok(listing)
}

async fn list_directory_with_sftp(
    sftp: &SftpSession,
    requested_path: String,
) -> Result<RemoteDirectoryListing, String> {
    let path = normalize_remote_path(&requested_path);
    let read_dir = sftp
        .read_dir(path.clone())
        .await
        .map_err(|error| format!("SFTP 读取目录失败：{error}"))?;

    let mut entries = Vec::new();
    for entry in read_dir {
        let name = entry.file_name();
        if name == "." || name == ".." {
            continue;
        }
        entries.push(remote_entry(&path, name, entry.metadata()));
    }

    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    Ok(RemoteDirectoryListing { path, entries })
}

async fn connect_sftp(server: &ServerProfile) -> Result<SftpConnection, String> {
    let config = client::Config {
        inactivity_timeout: Some(Duration::from_secs(20)),
        keepalive_interval: Some(Duration::from_secs(10)),
        keepalive_max: 2,
        ..Default::default()
    };
    let mut session = client::connect(
        Arc::new(config),
        (server.host.as_str(), server.port),
        FileClient,
    )
    .await
    .map_err(|error| format!("SFTP SSH connect failed: {error}"))?;

    let auth = session
        .authenticate_password(server.username.clone(), server.password.clone())
        .await
        .map_err(|error| format!("SFTP SSH authentication failed: {error}"))?;
    if !auth.success() {
        return Err("SFTP SSH authentication failed: invalid username or password".to_string());
    }

    let channel = session
        .channel_open_session()
        .await
        .map_err(|error| format!("SFTP session channel failed: {error}"))?;
    channel
        .request_subsystem(true, "sftp")
        .await
        .map_err(|error| format!("SFTP subsystem start failed: {error}"))?;
    let sftp = SftpSession::new(channel.into_stream())
        .await
        .map_err(|error| format!("SFTP initialize failed: {error}"))?;
    sftp.set_timeout(20);
    Ok(SftpConnection { session, sftp })
}

impl SftpConnection {
    async fn close(self) {
        let _ = self.sftp.close().await;
        let _ = self
            .session
            .disconnect(Disconnect::ByApplication, "", "English")
            .await;
    }
}

fn remote_entry(parent_path: &str, name: String, metadata: FileAttributes) -> RemoteFileEntry {
    let file_type = metadata.file_type();
    let is_dir = file_type.is_dir();
    RemoteFileEntry {
        path: join_remote_path(parent_path, &name),
        name,
        size: if is_dir {
            String::new()
        } else {
            metadata.size.map(format_file_size).unwrap_or_default()
        },
        size_bytes: if is_dir { None } else { metadata.size },
        kind: file_kind(file_type).to_string(),
        owner_group: format_owner_group(&metadata),
        permissions: format_permissions(file_type, metadata.permissions),
        modified: format_mtime(metadata.mtime),
        is_dir,
    }
}

fn format_file_size(size: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    if size < 1024 {
        return format!("{size} B");
    }
    let mut value = size as f64;
    let mut unit_index = 0_usize;
    while value >= 1024.0 && unit_index < UNITS.len() - 1 {
        value /= 1024.0;
        unit_index += 1;
    }
    if value >= 10.0 {
        format!("{value:.0} {}", UNITS[unit_index])
    } else {
        let text = format!("{value:.1}");
        format!("{} {}", text.trim_end_matches(".0"), UNITS[unit_index])
    }
}

fn file_kind(file_type: FileType) -> &'static str {
    if file_type.is_dir() {
        "dir"
    } else if file_type.is_symlink() {
        "link"
    } else if file_type.is_file() {
        "file"
    } else {
        "other"
    }
}

fn format_owner_group(metadata: &FileAttributes) -> String {
    let user = metadata
        .user
        .clone()
        .or_else(|| metadata.uid.map(|uid| uid.to_string()))
        .unwrap_or_default();
    let group = metadata
        .group
        .clone()
        .or_else(|| metadata.gid.map(|gid| gid.to_string()))
        .unwrap_or_default();
    match (user.is_empty(), group.is_empty()) {
        (true, true) => String::new(),
        (false, true) => user,
        (true, false) => group,
        (false, false) => format!("{user}/{group}"),
    }
}

fn format_permissions(file_type: FileType, permissions: Option<u32>) -> String {
    let prefix = if file_type.is_dir() {
        'd'
    } else if file_type.is_symlink() {
        'l'
    } else {
        '-'
    };
    let mode = permissions.unwrap_or_default();
    let bits = [
        (0o400, 'r'),
        (0o200, 'w'),
        (0o100, 'x'),
        (0o040, 'r'),
        (0o020, 'w'),
        (0o010, 'x'),
        (0o004, 'r'),
        (0o002, 'w'),
        (0o001, 'x'),
    ];
    let mut text = String::with_capacity(10);
    text.push(prefix);
    for (bit, character) in bits {
        text.push(if mode & bit != 0 { character } else { '-' });
    }
    text
}

fn format_mtime(mtime: Option<u32>) -> String {
    let Some(seconds) = mtime else {
        return String::new();
    };
    let system_time = UNIX_EPOCH + Duration::from_secs(seconds as u64);
    let datetime: chrono::DateTime<chrono::Local> = system_time.into();
    datetime.format("%Y-%m-%d %H:%M").to_string()
}

pub fn parent_path(path: &str) -> String {
    let trimmed = path.trim_end_matches('/');
    if trimmed.is_empty() || trimmed == "/" {
        return "/".to_string();
    }
    match trimmed.rfind('/') {
        Some(0) => "/".to_string(),
        Some(index) => trimmed[..index].to_string(),
        None => "/".to_string(),
    }
}

fn normalize_remote_path(path: &str) -> String {
    if path.trim().is_empty() {
        "/".to_string()
    } else {
        path.to_string()
    }
}

fn join_remote_path(base: &str, name: &str) -> String {
    if name.is_empty() {
        return base.to_string();
    }
    if name.starts_with('/') {
        return name.to_string();
    }
    if base == "/" || base.is_empty() || base == "." {
        format!("/{name}")
    } else {
        format!("{}/{}", base.trim_end_matches('/'), name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_utf8_text_file() {
        let file = decode_text_file(
            "/tmp/a.txt".to_string(),
            "a.txt".to_string(),
            b"hello\nworld".to_vec(),
        )
        .expect("text file should open");

        assert_eq!(file.content, "hello\nworld");
    }

    #[test]
    fn rejects_binary_file_with_nul_byte() {
        let error = decode_text_file(
            "/tmp/a.bin".to_string(),
            "a.bin".to_string(),
            vec![0, 1, 2, 3],
        )
        .expect_err("binary file should be rejected");

        assert!(error.contains("二进制"));
    }
}
