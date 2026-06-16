import assert from "node:assert/strict";
import test from "node:test";
import { createTerminalWorkspaceRuntime } from "./terminalWorkspaceRuntime.js";

function createHarness(overrides = {}) {
  const calls = [];
  const written = [];
  const aiContexts = [];
  const statuses = [];
  const sessions = [];
  const connectionChanges = [];
  const aiThinkingStates = [];

  const runtime = createTerminalWorkspaceRuntime({
    aiClient: {
      async suggestTerminalCommand() {
        calls.push(["suggest"]);
        return {
          command: "uptime",
          explanation: "查看系统负载",
          riskLevel: "low",
          riskNote: "低风险"
        };
      },
      async explainTerminalOutput(output) {
        calls.push(["explain", output]);
        return `分析：${output}`;
      },
      ...overrides.aiClient
    },
    terminalSession: {
      async connect() {
        calls.push(["connect"]);
        return 1;
      },
      async write(data) {
        calls.push(["write", data]);
      },
      async resize(cols, rows) {
        calls.push(["resize", cols, rows]);
      },
      async disconnect() {
        calls.push(["disconnect"]);
      },
      ...overrides.terminalSession
    },
    invokeCommand: async (command, args) => {
      calls.push(["invoke", command, args]);
      if (command === "local_operations_memory_load") {
        return { recentConnections: [], aiSuggestionHistory: [] };
      }
      if (command === "ai_suggestion_history_record") {
        return { recentConnections: [], aiSuggestionHistory: [args.request] };
      }
      return {};
    },
    showCommandDialog: async () => "uptime",
    writeTerminal: (data) => written.push(data),
    clearTerminal: () => calls.push(["clear"]),
    onStatus: (text, state) => statuses.push({ text, state }),
    onSession: (title, subtitle) => sessions.push({ title, subtitle }),
    onAiContext: (state) => aiContexts.push(state),
    onConnectionChange: (isConnected) => connectionChanges.push(isConnected),
    onAiThinking: (state) => aiThinkingStates.push(state),
    openAiPanel: () => calls.push(["openAiPanel"]),
    focusTerminal: () => calls.push(["focusTerminal"]),
    onAiConfigRequired: () => calls.push(["aiConfigRequired"]),
    onRecentConnections: (connections) => calls.push(["recentConnections", connections]),
    onServerActiveCount: (count) => calls.push(["serverActiveCount", count]),
    ...overrides
  });

  return { runtime, calls, written, aiContexts, statuses, sessions, connectionChanges, aiThinkingStates };
}

test("non-Chinese terminal input is sent directly to SSH without AI confirmation", async () => {
  const { runtime, calls, written } = createHarness();
  await runtime.connect(
    { host: "10.0.0.12", port: 22, username: "root", cols: 80, rows: 24 },
    "root@10.0.0.12"
  );

  for (const character of "uptime") {
    await runtime.handleTerminalInput(character);
  }
  await runtime.handleTerminalInput("\r");

  assert.deepEqual(written, ["u", "p", "t", "i", "m", "e", "\r\n"]);
  assert.deepEqual(
    calls.filter(([name]) => name === "write"),
    [["write", "uptime\r"]]
  );
  assert.equal(calls.some(([name]) => name === "suggest"), false);
});

test("Chinese confirmation word is sent directly instead of opening AI", async () => {
  const { runtime, calls } = createHarness();
  await runtime.connect(
    { host: "10.0.0.12", port: 22, username: "root", cols: 80, rows: 24 },
    "root@10.0.0.12"
  );

  await runtime.handleTerminalInput("\u662f");
  await runtime.handleTerminalInput("\r");

  assert.deepEqual(
    calls.filter(([name]) => name === "write"),
    [["write", "\u662f\r"]]
  );
  assert.equal(calls.some(([name]) => name === "suggest"), false);
});

test("non-Chinese terminal input warns instead of sending when SSH is disconnected", async () => {
  const { runtime, calls, statuses } = createHarness();

  for (const character of "uptime") {
    await runtime.handleTerminalInput(character);
  }
  await runtime.handleTerminalInput("\r");

  assert.equal(calls.some(([name]) => name === "write"), false);
  assert.equal(statuses.at(-1).state, "warning");
  assert.match(statuses.at(-1).text, /SSH/);
});

test("Chinese terminal input routes to one AI suggestion and records execution", async () => {
  const { runtime, calls, aiContexts, statuses } = createHarness();
  runtime.setAiConfigured(true);
  runtime.setCurrentTarget("root@10.0.0.12");

  await runtime.handleNaturalLanguageRequest("帮我看一下负载");

  assert.equal(calls.some(([name]) => name === "suggest"), true);
  assert.deepEqual(
    calls.filter(([name]) => name === "write"),
    [["write", "uptime\r"]]
  );
  assert.equal(
    calls.some(
      ([name, command, args]) =>
        name === "invoke" &&
        command === "ai_suggestion_history_record" &&
        args.request.outcome === "executed" &&
        args.request.connectionTarget === "root@10.0.0.12"
    ),
    true
  );
  assert.equal(aiContexts.at(0).suggestion.explanation, "查看系统负载");
  assert.equal(statuses.at(-1).text, "已发送 AI 建议命令");
});

test("cancelled AI suggestion is not sent to SSH", async () => {
  const { runtime, calls, statuses } = createHarness({
    showCommandDialog: async () => ""
  });
  runtime.setAiConfigured(true);

  await runtime.handleNaturalLanguageRequest("帮我看一下负载");

  assert.equal(calls.some(([name]) => name === "write"), false);
  assert.equal(
    calls.some(
      ([name, command, args]) =>
        name === "invoke" &&
        command === "ai_suggestion_history_record" &&
        args.request.outcome === "cancelled"
    ),
    true
  );
  assert.equal(statuses.at(-1).text, "已取消 AI 建议命令");
});

test("natural-language request shows and hides AI thinking state", async () => {
  const { runtime, aiThinkingStates } = createHarness();
  runtime.setAiConfigured(true);

  await runtime.handleNaturalLanguageRequest("扫描硬盘");

  assert.equal(aiThinkingStates.at(0).active, true);
  assert.equal(aiThinkingStates.at(0).message, "正在生成命令...");
  assert.equal(aiThinkingStates.at(0).request, "扫描硬盘");
  assert.equal(aiThinkingStates.at(-1).active, false);
  assert.equal(aiThinkingStates.at(-1).request, "扫描硬盘");
  assert.match(aiThinkingStates.at(-1).elapsed, /ms|s/);
});

test("natural-language request without AI configuration does not reach SSH", async () => {
  const { runtime, calls, statuses, aiContexts } = createHarness();

  await runtime.handleNaturalLanguageRequest("帮我看一下负载");

  assert.equal(calls.some(([name]) => name === "suggest"), false);
  assert.equal(calls.some(([name]) => name === "write"), false);
  assert.equal(calls.some(([name]) => name === "aiConfigRequired"), true);
  assert.equal(statuses.at(-1).state, "warning");
  assert.match(aiContexts.at(-1).analysis, /DeepSeek API Key/);
});

test("natural-language requests do not stack while AI is busy", async () => {
  let releaseSuggestion;
  const firstSuggestion = new Promise((resolve) => {
    releaseSuggestion = resolve;
  });
  const { runtime, calls, statuses } = createHarness({
    aiClient: {
      async suggestTerminalCommand() {
        calls.push(["suggest"]);
        await firstSuggestion;
        return {
          command: "uptime",
          explanation: "查看系统负载",
          riskLevel: "low",
          riskNote: "低风险"
        };
      }
    }
  });
  runtime.setAiConfigured(true);

  const first = runtime.handleNaturalLanguageRequest("帮我看一下负载");
  await runtime.handleNaturalLanguageRequest("再看一下内存");
  releaseSuggestion();
  await first;

  assert.equal(calls.filter(([name]) => name === "suggest").length, 1);
  assert.equal(statuses.some(({ state }) => state === "warning"), true);
});

test("terminal output updates buffer and produces passive error cue", () => {
  const { runtime, written, aiContexts } = createHarness();

  runtime.handleTerminalOutput("nginx: command not found");

  assert.deepEqual(written, ["nginx: command not found"]);
  assert.equal(runtime.outputBuffer(), "nginx: command not found");
  assert.equal(Boolean(aiContexts.at(-1).errorCue), true);
});

test("connection changes are reported to the UI adapter", async () => {
  const { runtime, connectionChanges } = createHarness();

  await runtime.connect(
    { host: "10.0.0.12", port: 22, username: "root", cols: 80, rows: 24 },
    "root@10.0.0.12"
  );
  await runtime.disconnect();

  assert.deepEqual(connectionChanges, [false, true, false]);
});

test("tool command warns instead of sending when disconnected", async () => {
  const { runtime, calls, statuses } = createHarness();

  const sent = await runtime.runCommand("uptime");

  assert.equal(sent, false);
  assert.equal(calls.some(([name]) => name === "write"), false);
  assert.equal(statuses.at(-1).state, "warning");
});

test("tool command can be sent through an active SSH session", async () => {
  const { runtime, calls, written } = createHarness();
  await runtime.connect(
    { host: "10.0.0.12", port: 22, username: "root", cols: 80, rows: 24 },
    "root@10.0.0.12"
  );

  const sent = await runtime.runCommand("df -h");

  assert.equal(sent, true);
  assert.deepEqual(written.at(-1), "df -h\r\n");
  assert.deepEqual(calls.filter(([name]) => name === "write").at(-1), ["write", "df -h\r"]);
});
