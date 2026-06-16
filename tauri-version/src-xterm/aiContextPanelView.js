export function createAiContextPanelState({
  suggestion = null,
  analysis = "",
  recovery = "",
  errorCue = "",
  history = []
} = {}) {
  const hasActivity = Boolean(suggestion || analysis || recovery || errorCue || history.length);
  return {
    hasActivity,
    suggestionContext: suggestion?.explanation || "暂无命令建议。",
    riskNote: suggestion?.riskNote || "暂无风险提示。",
    analysis: analysis || "暂无输出分析。",
    recovery: recovery || "暂无恢复建议。",
    errorCue: errorCue || "",
    history
  };
}
