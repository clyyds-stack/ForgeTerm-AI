import assert from "node:assert/strict";
import test from "node:test";
import { createAiThinkingView } from "./aiThinkingView.js";

test("AI thinking view is hidden with stable default text when inactive", () => {
  assert.deepEqual(createAiThinkingView({ active: false, request: "扫描硬盘" }), {
    hidden: true,
    text: "正在生成命令..."
  });
});

test("AI thinking view shows default message with the current request", () => {
  assert.deepEqual(createAiThinkingView({ active: true, request: "扫描硬盘" }), {
    hidden: false,
    text: "正在生成命令...：扫描硬盘"
  });
});

test("AI thinking view preserves a custom message", () => {
  assert.deepEqual(createAiThinkingView({ active: true, message: "正在分析终端输出...", request: "检查 nginx" }), {
    hidden: false,
    text: "正在分析终端输出...：检查 nginx"
  });
});

test("AI thinking view compacts long requests before rendering", () => {
  const view = createAiThinkingView({
    active: true,
    request:
      "帮我检查当前服务器上所有磁盘、分区、挂载点和文件系统容量，并给出一条安全的只读命令，要求不要修改任何数据，也不要启动交互式程序。".repeat(
        3
      )
  });

  assert.equal(view.hidden, false);
  assert.equal(view.text.length <= 106, true);
  assert.equal(view.text.endsWith("…"), true);
});
