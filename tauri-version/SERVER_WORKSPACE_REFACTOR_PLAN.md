# ServerWorkspace Refactor Plan

## Goal

Introduce a deep `ServerWorkspace` module for one complete server page.

Today server-page state is split between `App` and `DesktopBackend`: terminal sessions live in `App`, while selected server, metrics, file manager state, SFTP worker/cache, and server actions live in `DesktopBackend`. This makes server switching and multi-session behavior hard to reason about.

`ServerWorkspace` should own one server page as a single product concept:

- saved server profile
- terminal sessions for that server
- selected terminal session
- server metrics
- shared remote file manager state
- shared SFTP worker/cache for that server

File management is per server workspace, not per terminal session.

## Target Shape

```rust
pub struct ServerWorkspace {
    pub server: ServerProfile,
    pub sessions: Vec<TerminalPanel>,
    pub selected_session: usize,
    pub metrics: Option<ServerMetrics>,
    pub files: FileWorkspace,
}

pub struct FileWorkspace {
    pub state: FileManagerState,
    pub cache: HashMap<String, RemoteDirectoryListing>,
    pub sftp_worker: Option<SftpWorkerTx>,
    pub pending_list: Option<mpsc::Receiver<Result<RemoteDirectoryListing, String>>>,
    pub transfer_rx: Option<mpsc::Receiver<FileTransferEvent>>,
    pub transfer_progress: Option<TransferProgressState>,
}
```

`DesktopBackend` should eventually keep:

```rust
pub workspaces: Vec<ServerWorkspace>,
pub selected_workspace: Option<usize>,
pub status_message: String,
```

Global state such as AI settings, dialogs, tunnel settings, and app-level status can stay in `DesktopBackend`.

## Interface Direction

`ServerWorkspace` should expose a small interface:

```rust
impl ServerWorkspace {
    pub fn selected_terminal(&self) -> Option<&TerminalPanel>;
    pub fn selected_terminal_mut(&mut self) -> Option<&mut TerminalPanel>;

    pub fn can_create_session(&self) -> bool;
    pub fn create_session(&mut self);
    pub fn close_session(&mut self, index: usize);
    pub fn select_session(&mut self, index: usize);

    pub fn connect_selected_session(&mut self);
    pub fn disconnect_selected_session(&mut self);

    pub fn clear_file_workspace(&mut self);
}
```

File operations should later move behind `FileWorkspace` methods, but the first stage should avoid changing behavior.

## Small Commit Plan

### 1. Add empty module and types

- Add `crates/desktop/src/workspace.rs`.
- Define `ServerWorkspace` and `FileWorkspace`.
- Re-export it from `crates/desktop/src/main.rs` or `mod.rs` as needed.
- Keep existing `App` and `DesktopBackend` fields unchanged.

Status: completed on 2026-06-24. `workspace.rs` now defines `ServerWorkspace` and `FileWorkspace`, but no existing state has been migrated yet. The module temporarily uses `#![allow(dead_code)]`; remove it once step 2 starts using the types.

Verification:

```bash
cargo check -p ai-operations-assistant-desktop
```

### 2. Move terminal session state into ServerWorkspace

- Replace `App.terminal_pages` and `App.selected_terminal_sessions` with `DesktopBackend.workspaces[*].sessions` and `selected_session`.
- Keep UI behavior unchanged.
- Keep `TerminalPanel` ownership inside workspace.

Status: completed on 2026-06-24. `DesktopBackend.workspaces[*]` now owns terminal sessions and selected session index. `App` keeps helper methods for rendering/interaction, but no longer stores `terminal_pages` or `selected_terminal_sessions`.

Verification:

- Switching servers preserves terminal output and connection state.
- New session `+` still requires current session connected.
- Closing a session disconnects and clears only that session.

### 3. Move server metrics into ServerWorkspace

- Replace `DesktopBackend.server_metrics: Vec<Option<ServerMetrics>>`.
- Store `metrics` inside each workspace.
- Keep `refresh_server_metrics(index)` behavior through selected workspace or indexed workspace.

Status: completed on 2026-06-24. `ServerWorkspace.metrics` now owns per-server metrics. `DesktopBackend.server_metrics` has been removed.

Verification:

- Switching servers switches CPU/memory/disk/load display.
- Connected server metrics remain visible after switching away and back.

### 4. Move file manager state into FileWorkspace

- Move `DesktopBackend.file_manager`, `file_cache`, `file_rx`, `transfer_rx`, `transfer_progress`, and `sftp_worker` into `FileWorkspace`.
- Keep existing backend method names where practical, but have them delegate to the selected workspace.

Status: completed on 2026-06-24. `DesktopBackend` no longer owns global file manager state, SFTP cache, pending directory list receiver, transfer receiver/progress, or SFTP worker. These now live in `ServerWorkspace.files`, and backend methods delegate to the selected workspace.

Verification:

- File manager state is per server.
- Switching servers changes file view to that server.
- Returning to a server preserves its current path and listing.
- SFTP worker is shut down when its server is deleted.

### 5. Add workspace snapshots for UI

- Introduce read-only snapshot structs for sidebar/workspace rendering.
- UI should read snapshots and call backend methods instead of mutating nested state directly.

Status: in progress on 2026-06-24. Session lifecycle actions now go through `DesktopBackend` methods (`connect_server_session`, `create_and_connect_session`, `close_terminal_session`, `select_terminal_session`, `poll_terminal_events`) instead of direct UI mutation of workspace sessions.

Verification:

- Compile-time reduction in direct `self.backend.file_manager.*` and `terminal_pages` access from `main.rs`.
- UI rendering remains visually unchanged.

### 6. Consolidate invariants and tests

Add focused tests around pure workspace behavior:

- closing selected session picks a valid next session
- deleting the last session leaves one empty disconnected session
- selecting a server does not clear another server's terminal sessions
- file workspace reset does not affect terminal sessions

Status: completed on 2026-06-24. `workspace.rs` now has focused unit tests for session closing, invalid selection handling, and file workspace reset isolation.

## Non-Goals

- Do not redesign the UI in this refactor.
- Do not replace `egui/eframe`.
- Do not change SSH/SFTP protocol implementation.
- Do not change AI command behavior.
- Do not reintroduce HTML/CSS/JS frontend files.

## Top Risk

The largest risk is trying to move terminal sessions, file manager state, and UI rendering all in one commit. Keep the first commits mechanical and behavior-preserving. Add deeper `FileWorkspace` behavior only after terminal/session ownership is stable.
