# Project Structure

This repository is the Rust workspace root for the native AI operations assistant.

## Root

- `.git/` - Git metadata.
- `.scratch/` - ignored scratch space for local experiments.
- `Cargo.toml` - Rust workspace definition. Current members are `crates/desktop` and `crates/ai-engine`.
- `Cargo.lock` - locked Rust dependency graph.
- `package.json` - convenience npm scripts that call Cargo.
- `CONTEXT.md` - project/domain context for agents.
- `PROJECT_STRUCTURE.md` - this file.
- `.gitignore` - ignored generated files and local environment files.
- `crates/` - source code.
- `docs/adr/` - architecture decision records placeholder.
- `target/` - ignored Rust build output. Safe to delete; Cargo recreates it.
- `node_modules/` - ignored npm dependencies. Safe to delete; reinstall if needed.
- `dist/` - ignored build/package output. Safe to delete.
- `app/` - ignored legacy generated-output shell from the old nested layout. Safe to delete.

## crates/

- `ai-engine/` - AI configuration, provider abstraction, prompt construction, model catalog, response parsing, and encrypted settings storage.
- `desktop/` - native egui desktop app, SSH/SFTP operations, terminal UI, tunnels, workspace state, and remote file manager.

## crates/ai-engine/src/

- `config.rs` - custom OpenAI-compatible provider configuration.
- `engine.rs` - AI request orchestration and response parsing.
- `error.rs` - AI engine error type.
- `lib.rs` - crate exports.
- `model_catalog.rs` - model list fetching/catalog helpers.
- `models.rs` - shared AI request/response data models.
- `prompts.rs` - prompt builders for assistant features.
- `providers/openai_compatible.rs` - OpenAI-compatible HTTP provider implementation.
- `safety.rs` - command safety classification helpers.
- `store.rs` - persisted AI settings and secret protection.

## crates/desktop/src/

- `main.rs` - egui application shell and UI composition.
- `backend.rs` - application coordinator: selected server, dialogs, AI actions, terminal/tunnel orchestration, and public UI-facing methods.
- `workspace.rs` - per-server workspace state for terminal sessions, metrics, and file manager.
- `file_manager.rs` - deep remote file manager module: directory state, cache, SFTP worker, file editor, upload/download progress, create/delete/rename, and polling.
- `remote_files.rs` - low-level SFTP file operations and worker protocol.
- `remote_status.rs` - remote server metrics collection.
- `tunnel.rs` - SSH tunnel lifecycle.
- `terminal/ssh.rs` - SSH session integration.
- `terminal/widget.rs` - terminal panel state and rendering helpers.
- `terminal/mod.rs` - terminal module exports.
