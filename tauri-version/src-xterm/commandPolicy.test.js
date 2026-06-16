import assert from "node:assert/strict";
import test from "node:test";
import { classifyTerminalInput } from "./commandPolicy.js";

test("Chinese input is a natural-language operations request", () => {
  assert.equal(classifyTerminalInput("帮我看一下 nginx 状态"), "natural-language");
});

test("short Chinese confirmation words are not AI requests", () => {
  assert.equal(classifyTerminalInput("\u662f"), "shell-command");
  assert.equal(classifyTerminalInput("\u786e\u8ba4"), "shell-command");
  assert.equal(classifyTerminalInput("\u53d6\u6d88"), "shell-command");
});

test("non-Chinese input is a direct shell command", () => {
  assert.equal(classifyTerminalInput("systemctl status nginx"), "shell-command");
});

test("empty input is ignored", () => {
  assert.equal(classifyTerminalInput("   "), "empty");
});
