// ── Module declarations ─────────────────────────────────────
pub mod ai;
pub mod execution;
pub mod models;
pub mod system;

// ── Re-exports (preserve existing public API) ────────────────
pub use ai::{
    build_deepseek_terminal_agent_request, build_deepseek_terminal_explain_request,
    parse_deepseek_command_plan_response, parse_deepseek_command_suggestion_response,
    parse_deepseek_terminal_explain_response,
};
pub use execution::{ControlledExecutionChannel, FakeServerExecutor};
pub use models::{
    AiCommandPlan, AiCommandStep, AiCommandSuggestion, AiCommandSuggestionView, AiProviderSettings,
    AiSuggestionHistoryEntry, AiSuggestionHistoryInput, AuditRecord, CommandIntent, CommandOutput,
    DeepSeekTerminalExplainRequest, ExecutionResult, ExecutionSummary, LocalOperationsMemory,
    ProcessSnapshot, ProposedCommand, RecentConnection, RecentConnectionInput, ServerMetrics,
    SshConnection, SshCredential, SystemdService, TerminalAgentContext,
};
pub use system::{
    explain_terminal_output, process_snapshot_collection_command,
    server_metrics_collection_command, suggest_terminal_followup_commands,
    systemd_services_collection_command, terminal_input_should_trigger_agent,
    terminal_output_contains_password_prompt,
};
