export function createAiConfigurationSummary(settings) {
  return {
    label: settings.configured ? "AI 已启用" : "AI 未启用",
    model: settings.model || "未选择模型",
    state: settings.configured ? "enabled" : "disabled",
    shouldExpandForMissingConfiguration: !settings.configured
  };
}
