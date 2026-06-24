use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use crate::backend::ServerProfile;
use crate::remote_files::{
    self, FileTransferDirection, FileTransferEvent, RemoteDirectoryListing, RemoteFileEntry,
    RemoteTextFile, SftpWorkerRequest, SftpWorkerTx,
};

#[derive(Default)]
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
    rx: Option<mpsc::Receiver<FileEditorResult>>,
}

impl FileEditorState {
    pub fn dirty(&self) -> bool {
        self.content != self.original_content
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

#[derive(Default)]
pub struct FileManagerPoll {
    pub status_message: Option<String>,
    pub error_dialog: Option<String>,
}

#[derive(Default)]
pub struct RemoteFileManager {
    state: FileManagerState,
    cache: HashMap<String, RemoteDirectoryListing>,
    sftp_worker: Option<SftpWorkerTx>,
    pending_list: Option<mpsc::Receiver<Result<RemoteDirectoryListing, String>>>,
    transfer_rx: Option<mpsc::Receiver<FileTransferEvent>>,
    transfer_progress: Option<TransferProgressState>,
    editor: FileEditorState,
}

impl RemoteFileManager {
    pub fn state(&self) -> &FileManagerState {
        &self.state
    }

    pub fn state_mut(&mut self) -> &mut FileManagerState {
        &mut self.state
    }

    pub fn editor(&self) -> &FileEditorState {
        &self.editor
    }

    pub fn editor_mut(&mut self) -> &mut FileEditorState {
        &mut self.editor
    }

    pub fn transfer_progress(&self) -> Option<&TransferProgressState> {
        self.transfer_progress.as_ref()
    }

    pub fn clear(&mut self) {
        if let Some(worker) = self.sftp_worker.take() {
            let _ = worker.send(SftpWorkerRequest::Shutdown);
        }
        self.state = FileManagerState::default();
        self.cache.clear();
        self.pending_list = None;
        self.transfer_rx = None;
        self.transfer_progress = None;
        self.editor = FileEditorState::default();
    }

    pub fn current_path_or_root(&self) -> String {
        if self.state.current_path.is_empty() {
            "/".to_string()
        } else {
            self.state.current_path.clone()
        }
    }

    pub fn refresh_current_path(&mut self, server: ServerProfile) -> Result<String, String> {
        let path = self.current_path_or_root();
        self.refresh_uncached(server, path)
    }

    pub fn open_directory(
        &mut self,
        server: ServerProfile,
        path: String,
    ) -> Result<String, String> {
        self.state.selected_entry = None;
        self.refresh(server, path)
    }

    pub fn select_entry(&mut self, entry: RemoteFileEntry) {
        self.state.selected_entry = Some(entry);
    }

    pub fn open_parent_directory(&mut self, server: ServerProfile) -> Result<String, String> {
        let current = self.current_path_or_root();
        self.refresh(server, remote_files::parent_path(&current))
    }

    pub fn refresh(&mut self, server: ServerProfile, path: String) -> Result<String, String> {
        if let Some(cached) = self.cache.get(&path).cloned() {
            self.state.current_path = cached.path;
            self.state.entries = cached.entries;
            self.state.selected_entry = None;
            self.state.loading = false;
            self.state.creating_dir = false;
            self.state.new_dir_name.clear();
            self.state.renaming_entry = None;
            self.state.rename_name.clear();
            return Ok("目录已刷新".to_string());
        }
        self.start_list(server, path)
    }

    pub fn refresh_uncached(
        &mut self,
        server: ServerProfile,
        path: String,
    ) -> Result<String, String> {
        self.cache.remove(&path);
        self.start_list(server, path)
    }

    pub fn open_file_editor(&mut self, server: ServerProfile, entry: RemoteFileEntry) -> String {
        let (tx, rx) = mpsc::channel();
        self.editor.open = true;
        self.editor.loading = true;
        self.editor.saving = false;
        self.editor.path = entry.path.clone();
        self.editor.name = entry.name.clone();
        self.editor.content.clear();
        self.editor.original_content.clear();
        self.editor.status = "正在打开".to_string();
        self.editor.rx = Some(rx);

        thread::Builder::new()
            .name("remote-file-editor-open".to_string())
            .spawn(move || {
                let result = remote_files::read_text_file(server, entry.path, entry.name);
                let _ = tx.send(FileEditorResult::Opened(result));
            })
            .ok();
        "正在打开文件".to_string()
    }

    pub fn save_open_file_editor(&mut self, server: ServerProfile) -> Option<String> {
        let (path, content) = self
            .editor
            .open
            .then(|| (self.editor.path.clone(), self.editor.content.clone()))?;
        let (tx, rx) = mpsc::channel();
        self.editor.saving = true;
        self.editor.status = "正在保存".to_string();
        self.editor.rx = Some(rx);
        thread::Builder::new()
            .name("remote-file-editor-save".to_string())
            .spawn(move || {
                let result = remote_files::write_text_file(server, path, content);
                let _ = tx.send(FileEditorResult::Saved(result));
            })
            .ok();
        Some("正在保存文件".to_string())
    }

    pub fn close_file_editor(&mut self) {
        self.editor = FileEditorState::default();
    }

    pub fn selected_entry(&self) -> Option<RemoteFileEntry> {
        self.state.selected_entry.clone()
    }

    pub fn upload_local_file(&mut self, server: ServerProfile, local_path: PathBuf) -> String {
        let parent_path = self.current_path_or_root();
        let file_name = local_path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_string();
        let total = std::fs::metadata(&local_path)
            .ok()
            .map(|metadata| metadata.len());
        let (tx, rx) = mpsc::channel();
        self.transfer_rx = Some(rx);
        self.state.loading = true;
        self.cache.clear();
        self.transfer_progress = Some(TransferProgressState {
            direction: FileTransferDirection::Upload,
            file_name: file_name.clone(),
            transferred: 0,
            total,
            finished: false,
            failed: false,
            finished_at: None,
        });
        thread::Builder::new()
            .name("remote-file-upload".to_string())
            .spawn(move || {
                let result =
                    remote_files::upload_file(server, parent_path, local_path, Some(tx.clone()));
                let _ = tx.send(FileTransferEvent::Finished(result));
            })
            .ok();
        "正在上传".to_string()
    }

    pub fn download_selected_file(
        &mut self,
        server: ServerProfile,
        local_path: PathBuf,
    ) -> Result<String, String> {
        let Some(entry) = self.selected_entry() else {
            return Err("请先选择文件".to_string());
        };
        if entry.is_dir {
            return Err("暂不支持下载目录".to_string());
        }
        let (tx, rx) = mpsc::channel();
        self.transfer_rx = Some(rx);
        self.state.loading = true;
        self.cache.clear();
        self.transfer_progress = Some(TransferProgressState {
            direction: FileTransferDirection::Download,
            file_name: entry.name.clone(),
            transferred: 0,
            total: entry.size_bytes,
            finished: false,
            failed: false,
            finished_at: None,
        });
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
        Ok("正在下载".to_string())
    }

    pub fn create_directory(&mut self, server: ServerProfile) -> Result<String, String> {
        let name = self.state.new_dir_name.trim().to_string();
        if name.is_empty() || name.contains('/') || name.contains('\\') {
            self.state.creating_dir = false;
            self.state.new_dir_name.clear();
            return Ok("状态已更新".to_string());
        }
        let parent_path = self.current_path_or_root();
        let (tx, rx) = mpsc::channel();
        self.pending_list = Some(rx);
        self.state.loading = true;
        self.cache.clear();
        thread::Builder::new()
            .name("remote-file-mkdir".to_string())
            .spawn(move || {
                let _ = tx.send(remote_files::create_directory(server, parent_path, name));
            })
            .ok();
        Ok("状态已更新".to_string())
    }

    pub fn delete_entry(
        &mut self,
        server: ServerProfile,
        entry: RemoteFileEntry,
    ) -> Result<String, String> {
        let parent_path = self.current_path_or_root();
        let (tx, rx) = mpsc::channel();
        self.pending_list = Some(rx);
        self.state.loading = true;
        self.cache.clear();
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
        Ok("状态已更新".to_string())
    }

    pub fn begin_rename_entry(&mut self, entry: RemoteFileEntry) {
        self.state.creating_dir = false;
        self.state.new_dir_name.clear();
        self.state.selected_entry = Some(entry.clone());
        self.state.rename_name = entry.name.clone();
        self.state.renaming_entry = Some(entry);
    }

    pub fn submit_rename(&mut self, server: ServerProfile) -> Result<String, String> {
        let Some((entry, new_name)) = self
            .state
            .renaming_entry
            .clone()
            .map(|entry| (entry, self.state.rename_name.trim().to_string()))
        else {
            return Ok("状态已更新".to_string());
        };
        self.rename_entry(server, entry, new_name)
    }

    pub fn rename_entry(
        &mut self,
        server: ServerProfile,
        entry: RemoteFileEntry,
        new_name: String,
    ) -> Result<String, String> {
        let new_name = new_name.trim().to_string();
        if new_name.is_empty() || new_name.contains('/') || new_name.contains('\\') {
            return Ok("状态已更新".to_string());
        }
        let parent_path = self.current_path_or_root();
        let (tx, rx) = mpsc::channel();
        self.pending_list = Some(rx);
        self.state.loading = true;
        self.cache.clear();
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
        Ok("状态已更新".to_string())
    }

    pub fn poll(&mut self) -> FileManagerPoll {
        let mut poll = FileManagerPoll::default();
        self.poll_transfer_progress(&mut poll);
        self.poll_file_editor(&mut poll);
        let Some(rx) = &self.pending_list else {
            return poll;
        };
        match rx.try_recv() {
            Ok(Ok(listing)) => {
                self.apply_listing(listing);
                poll.status_message = Some("目录已刷新".to_string());
            }
            Ok(Err(error)) => {
                self.reset_sftp_worker();
                self.state.loading = false;
                self.pending_list = None;
                poll.status_message = Some(format!("操作失败：{error}"));
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => {
                self.reset_sftp_worker();
                self.state.loading = false;
                self.pending_list = None;
                poll.status_message = Some("目录刷新失败".to_string());
            }
        }
        poll
    }

    fn start_list(&mut self, server: ServerProfile, path: String) -> Result<String, String> {
        let worker = self.ensure_sftp_worker(server);
        let (tx, rx) = mpsc::channel();
        self.pending_list = Some(rx);
        self.state.loading = true;
        if worker
            .send(SftpWorkerRequest::List { path, reply: tx })
            .is_err()
        {
            self.reset_sftp_worker();
            self.state.loading = false;
            self.pending_list = None;
            return Err("文件管理器连接已断开".to_string());
        }
        Ok("正在刷新目录".to_string())
    }

    fn ensure_sftp_worker(&mut self, server: ServerProfile) -> SftpWorkerTx {
        if let Some(worker) = self.sftp_worker.as_ref() {
            return worker.clone();
        }
        let worker = remote_files::start_worker(server);
        self.sftp_worker = Some(worker.clone());
        worker
    }

    fn reset_sftp_worker(&mut self) {
        if let Some(worker) = self.sftp_worker.take() {
            let _ = worker.send(SftpWorkerRequest::Shutdown);
        }
    }

    fn apply_listing(&mut self, listing: RemoteDirectoryListing) {
        let path = listing.path;
        let entries = listing.entries;
        let listing_for_cache = RemoteDirectoryListing {
            path: path.clone(),
            entries: entries.clone(),
        };
        self.cache.insert(path.clone(), listing_for_cache);
        if path == "/" {
            self.state.root_entries = entries.clone();
        }
        self.state.current_path = path;
        self.state.entries = entries;
        self.state.selected_entry = None;
        self.state.loading = false;
        self.state.creating_dir = false;
        self.state.new_dir_name.clear();
        self.state.renaming_entry = None;
        self.state.rename_name.clear();
        self.pending_list = None;
    }

    fn poll_file_editor(&mut self, poll: &mut FileManagerPoll) {
        let Some(rx) = &self.editor.rx else {
            return;
        };
        let result = match rx.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.editor.loading = false;
                self.editor.saving = false;
                self.editor.rx = None;
                poll.status_message = Some("文件操作失败".to_string());
                return;
            }
        };
        self.editor.rx = None;
        match result {
            FileEditorResult::Opened(Ok(file)) => {
                self.editor.open = true;
                self.editor.loading = false;
                self.editor.saving = false;
                self.editor.path = file.path;
                self.editor.name = file.name;
                self.editor.content = file.content.clone();
                self.editor.original_content = file.content;
                self.editor.status = "已打开".to_string();
                poll.status_message = Some("文件已打开".to_string());
            }
            FileEditorResult::Opened(Err(error)) => {
                self.editor.loading = false;
                self.editor.saving = false;
                self.editor.open = false;
                poll.error_dialog = Some(error.clone());
                poll.status_message = Some(format!("操作失败：{error}"));
            }
            FileEditorResult::Saved(Ok(())) => {
                self.editor.saving = false;
                self.editor.original_content = self.editor.content.clone();
                self.editor.status = "已保存".to_string();
                poll.status_message = Some("文件已保存".to_string());
            }
            FileEditorResult::Saved(Err(error)) => {
                self.editor.saving = false;
                self.editor.status = "保存失败".to_string();
                poll.error_dialog = Some(error.clone());
                poll.status_message = Some(format!("操作失败：{error}"));
            }
        }
    }

    fn poll_transfer_progress(&mut self, poll: &mut FileManagerPoll) {
        let Some(rx) = &self.transfer_rx else {
            if self
                .transfer_progress
                .as_ref()
                .and_then(|progress| progress.finished_at)
                .is_some_and(|finished_at| finished_at.elapsed() > Duration::from_secs(2))
            {
                self.transfer_progress = None;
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
                    self.transfer_progress = Some(TransferProgressState {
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

        self.transfer_rx = None;
        match result {
            Ok(listing) => {
                self.apply_listing(listing);
                if let Some(progress) = &mut self.transfer_progress {
                    if let Some(total) = progress.total {
                        progress.transferred = total;
                    }
                    progress.finished = true;
                    progress.failed = false;
                    progress.finished_at = Some(Instant::now());
                }
                poll.status_message = Some("SFTP 传输完成".to_string());
            }
            Err(error) => {
                self.state.loading = false;
                if let Some(progress) = &mut self.transfer_progress {
                    progress.finished = true;
                    progress.failed = true;
                    progress.finished_at = Some(Instant::now());
                }
                poll.status_message = Some(format!("SFTP 传输失败：{error}"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(path: &str, name: &str, is_dir: bool) -> RemoteFileEntry {
        RemoteFileEntry {
            path: path.to_string(),
            name: name.to_string(),
            is_dir,
            ..RemoteFileEntry::default()
        }
    }

    #[test]
    fn applying_root_listing_updates_root_cache_and_clears_edit_modes() {
        let mut manager = RemoteFileManager::default();
        manager.state.creating_dir = true;
        manager.state.new_dir_name = "tmp".to_string();
        manager.state.renaming_entry = Some(entry("/old", "old", false));
        manager.apply_listing(RemoteDirectoryListing {
            path: "/".to_string(),
            entries: vec![entry("/var", "var", true)],
        });

        assert_eq!(manager.state.current_path, "/");
        assert_eq!(manager.state.root_entries.len(), 1);
        assert!(!manager.state.creating_dir);
        assert!(manager.state.renaming_entry.is_none());
    }

    #[test]
    fn rename_rejects_empty_or_nested_names_without_starting_work() {
        let mut manager = RemoteFileManager::default();
        let message = manager
            .rename_entry(
                server(),
                entry("/tmp/a", "a", false),
                "bad/name".to_string(),
            )
            .expect("invalid names are ignored as a UI no-op");

        assert_eq!(message, "状态已更新");
        assert!(manager.pending_list.is_none());
    }

    #[test]
    fn creating_empty_directory_cancels_create_row() {
        let mut manager = RemoteFileManager::default();
        manager.state.creating_dir = true;
        manager.state.new_dir_name = "   ".to_string();

        manager
            .create_directory(server())
            .expect("empty directory name is ignored as a UI no-op");

        assert!(!manager.state.creating_dir);
        assert!(manager.state.new_dir_name.is_empty());
        assert!(manager.pending_list.is_none());
    }

    fn server() -> ServerProfile {
        ServerProfile {
            name: "test".to_string(),
            host: "127.0.0.1".to_string(),
            port: 22,
            username: "root".to_string(),
            password: "pw".to_string(),
        }
    }
}
