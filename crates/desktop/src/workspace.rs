use std::sync::mpsc;
use std::time::Instant;

use ai_engine::models::{CommandSuggestionData, OutputAnalysisData};

use crate::backend::ServerProfile;
use crate::file_manager::RemoteFileManager;
use crate::remote_status::ServerMetrics;
use crate::terminal::widget::TerminalPanel;
use crate::tunnel::TunnelHandle;

pub struct ServerWorkspace {
    pub server: ServerProfile,
    pub sessions: Vec<TerminalPanel>,
    pub selected_session: usize,
    pub metrics: Option<ServerMetrics>,
    pub last_metrics_refresh: Option<Instant>,
    pub files: FileWorkspace,
    pub ai: ServerAiState,
    pub tunnel: ServerTunnelState,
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
            ai: ServerAiState::default(),
            tunnel: ServerTunnelState::default(),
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

#[derive(Default)]
pub struct ServerTunnelState {
    // Kept per server so one tunnel cannot stop or overwrite another server's tunnel.
    pub draft: crate::backend::TunnelDraft,
    pub active: bool,
    pub active_connections: usize,
    pub last_error: Option<String>,
    pub handle: Option<TunnelHandle>,
}

#[derive(Default)]
pub struct ServerAiState {
    // AI task state is scoped to the server, while provider settings stay global.
    pub busy: bool,
    pub active_model: String,
    pub pending_request: String,
    pub pending_suggestion: Option<CommandSuggestionData>,
    pub editable_command: String,
    pub show_command_dialog: bool,
    pub show_explanation_dialog: bool,
    pub explanation: Option<OutputAnalysisData>,
    pub suggestion_rx: Option<mpsc::Receiver<Result<CommandSuggestionData, String>>>,
    pub explanation_rx: Option<mpsc::Receiver<Result<OutputAnalysisData, String>>>,
}

#[derive(Default)]
pub struct FileWorkspace {
    pub manager: RemoteFileManager,
}

impl FileWorkspace {
    pub fn clear(&mut self) {
        self.manager.clear();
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
        workspace.files.manager.state_mut().current_path = "/var".to_string();

        workspace.clear_file_workspace();

        assert_eq!(workspace.sessions.len(), 1);
        assert!(workspace.sessions[0].connected);
        assert!(workspace.files.manager.state().current_path.is_empty());
    }
}
