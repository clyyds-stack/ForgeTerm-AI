#![allow(dead_code)]

use std::collections::HashMap;
use std::sync::mpsc;

use crate::backend::{FileManagerState, ServerProfile, TransferProgressState};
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
    pub files: FileWorkspace,
}

impl ServerWorkspace {
    pub fn new(server: ServerProfile) -> Self {
        Self {
            server,
            sessions: vec![TerminalPanel::default()],
            selected_session: 0,
            metrics: None,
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
    }
}
