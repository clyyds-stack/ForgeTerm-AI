import assert from "node:assert/strict";
import test from "node:test";
import { createCommandDialogView } from "./commandDialogView.js";

test("command dialog view keeps final confirmation minimal", () => {
  assert.deepEqual(
    createCommandDialogView({
      command: " systemctl status nginx --no-pager ",
      explanation: " 查看 nginx 状态 ",
      riskNote: "低风险：只读状态查询。",
      riskLevel: "low",
      longContext: "这段长上下文应该留在右侧 AI 面板"
    }),
    {
      command: "systemctl status nginx --no-pager",
      explanation: "查看 nginx 状态",
      riskNote: "低风险：只读状态查询。",
      riskLevel: "low"
    }
  );
});
