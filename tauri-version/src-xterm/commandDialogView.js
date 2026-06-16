export function createCommandDialogView(suggestion) {
  return {
    command: suggestion.command.trim(),
    explanation: suggestion.explanation.trim(),
    riskNote: suggestion.riskNote || "执行前请检查命令目标和参数。",
    riskLevel: suggestion.riskLevel || "low"
  };
}
