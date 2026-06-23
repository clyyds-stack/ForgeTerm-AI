use std::collections::HashMap;
use std::sync::mpsc;
use std::time::Instant;

use crate::backend::{FileEditorState, FileManagerState, ServerProfile, TransferProgressState};
use crate::remote_files::{
    FileTransferEvent, RemoteDirectoryListing, SftpWorkerRequest, SftpWorkerTx,
};
use crate::remote_status::ServerMetrics;
use crate::terminal::widget::TerminalPanel;

pub struct ServerWorkspace {
    pub server: ServerProfile,
    pub sessions: Vec<TerminalPanel>,
    pub selected_session: usize,
    pub metrics: Option<ServerMetrics>,
    pub last_metrics_refresh: Option<Instant>,
    pub files: FileWorkspace,
}

impl ServerWorkspace {
    pub fn new(server: ServerProfile) -> Self {
        Self {
            server,
            sessions: vec![TerminalPanel::default()],
            selected_session: 0,
            metrics: None,
            last_metrics_refresh: None,
            files: FileWorkspace::default(),
        }
    }

    pub fn selected_terminal(&self) -> Option<&TerminalPanel> {
        self.sessions.get(self.selected_session)
    }

    pub fn selected_terminal_mut(&mut self) -> Option<&mut TerminalPanel> {
        self.sessions.get_mut(self.selected_session)
    }

    pub fn can_create_session(&self) -> bool {
        self.selected_terminal()
            .is_some_and(|terminal| terminal.connected)
    }

    pub fn create_session(&mut self) {
        self.sessions.push(TerminalPanel::default());
        self.selected_session = self.sessions.len().saturating_sub(1);
    }

    pub fn select_session(&mut self, index: usize) {
        if index < self.sessions.len() {
            self.selected_session = index;
        }
    }

    pub fn close_session(&mut self, index: usize) {
        if index >= self.sessions.len() {
            return;
        }
        let mut terminal = self.sessions.remove(index);
        terminal.disconnect_and_clear();
        if self.sessions.is_empty() {
            self.sessions.push(TerminalPanel::default());
        }
        self.selected_session = if self.selected_session > index {
            self.selected_session - 1
        } else if self.selected_session >= self.sessions.len() {
            self.sessions.len().saturating_sub(1)
        } else {
            self.selected_session
        };
    }

    pub fn clear_file_workspace(&mut self) {
        self.files.clear();
    }

    pub fn disconnect_all_sessions(&mut self) {
        for terminal in &mut self.sessions {
            terminal.disconnect_and_clear();
        }
    }
}

pub struct FileWorkspace {
    pub state: FileManagerState,
    pub cache: HashMap<String, RemoteDirectoryListing>,
    pub sftp_worker: Option<SftpWorkerTx>,
    pub pending_list: Option<mpsc::Receiver<Result<RemoteDirectoryListing, String>>>,
    pub transfer_rx: Option<mpsc::Receiver<FileTransferEvent>>,
    pub transfer_progress: Option<TransferProgressState>,
    pub editor: FileEditorState,
}

impl Default for FileWorkspace {
    fn default() -> Self {
        Self {
            state: FileManagerState::default(),
            cache: HashMap::new(),
            sftp_worker: None,
            pending_list: None,
            transfer_rx: None,
            transfer_progress: None,
            editor: FileEditorState::default(),
        }
    }
}

impl FileWorkspace {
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
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server() -> ServerProfile {
        ServerProfile {
            name: "test".to_string(),
            host: "127.0.0.1".to_string(),
            port: 22,
            username: "root".to_string(),
            password: "pw".to_string(),
        }
    }

    #[test]
    fn closing_last_session_leaves_one_empty_disconnected_session() {
        let mut workspace = ServerWorkspace::new(server());
        workspace.sessions[0].connected = true;

        workspace.close_session(0);

        assert_eq!(workspace.sessions.len(), 1);
        assert_eq!(workspace.selected_session, 0);
        assert!(!workspace.sessions[0].connected);
    }

    #[test]
    fn closing_selected_session_keeps_selected_index_valid() {
        let mut workspace = ServerWorkspace::new(server());
        workspace.sessions[0].connected = true;
        workspace.create_session();
        workspace.sessions[1].connected = true;
        workspace.create_session();
        workspace.selected_session = 2;

        workspace.close_session(1);

        assert_eq!(workspace.sessions.len(), 2);
        assert_eq!(workspace.selected_session, 1);
        assert!(workspace.selected_terminal().is_some());
    }

    #[test]
    fn invalid_session_selection_is_ignored() {
        let mut workspace = ServerWorkspace::new(server());

        workspace.select_session(10);

        assert_eq!(workspace.selected_session, 0);
    }

    #[test]
    fn clearing_file_workspace_does_not_touch_terminal_sessions() {
        let mut workspace = ServerWorkspace::new(server());
        workspace.sessions[0].connected = true;
        workspace.files.state.current_path = "/var".to_string();

        workspace.clear_file_workspace();

        assert_eq!(workspace.sessions.len(), 1);
        assert!(workspace.sessions[0].connected);
        assert!(workspace.files.state.current_path.is_empty());
    }
}
