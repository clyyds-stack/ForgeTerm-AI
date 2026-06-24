# Context

This repository contains a local Rust desktop app for an AI-assisted operations terminal.

## Project Shape

- Desktop app: `crates/desktop`, built with `eframe/egui`.
- AI engine: `crates/ai-engine`, using a configurable OpenAI-compatible/custom provider.
- Entry commands: `npm start` runs `cargo run -p ai-operations-assistant-desktop`; `npm run build` runs `cargo build -p ai-operations-assistant-desktop`.

The project no longer uses the old web frontend path. Do not restore `src/`, `index.html`, `vite.config.js`, or old web build artifacts as runtime code.

## Runtime Architecture

- `crates/desktop/src/main.rs`: egui UI composition, window setup, panels, dialogs, terminal/file-manager rendering.
- `crates/desktop/src/backend.rs`: desktop state and orchestration for servers, AI requests, terminal sessions, file operations, tunnels, and status polling.
- `crates/desktop/src/terminal/`: terminal widget and native SSH session handling through `russh`.
- `crates/desktop/src/remote_files.rs`: remote SFTP file operations through `russh-sftp`.
- `crates/desktop/src/remote_status.rs`: remote server metrics collection.
- `crates/desktop/src/tunnel.rs`: SSH tunnel state and worker requests.
- `crates/desktop/src/workspace.rs`: per-server workspaces, terminal sessions, file workspace state.
- `crates/ai-engine/src/`: AI configuration, provider implementation, prompts, safety classification, model catalog, and local secret storage.

## Domain Language

- **Terminal-first AI operations console**: the app centers SSH terminal work; AI assists without replacing direct command flow.
- **Terminal surface**: the egui/vt100 terminal panel used for SSH input and output.
- **Natural-language operations request**: Chinese input submitted in the terminal surface and routed to the AI engine.
- **AI command suggestion**: one suggested shell command plus a short explanation and risk metadata.
- **AI command confirmation dialog**: a dialog that lets the user review or edit a suggested command before sending it to SSH.
- **AI explanation**: explanation of selected terminal text or recent output.
- **Custom AI provider**: the user-configured OpenAI-compatible endpoint, model, and API key used by the AI engine.
- **Server workspace**: one saved server plus its terminal sessions, metrics, and remote file manager state.
- **Server AI state**: per-server AI request queue, busy flag, pending command suggestion, explanation result, and server-scoped terminal context. It is isolated per server workspace while using the shared custom AI provider.
- **Remote file manager**: the docked SFTP surface below the terminal.
- **Local operations memory**: local-only server and AI configuration state; secrets must be protected before persistence.

## Architecture Notes

- Keep UI composition in `crates/desktop/src/main.rs`.
- Keep orchestration and mutable app state in `DesktopBackend`.
- Keep SSH, SFTP, tunnel, AI provider, and storage behavior in dedicated modules instead of embedding business logic in UI drawing functions.
- Keep the terminal primary. AI, metrics, file management, and settings should support terminal work without stealing the main workflow.
- Keep AI provider code provider-neutral. New defaults and labels should say custom AI or OpenAI-compatible, not DeepSeek.
- Keep AI provider configuration shared, but keep AI runtime state and gathered context isolated by server workspace so one server's AI request cannot block or pollute another server.
