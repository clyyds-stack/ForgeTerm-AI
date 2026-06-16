import assert from "node:assert/strict";
import test from "node:test";
import { renderTerminalLayout } from "./terminalLayout.js";

function renderHtml() {
  const app = { innerHTML: "" };
  renderTerminalLayout(app);
  return app.innerHTML;
}

test("terminal layout does not render demo servers or demo sessions", () => {
  const html = renderHtml();

  assert.equal(html.includes("演示"), false);
  assert.equal(html.includes("边缘节点-01"), false);
  assert.equal(html.includes("接口沙箱"), false);
  assert.equal(html.includes("203.0.113.12"), false);
  assert.equal(html.includes("198.51.100.24"), false);
  assert.equal(html.includes("data-server-username=\"demo\""), false);
});

test("terminal layout starts from real empty connection state", () => {
  const html = renderHtml();

  assert.equal(html.includes("服务器列表"), true);
  assert.equal(html.includes("暂无服务器"), true);
  assert.equal(html.includes("最近连接"), false);
  assert.equal(html.includes("暂无最近连接"), false);
  assert.equal(html.includes("未连接"), true);
  assert.equal(html.includes("等待连接 SSH 会话"), true);
});

test("terminal sidebar moves server creation into a side drawer", () => {
  const html = renderHtml();

  assert.equal(html.includes('class="server-config-panel"'), false);
  assert.equal(html.includes('class="server-add-row"'), false);
  assert.equal(html.includes('id="openServerDrawer"'), true);
  assert.equal(html.includes('class="server-add-button"'), false);
  assert.equal(html.includes('id="serverDrawer"'), true);
  assert.equal(html.includes('id="serverName"'), true);
  assert.equal(html.includes('id="serverHost"'), true);
  assert.equal(html.includes('id="serverUsername"'), true);
  assert.equal(html.includes('id="serverPassword"'), true);
  assert.equal(html.includes('id="saveServer"'), true);
  assert.equal(html.includes('id="connect"'), false);
  assert.equal(html.includes('id="disconnect"'), false);
  assert.equal(html.includes('data-action="add-server"><span>＋</span><span>添加服务器</span>'), false);
});

test("terminal layout includes server delete confirmation dialog", () => {
  const html = renderHtml();

  assert.equal(html.includes('id="deleteServerDialog"'), true);
  assert.equal(html.includes('id="deleteServerDialogText"'), true);
  assert.equal(html.includes('id="deleteServerCancel"'), true);
  assert.equal(html.includes('id="deleteServerConfirm"'), true);
});

test("terminal layout includes actionable operation tools", () => {
  const html = renderHtml();

  assert.equal(html.includes('id="toolPanel"'), true);
  assert.equal(html.includes('id="quickCommandTool"'), true);
  assert.equal(html.includes('id="sftpTool"'), true);
  assert.equal(html.includes('id="tunnelTool"'), true);
  assert.equal(html.includes('id="snippetTool"'), true);
  assert.equal(html.includes('id="executeToolCommand"'), true);
});

test("terminal layout opens file manager by default", () => {
  const html = renderHtml();

  assert.equal(html.includes('<section class="tool-panel" id="toolPanel">'), true);
  assert.equal(html.includes('<div class="file-manager" id="sftpTool">'), true);
  assert.equal(html.includes('<div class="context-label" id="toolPanelTitle">文件管理</div>'), true);
  assert.equal(html.includes("<span>服务器状态</span>"), false);
});

test("terminal layout labels file action as file management", () => {
  const html = renderHtml();

  assert.equal(html.includes("文件管理"), true);
  assert.equal(html.includes('id="fileServerTitle"'), true);
  assert.equal(html.includes('id="remoteFileTree"'), true);
  assert.equal(html.includes('id="refreshRemoteFiles"'), true);
  assert.equal(html.includes('id="remotePathInput"'), false);
  assert.equal(html.includes('id="remoteFileList"'), false);
  assert.equal(html.includes("文件传输"), false);
});

test("terminal layout includes sidebar server metrics", () => {
  const html = renderHtml();

  assert.equal(html.includes('id="serverMetrics"'), true);
  assert.equal(html.includes('id="currentServerName"'), true);
  assert.equal(html.includes('id="currentServerTarget"'), true);
  assert.equal(html.includes('id="serverSearch"'), true);
  assert.equal(html.includes('id="metricCpuBar"'), true);
  assert.equal(html.includes('id="metricMemoryBar"'), true);
  assert.equal(html.includes('id="metricDiskBar"'), true);
  assert.equal(html.includes('id="metricTx"'), true);
  assert.equal(html.includes('id="metricRx"'), true);
  assert.equal(html.includes('role="progressbar"'), true);
  assert.equal(html.includes('aria-valuemax="100"'), true);
});

test("terminal layout does not depend on legacy host input", () => {
  const html = renderHtml();

  assert.equal(html.includes('id="host"'), false);
});
