# AI Operations Assistant

AI Operations Assistant is a Rust desktop tool for managing SSH servers, browsing remote files, creating local port tunnels, and using a configurable AI provider to assist with operations work.

![ForgeTerm AI main interface](docs/images/forgeterm-ai-main.png)

## Features

- SSH server profile management
- Multi-session terminal workspace per server
- Remote file browsing, upload/download, rename, delete, and text editing
- Per-server local port tunnels using SSH `direct-tcpip`
- Per-server AI request state and conversation context
- Shared custom AI provider configuration
- Cached server metrics and file manager state per server

## Project Structure

```text
crates/
  ai-engine/   AI provider, prompts, response parsing, and local AI config storage
  desktop/     Native egui desktop application, SSH, files, tunnels, and UI state
```

Important desktop modules:

- `backend.rs`: application state coordinator
- `workspace.rs`: per-server runtime state
- `terminal/`: SSH terminal widget and session handling
- `file_manager.rs`: remote file manager state machine
- `remote_files.rs`: SFTP file operations
- `remote_status.rs`: server metrics collection
- `tunnel.rs`: SSH local port forwarding

## Requirements

- Rust stable toolchain
- Windows, Linux, or macOS desktop environment supported by `eframe`
- CMake/NASM may be required on Windows depending on native dependency builds

## Run

```bash
cargo run -p ai-operations-assistant-desktop
```

## Test

```bash
cargo fmt
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build -p ai-operations-assistant-desktop
```

## AI Provider

The app uses a custom OpenAI-compatible provider configuration. Provider settings are shared globally, while each server keeps its own AI busy state, task context, and explanation state.

## Security Notes

- Do not commit `.env`, local cache files, logs, or build output.
- Do not commit real SSH passwords or API keys.
- `target/`, `node_modules/`, `dist/`, `.scratch/`, and environment files are ignored by `.gitignore`.

## GitHub Upload

Create an empty GitHub repository, then add it as `origin` and push:

```bash
git remote add origin https://github.com/YOUR_NAME/ai-operations-assistant.git
git push -u origin master
```

If using `main`:

```bash
git branch -M main
git push -u origin main
```
