import { classifyTerminalInput } from "./commandPolicy.js";
import { detectTerminalErrorCue } from "./terminalErrorCue.js";

export function createTerminalWorkspaceRuntime({
  aiClient,
  terminalSession,
  invokeCommand,
  classifyInput = classifyTerminalInput,
  detectErrorCue = detectTerminalErrorCue,
  showCommandDialog,
  writeTerminal = () => {},
  clearTerminal = () => {},
  onStatus = () => {},
  onSession = () => {},
  onServerActiveCount = () => {},
  onRecentConnections = () => {},
  onAiContext = () => {},
  onConnectionChange = () => {},
  onAiConfigRequired = () => {},
  onAiThinking = () => {},
  openAiPanel = () => {},
  focusTerminal = () => {}
}) {
  let connected = false;
  let activeSessionId = null;
  let outputBuffer = "";
  let currentLine = "";
  let aiConfigured = false;
  let currentTarget = "";
  let aiBusy = false;

  const connectionState = () => (connected ? "connected" : "idle");

  async function sendTerminalData(data) {
    try {
      await terminalSession.write(data);
    } catch (error) {
      connected = false;
      activeSessionId = null;
      onConnectionChange(false);
      onStatus(`SSH 未连接或会话已结束：${error}。请重新连接 SSH 会话。`, "error");
      onSession("未连接", "请从左侧连接 SSH 会话");
      focusTerminal();
    }
  }

  async function recordAiSuggestionHistory({ suggestion, userRequest, outcome }) {
    if (!invokeCommand) return;
    const memory = await invokeCommand("ai_suggestion_history_record", {
      request: {
        userRequest,
        command: suggestion.command,
        explanation: suggestion.explanation,
        riskLevel: suggestion.riskLevel || "low",
        outcome,
        connectionTarget: currentTarget || "未连接"
      }
    });
    onAiContext({ history: memory.aiSuggestionHistory || [] });
  }

  async function handleNaturalLanguageRequest(input) {
    if (aiBusy) {
      onStatus("AI \u6b63\u5728\u5904\u7406\u4e0a\u4e00\u6761\u8bf7\u6c42\uff0c\u8bf7\u7a0d\u7b49\u3002", "warning");
      focusTerminal();
      return;
    }
    if (!aiConfigured) {
      onStatus("请先配置 DeepSeek API Key。填写左侧 API Key 并点击保存。", "warning");
      onAiConfigRequired();
      openAiPanel();
      onAiContext({
        analysis: "请先在左侧填写并保存 DeepSeek API Key，然后再次输入中文运维请求。"
      });
      return;
    }

    aiBusy = true;
    const startedAt = performance.now();

    onStatus("AI 正在生成命令建议...", "connecting");
    onAiThinking({
      active: true,
      request: input,
      message: "正在生成命令..."
    });
    try {
      const suggestion = await aiClient.suggestTerminalCommand({
        userRequest: input,
        output: outputBuffer
      });
      onAiContext({
        suggestion: {
          explanation: suggestion.explanation,
          riskNote: [
            suggestion.riskNote || "待确认：执行前请检查命令目标和参数。",
            suggestion.interactiveNote || ""
          ]
            .filter(Boolean)
            .join("\n")
        }
      });
      openAiPanel();

      const command = await showCommandDialog(suggestion);
      if (!command) {
        await recordAiSuggestionHistory({ suggestion, userRequest: input, outcome: "cancelled" });
        onStatus("\u5df2\u53d6\u6d88 AI \u5efa\u8bae\u547d\u4ee4", connectionState());
        focusTerminal();
        return;
      }

      await sendTerminalData(`${command}\r`);
      await recordAiSuggestionHistory({
        suggestion: { ...suggestion, command },
        userRequest: input,
        outcome: "executed"
      });
      onStatus("已发送 AI 建议命令", connectionState());
    } catch (error) {
      openAiPanel();
      onStatus(`AI 命令建议失败：${error}。请检查 API Key、模型和网络后重试。`, "error");
      onAiContext({
        analysis: `AI 命令建议失败：${error}`,
        recovery: "请检查 API Key、模型和网络后重试。"
      });
    } finally {
      aiBusy = false;
      onAiThinking({
        active: false,
        request: input,
        elapsed: formatElapsedMs(startedAt)
      });
      focusTerminal();
    }
  }

  function formatElapsedMs(startedAt) {
    const elapsed = Math.max(0, performance.now() - startedAt);
    if (elapsed < 1000) return `${Math.round(elapsed)}ms`;
    return `${(elapsed / 1000).toFixed(1)}s`;
  }

  async function submitCurrentLine() {
    const input = currentLine.trim();
    currentLine = "";
    writeTerminal("\r\n");

    const kind = classifyInput(input);
    if (kind === "empty") return;
    if (kind === "natural-language") {
      await handleNaturalLanguageRequest(input);
      return;
    }
    if (!connected) {
      onStatus("\u8bf7\u5148\u8fde\u63a5 SSH \u4f1a\u8bdd\uff0c\u518d\u53d1\u9001\u547d\u4ee4\u3002", "warning");
      focusTerminal();
      return;
    }
    await sendTerminalData(`${input}\r`);
  }

  async function runCommand(command) {
    const input = command.trim();
    if (!input) {
      onStatus("命令不能为空。", "warning");
      focusTerminal();
      return false;
    }
    if (!connected) {
      onStatus("请先连接 SSH 会话，再执行工具命令。", "warning");
      focusTerminal();
      return false;
    }
    currentLine = "";
    writeTerminal(`${input}\r\n`);
    await sendTerminalData(`${input}\r`);
    onStatus("已发送工具命令", connectionState());
    focusTerminal();
    return true;
  }

  function draftCommand(command) {
    const input = command.trim();
    if (!input) {
      onStatus("命令不能为空。", "warning");
      focusTerminal();
      return false;
    }
    currentLine = input;
    writeTerminal(input);
    onStatus("命令已填入终端。", connectionState());
    focusTerminal();
    return true;
  }

  async function handleTerminalInput(data) {
    if (data === "\u0003") {
      currentLine = "";
      writeTerminal("^C\r\n");
      onStatus("输入已取消", connectionState());
      return;
    }
    if (data === "\r") {
      await submitCurrentLine();
      return;
    }
    if (data === "\u007f" || data === "\b") {
      if (currentLine.length > 0) {
        currentLine = currentLine.slice(0, -1);
        writeTerminal("\b \b");
      }
      return;
    }
    if (data.startsWith("\u001b[")) return;
    if (!/[\u0000-\u001f]/.test(data)) {
      currentLine += data;
      writeTerminal(data);
    }
  }

  function appendTerminalOutput(text) {
    outputBuffer += text;
    writeTerminal(text);
    const cue = detectErrorCue(text);
    if (cue) onAiContext({ errorCue: cue });
  }

  function handleTerminalOutput(payload) {
    if (payload && typeof payload === "object" && "sessionId" in payload) {
      if (payload.sessionId !== activeSessionId) return;
      appendTerminalOutput(payload.data);
      return;
    }
    appendTerminalOutput(String(payload));
  }

  function handleTerminalEnded(payload) {
    if (payload && typeof payload === "object" && "sessionId" in payload) {
      if (payload.sessionId !== activeSessionId) return;
      connected = false;
      onConnectionChange(false);
      onStatus(payload.message || "SSH 会话已结束", "idle");
      onSession("会话已结束", currentTarget || "SSH 会话结束");
      return;
    }
    connected = false;
    onConnectionChange(false);
    onStatus(String(payload), "idle");
  }

  async function connect(config, target) {
    outputBuffer = "";
    currentLine = "";
    activeSessionId = null;
    connected = false;
    onConnectionChange(false);
    currentTarget = target;
    clearTerminal();
    onStatus("正在连接...", "connecting");
    onSession("正在连接", currentTarget);

    const sessionId = await terminalSession.connect(config);
    activeSessionId = sessionId;
    connected = true;
    onConnectionChange(true);
    onStatus("已连接", "connected");
    onServerActiveCount("1 活跃");
    onSession(currentTarget, `${config.host}:${Number(config.port || "22")}`);
    await refreshLocalOperationsMemory();
    focusTerminal();
    return sessionId;
  }

  async function disconnect() {
    await terminalSession.disconnect().catch(() => {});
    connected = false;
    activeSessionId = null;
    onConnectionChange(false);
    onServerActiveCount("0 活跃");
    onStatus("已断开", "idle");
    onSession("未连接", "等待连接 SSH 会话");
    focusTerminal();
  }

  function clearOutput() {
    outputBuffer = "";
    clearTerminal();
    focusTerminal();
  }

  async function refreshLocalOperationsMemory() {
    if (!invokeCommand) return;
    try {
      const memory = await invokeCommand("local_operations_memory_load");
      onRecentConnections(memory.recentConnections || []);
      onAiContext({ history: memory.aiSuggestionHistory || [] });
    } catch {
      onRecentConnections([]);
      onAiContext({ history: [] });
    }
  }

  async function resize(cols, rows) {
    if (connected) {
      await terminalSession.resize(cols, rows).catch(() => {});
    }
  }

  async function analyzeOutput() {
    if (!aiConfigured) {
      onAiContext({
        analysis: "请先在左侧填写并保存 DeepSeek API Key，然后再次分析终端输出。"
      });
      return;
    }
    onAiContext({
      analysis: "正在请求 DeepSeek 分析当前终端输出...",
      errorCue: ""
    });
    try {
      const text = await aiClient.explainTerminalOutput(outputBuffer);
      onAiContext({
        analysis: text,
        recovery: "如需执行后续操作，请用中文在终端输入请求，让 AI 生成一条可确认命令。"
      });
    } catch (error) {
      onAiContext({
        analysis: `AI 分析失败：${error}`,
        recovery: "请检查 API Key、模型和网络后重试。"
      });
    }
  }

  return {
    connect,
    disconnect,
    clearOutput,
    handleNaturalLanguageRequest,
    handleTerminalInput,
    handleTerminalOutput,
    handleTerminalEnded,
    refreshLocalOperationsMemory,
    resize,
    analyzeOutput,
    runCommand,
    draftCommand,
    setAiConfigured(value) {
      aiConfigured = Boolean(value);
    },
    setCurrentTarget(value) {
      currentTarget = value;
    },
    isConnected() {
      return connected;
    },
    currentConnectionState: connectionState,
    currentTarget() {
      return currentTarget;
    },
    outputBuffer() {
      return outputBuffer;
    }
  };
}
