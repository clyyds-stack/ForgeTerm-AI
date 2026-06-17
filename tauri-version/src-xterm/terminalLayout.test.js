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

  assert.equal(html.includes("203.0.113.12"), false);
  assert.equal(html.includes("198.51.100.24"), false);
  assert.equal(html.includes('data-server-username="demo"'), false);
});

test("terminal layout starts from real empty connection state", () => {
  const html = renderHtml();

  assert.equal(html.includes('id="serverList"'), true);
  assert.equal(html.includes('id="serverSavedCount"'), true);
  assert.equal(html.includes('id="serverActiveCount"'), true);
  assert.equal(html.includes("recentConnections"), false);
});

test("terminal sidebar moves server creation into a side drawer", () => {
  const html = renderHtml();

  assert.equal(html.includes('class="server-config-panel"'), false);
  assert.equal(html.includes('class="server-add-row"'), false);
  assert.equal(html.includes('id="openServerDrawer"'), true);
  assert.equal(html.includes('id="serverDrawer"'), true);
  assert.equal(html.includes('id="serverName"'), true);
  assert.equal(html.includes('id="serverHost"'), true);
  assert.equal(html.includes('id="serverUsername"'), true);
  assert.equal(html.includes('id="serverPassword"'), true);
  assert.equal(html.includes('id="saveServer"'), true);
  assert.equal(html.includes('id="connect"'), false);
  assert.equal(html.includes('id="disconnect"'), false);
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
  assert.equal(html.includes('id="quickCommandTool"'), false);
  assert.equal(html.includes('id="sftpTool"'), true);
  assert.equal(html.includes('id="tunnelTool"'), true);
  assert.equal(html.includes('id="executeToolCommand"'), false);
});

test("terminal sidebar keeps only tunnel and AI settings actions", () => {
  const html = renderHtml();

  assert.equal(html.includes('class="sidebar-action" type="button" data-action="quick-command"'), false);
  assert.equal(html.includes('class="sidebar-action" type="button" data-action="open-sftp"'), false);
  assert.equal(html.includes('class="sidebar-action" type="button" data-action="open-snippets"'), false);
  assert.equal(html.includes('class="sidebar-action" type="button" data-action="open-tunnels"'), true);
  assert.equal(html.includes('id="toggleAiConfig"'), true);
  assert.equal(html.includes('<summary data-action="open-sftp">'), false);
});

test("terminal layout keeps file manager docked by default", () => {
  const html = renderHtml();

  assert.equal(html.includes('<section class="tool-panel" id="toolPanel" data-active-tool="sftp">'), true);
  assert.equal(html.includes('<div class="file-manager" id="sftpTool">'), true);
  assert.equal(html.includes('id="toolPanelTitle"'), true);
  assert.equal(html.includes('<summary data-action="open-sftp">'), false);
});

test("terminal layout uses a FinalShell-style remote-first file manager", () => {
  const html = renderHtml();

  assert.equal(html.includes('id="fileServerTitle"'), true);
  assert.equal(html.includes('class="finalshell-file-tabs"'), true);
  assert.equal(html.includes('class="finalshell-file-toolbar"'), true);
  assert.equal(html.includes('class="finalshell-file-manager"'), true);
  assert.equal(html.includes('id="localFileList"'), true);
  assert.equal(html.includes('id="localPlaces"'), true);
  assert.equal(html.includes('id="remoteFileList"'), true);
  assert.equal(html.includes('id="remoteFileTree"'), true);
  assert.equal(html.includes('id="remoteFileActions"'), true);
  assert.equal(html.includes('id="remoteUploadDropzone"'), true);
  assert.equal(html.includes('id="localPathInput"'), true);
  assert.equal(html.includes('Windows 主页'), true);
  assert.equal(html.includes('id="remotePathInput"'), true);
  assert.equal(html.includes('id="refreshRemoteFiles"'), true);
  assert.equal(html.includes('id="refreshLocalFiles"'), true);
  assert.equal(html.includes('id="uploadSelectedFile"'), true);
  assert.equal(html.includes('id="downloadSelectedFile"'), true);
  assert.equal(html.includes('id="syncFilePanels"'), true);
  assert.equal(html.includes('id="transferToast"'), true);
  assert.equal(html.includes('id="transferQueueList"'), false);
  assert.equal(html.includes("<span>修改时间</span>"), true);
  assert.equal(html.includes("<span>权限</span>"), true);
  assert.equal(html.includes("<span>用户/组</span>"), true);
  assert.equal(html.includes('class="dual-file-manager"'), false);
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
