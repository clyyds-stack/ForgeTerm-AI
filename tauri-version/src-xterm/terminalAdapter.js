import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export function createTerminalAdapter(runtimeWindow = window) {
  const hasTauriRuntime = Boolean(runtimeWindow.__TAURI_INTERNALS__);

  return {
    invokeCommand: hasTauriRuntime ? invoke : previewInvokeCommand,
    listenEvent: hasTauriRuntime ? listen : async () => () => {}
  };
}

async function previewInvokeCommand(command, args = {}) {
  if (command === "ai_settings_load") {
    return {
      baseUrl: "https://api.deepseek.com",
      anthropicBaseUrl: "https://api.deepseek.com/anthropic",
      model: "deepseek-v4-pro",
      configured: false
    };
  }

  if (command === "local_operations_memory_load") {
    return emptyMemory();
  }

  if (command === "server_profile_save") {
    return {
      recentConnections: [args.request || {}],
      aiSuggestionHistory: []
    };
  }

  if (command === "server_profile_delete" || command === "ai_suggestion_history_record") {
    return emptyMemory();
  }

  if (command === "remote_directory_list" || command === "local_directory_list") {
    return {
      path: args.request?.path || ".",
      entries: []
    };
  }

  if (command === "server_metrics_current") {
    return null;
  }

  throw new Error(`Preview mode does not support ${command}`);
}

function emptyMemory() {
  return {
    recentConnections: [],
    aiSuggestionHistory: []
  };
}
