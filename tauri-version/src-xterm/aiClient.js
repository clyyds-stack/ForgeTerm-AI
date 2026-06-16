export function createAiClient(invokeCommand) {
  return {
    loadSettings() {
      return invokeCommand("ai_settings_load");
    },
    saveSettings(request) {
      return invokeCommand("ai_settings_save", { request });
    },
    explainTerminalOutput(output) {
      return invokeCommand("terminal_explain", { output });
    },
    suggestTerminalCommand({ userRequest, output }) {
      return invokeCommand("terminal_command_suggestion", {
        userRequest,
        output
      });
    }
  };
}
