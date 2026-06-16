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
      configured: true
    };
  }

  if (command === "local_operations_memory_load") {
    return {
      recentConnections: [
        {
          name: "边缘节点-01",
          host: "10.0.0.12",
          port: 22,
          username: "root",
          lastConnectedAt: "preview"
        },
        {
          name: "接口沙箱",
          host: "10.0.0.24",
          port: 22,
          username: "ops",
          lastConnectedAt: "preview"
        }
      ],
      aiSuggestionHistory: []
    };
  }

  if (command === "server_profile_save") {
    return {
      recentConnections: [
        {
          name: args.request?.name || args.request?.host || "未命名服务器",
          host: args.request?.host || "",
          port: args.request?.port || 22,
          username: args.request?.username || "",
          password: args.request?.password || "",
          lastConnectedAt: "preview"
        }
      ],
      aiSuggestionHistory: []
    };
  }

  if (command === "server_profile_delete") {
    const request = args.request || {};
    if (!request.host && !Number.isInteger(request.index)) {
      throw new Error("Missing server identifier");
    }
    return {
      recentConnections: [],
      aiSuggestionHistory: []
    };
  }

  if (command === "remote_directory_list") {
    return {
      path: args.request?.path || ".",
      entries: [
        { name: "var", kind: "dir", size: 0, modifiedAt: "preview" },
        { name: "etc", kind: "dir", size: 0, modifiedAt: "preview" },
        { name: "nginx.conf", kind: "file", size: 2048, modifiedAt: "preview" }
      ]
    };
  }

  if (command === "local_directory_list") {
    if ((args.request?.path || "") === "windows://home") {
      return {
        path: "windows://home",
        entries: [
          { name: "桌面", kind: "dir", size: 0, modifiedAt: "", path: "C:\\Users\\CHENLEI\\Desktop" },
          { name: "下载", kind: "dir", size: 0, modifiedAt: "", path: "C:\\Users\\CHENLEI\\Downloads" },
          { name: "文档", kind: "dir", size: 0, modifiedAt: "", path: "C:\\Users\\CHENLEI\\Documents" },
          { name: "C 盘", kind: "dir", size: 0, modifiedAt: "", path: "C:\\" }
        ]
      };
    }
    return {
      path: args.request?.path || ".",
      entries: [
        { name: "Desktop", kind: "dir", size: 0, modifiedAt: "preview", path: "C:\\Users\\CHENLEI\\Desktop" },
        { name: "Downloads", kind: "dir", size: 0, modifiedAt: "preview", path: "C:\\Users\\CHENLEI\\Downloads" },
        { name: "deploy.zip", kind: "file", size: 4096, modifiedAt: "preview" }
      ]
    };
  }

  if (command === "server_metrics_current") {
    return {
      cpuUsagePercent: "23.4",
      cpuCores: "4",
      memoryUsedGib: "1.8",
      memoryTotalGib: "7.8",
      diskUsedGib: "18.0",
      diskTotalGib: "80.0",
      load1: "0.42",
      networkRxKibPerSec: "128.5",
      networkTxKibPerSec: "42.2"
    };
  }

  if (command === "ai_suggestion_history_record") {
    return {
      recentConnections: [],
      aiSuggestionHistory: [args.request]
    };
  }

  if (command === "terminal_command_suggestion") {
    return {
      command: "uptime",
      explanation: `预览模式：根据“${args.userRequest || "当前请求"}”建议先查看系统负载。`
    };
  }

  throw new Error(`Browser preview does not support ${command}`);
}
