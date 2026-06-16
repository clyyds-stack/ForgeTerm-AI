import assert from "node:assert/strict";
import test from "node:test";
import { createAiContextPanelState } from "./aiContextPanelView.js";

test("AI context panel has a stable empty state", () => {
  assert.deepEqual(createAiContextPanelState(), {
    hasActivity: false,
    suggestionContext: "暂无命令建议。",
    riskNote: "暂无风险提示。",
    analysis: "暂无输出分析。",
    recovery: "暂无恢复建议。",
    errorCue: "",
    history: []
  });
});

test("AI context panel separates suggestion, risk, analysis, recovery, cue and history", () => {
  const state = createAiContextPanelState({
    suggestion: {
      explanation: "查看 nginx 服务状态，不会修改服务器。",
      riskNote: "低风险：只读状态查询。"
    },
    analysis: "服务当前 active。",
    recovery: "如果服务异常，再查看 journalctl 日志。",
    errorCue: "发现可能错误，可分析。",
    history: [{ command: "systemctl status nginx --no-pager" }]
  });

  assert.equal(state.hasActivity, true);
  assert.equal(state.suggestionContext, "查看 nginx 服务状态，不会修改服务器。");
  assert.equal(state.riskNote, "低风险：只读状态查询。");
  assert.equal(state.analysis, "服务当前 active。");
  assert.equal(state.recovery, "如果服务异常，再查看 journalctl 日志。");
  assert.equal(state.errorCue, "发现可能错误，可分析。");
  assert.equal(state.history.length, 1);
});
