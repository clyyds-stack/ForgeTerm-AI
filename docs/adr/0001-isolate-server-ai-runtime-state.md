# 0001 Isolate Server AI Runtime State

## Status

Accepted

## Context

The application has a single shared custom AI provider configuration, but users work across multiple saved servers. A long-running AI request on one server should not block another server, and terminal context gathered from one server must not appear in another server's AI flow.

## Decision

Keep provider configuration global, including base URL, API key, and selected model. Move AI runtime state into each server workspace: busy state, pending request, pending command suggestion, editable command, explanation result, and request receivers.

## Consequences

- Server A can have an AI request in flight while Server B starts another request.
- AI command suggestions and explanations are scoped to the selected server workspace.
- The UI can still expose one AI settings dialog because provider configuration remains shared.
- Future conversation history should attach to `ServerAiState`, not to `DesktopBackend`.
