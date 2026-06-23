# Context

This repository contains a local Tauri desktop app for an AI operations assistant.

## Project Shape

- Frontend: Vite app served from the repository root with source under `src/`.
- Desktop shell: Tauri v2 app under `src-tauri/`.
- Rust workspace: shared Rust source under `crates/core/` and Tauri-specific Rust under `src-tauri/src/`.

## Current Domain Language

- **AI operations assistant**: the desktop application being built in this repo.
- **Terminal-first AI operations console**: the product positioning for the next version. The SSH Terminal surface remains the primary workspace; AI assists with command suggestions, explanations, and output analysis without replacing the user's direct command flow.
- **Terminal surface**: the xterm.js-powered interface used by the frontend.
- **Session context**: the observable context available to the AI for the current SSH session, including connection target, recent terminal output, connection state, model settings, and the user's current natural-language operations request. It does not include remote file browsing or project indexing.
- **Intelligent terminal input**: the Terminal surface input behavior where the app decides whether submitted text is a shell command to send directly to SSH or a natural-language operations request to route through the AI agent. Chinese input is treated as natural language; non-Chinese input is sent directly as SSH command text without English natural-language detection.
- **Natural-language operations request**: a Chinese-language request typed into the Terminal surface. Chinese input is routed to the AI agent; non-Chinese input is treated as a shell command.
- **AI command suggestion**: the AI agent response for a natural-language operations request. It should suggest exactly one command plus a short explanation for user confirmation, not create a multi-step operation plan.
- **AI command confirmation dialog**: the popup shown for an AI command suggestion. It presents the suggested command and explanation, allows the user to edit the command, and waits for confirmation before sending the command to SSH.
- **AI context panel**: the right-side panel that carries longer AI context without blocking terminal work, such as why a command was suggested, risk notes, recent output analysis, and recovery guidance after failures.
- **AI explanation**: an AI context panel capability that explains selected terminal text, a copied command, or recent output without suggesting or executing a command.
- **AI command risk note**: a lightweight risk classification attached to an AI command suggestion. It can mark suggested commands as low, medium, or high risk, but it does not introduce a multi-step approval workflow.
- **Interactive command cue**: a note shown when an AI command suggestion may enter an interactive or streaming terminal mode. It should warn the user without blocking execution.
- **AI suggestion history**: a lightweight local history of AI command suggestions, including the natural-language request, suggested command, short explanation, risk level, whether the user executed or cancelled it, timestamp, and connection target. It is not a compliance audit log.
- **Non-disruptive error cue**: a passive UI signal that recent terminal output may contain an error and can be analyzed. It must not automatically call the AI, open a modal, or interrupt direct terminal input.
- **Missing AI configuration**: when a natural-language operations request is submitted before DeepSeek is configured, the app should show an error/status message and must not send the Chinese request text to SSH.
- **AI configuration entry**: the compact left-sidebar entry for DeepSeek configuration. It shows AI enablement/model status and opens a settings dialog instead of expanding settings inline in the sidebar.
- **AI settings dialog**: the modal configuration surface for DeepSeek Base URLs, model selection, and API Key. It keeps configuration out of the server workflow and is opened from the sidebar AI Settings entry or when AI is required but not configured.
- **Recent connection**: a lightweight remembered SSH target shown near the connection form, containing host, user, port, last connected time, and an optional OS-protected password. It is not a full host inventory and must not store passwords in plaintext.
- **Server list**: the left-sidebar saved server inventory. Users add servers through a side drawer, connect from the list item action, and delete entries through a confirmation dialog.
- **Remote file manager**: the docked file-management surface below the terminal. It is remote-only, browses the current SSH server directory, and uses a compact FinalShell-style tree plus file table layout.
- **Dock resizer**: the draggable separator above the file manager. It lets users resize the file-management dock while keeping the terminal as the primary workspace.
- **Transfer toast**: the small top-right progress surface used for upload/download/sync feedback. It replaces large inline transfer progress blocks.
- **Local operations memory**: lightweight data saved only on the user's machine for convenience, such as recent connections and AI suggestion history. It should default to a small recent list, must not sync to a service, and must not store SSH passwords, API keys in plaintext, or full terminal output. Saved SSH passwords must be encrypted with the local OS secret protection before being written to disk.
- **Tauri shell**: the native desktop wrapper and permissions layer.

## Architecture Notes

- Keep frontend concerns in the Vite app and `src/`.
- Keep desktop integration, capabilities, and native commands in `src-tauri/`.
- Record durable architecture decisions as ADRs in `docs/adr/`.
- Keep the UI compact and tool-like. This is an operations console, not a marketing site or decorative dashboard.
- Keep the terminal primary. AI, server metrics, file management, and settings should support terminal work without stealing the main workflow.
- Prefer popups/dialogs for infrequent configuration and confirmation tasks. Avoid putting long forms permanently in the sidebar.
- Keep file management remote-first. Do not reintroduce the old local/remote dual-pane implementation unless explicitly requested.
