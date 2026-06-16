# Context

This repository contains a local Tauri desktop app for an AI operations assistant.

## Project Shape

- Frontend: Vite app served from the repository root and using xterm.js assets under `src-xterm/`.
- Desktop shell: Tauri v2 app under `src-tauri/`.
- Rust crate: shared Rust source under `src/` and Tauri-specific Rust under `src-tauri/src/`.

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
- **AI configuration summary**: a compact left-sidebar state for DeepSeek configuration. It should keep the connection workflow primary by showing only AI enablement/model status until configuration needs to be expanded.
- **Recent connection**: a lightweight remembered SSH target shown near the connection form, containing host, user, port, last connected time, and an optional OS-protected password. It is not a full host inventory and must not store passwords in plaintext.
- **Local operations memory**: lightweight data saved only on the user's machine for convenience, such as recent connections and AI suggestion history. It should default to a small recent list, must not sync to a service, and must not store SSH passwords, API keys in plaintext, or full terminal output. Saved SSH passwords must be encrypted with the local OS secret protection before being written to disk.
- **Tauri shell**: the native desktop wrapper and permissions layer.

## Architecture Notes

- Keep frontend concerns in the Vite app and `src-xterm/`.
- Keep desktop integration, capabilities, and native commands in `src-tauri/`.
- Record durable architecture decisions as ADRs in `docs/adr/`.
