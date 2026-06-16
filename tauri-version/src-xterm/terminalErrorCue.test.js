import assert from "node:assert/strict";
import test from "node:test";
import { detectTerminalErrorCue } from "./terminalErrorCue.js";

test("detects obvious terminal errors without producing analysis text", () => {
  assert.equal(detectTerminalErrorCue("nginx: command not found"), "发现可能错误，可手动分析。");
  assert.equal(detectTerminalErrorCue("Permission denied (publickey)."), "发现可能错误，可手动分析。");
});

test("does not cue on normal terminal output", () => {
  assert.equal(detectTerminalErrorCue("load average: 0.10, 0.20, 0.30"), "");
});
