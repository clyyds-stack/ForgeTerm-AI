import { Terminal } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import { createAiClient } from "./aiClient.js";
import { createTerminalAdapter } from "./terminalAdapter.js";
import { renderTerminalLayout } from "./terminalLayout.js";
import { createTerminalSession } from "./terminalSession.js";
import { createAiConfigurationSummary } from "./aiConfigurationView.js";
import { createAiContextPanelState } from "./aiContextPanelView.js";
import { createAiThinkingView } from "./aiThinkingView.js";
import { createCommandDialogView } from "./commandDialogView.js";
import { createTerminalWorkspaceRuntime } from "./terminalWorkspaceRuntime.js";
import { getCurrentWindow } from "@tauri-apps/api/window";
import "@xterm/xterm/css/xterm.css";
import "./style.css";

const currentWindow = getCurrentWindow();

function getAppWindow() {
  return currentWindow;
}

const { invokeCommand, listenEvent } = createTerminalAdapter(window);
const aiClient = createAiClient(invokeCommand);
const terminalSession = createTerminalSession(invokeCommand);

const app = document.querySelector("#app");
renderTerminalLayout(app);

const terminalElement = document.querySelector("#terminal");
const term = new Terminal({
  cursorBlink: true,
  convertEol: true,
  fontFamily: "Cascadia Mono, Consolas, 'Microsoft YaHei UI', monospace",
  fontSize: 15,
  lineHeight: 1.18,
  theme: {
    background: "#000000",
    foreground: "#d7f9df",
    cursor: "#22ff88",
    selectionBackground: "#155e3b",
    black: "#000000",
    red: "#ff5c57",
    green: "#5af78e",
    yellow: "#f3f99d",
    blue: "#57c7ff",
    magenta: "#ff6ac1",
    cyan: "#9aedfe",
    white: "#f1f5f9",
    brightBlack: "#686868",
    brightGreen: "#9cffb5"
  },
  allowProposedApi: true,
  scrollback: 10000
});
const fit = new FitAddon();
term.loadAddon(fit);
term.open(terminalElement);
fit.fit();

let aiContextState = {};
let runtime = null;
let serverListState = {
  connections: [],
  query: "",
  selectedKey: ""
};
const FILE_RENDER_LIMIT = 500;
const WINDOWS_HOME_PATH = "windows://home";
const fileManagerState = {
  localPath: WINDOWS_HOME_PATH,
  localPlaces: [],
  remotePath: "/",
  selectedLocal: null,
  selectedRemote: null,
  localEntries: [],
  remoteEntries: []
};

function value(id) {
  return document.querySelector(`#${id}`)?.value.trim() || "";
}

function setValue(id, nextValue) {
  const element = document.querySelector(`#${id}`);
  if (element) element.value = nextValue;
}

function setText(selector, nextValue) {
  const element = document.querySelector(selector);
  if (element) element.textContent = nextValue;
}

function setElementNote(element, text) {
  if (!element) return;
  const note = document.createElement("div");
  note.className = "empty-note";
  note.textContent = text;
  element.replaceChildren(note);
}

function setMetricBar(selector, percent) {
  const element = document.querySelector(selector);
  if (!element) return;
  const value = Math.round(Math.max(0, Math.min(100, percent)));
  element.style.width = `${value}%`;
  const progress = element.closest(".metric-bar");
  progress?.setAttribute("aria-valuenow", String(value));
}

function connectionState() {
  return runtime?.currentConnectionState() || "idle";
}

function setStatus(text, state = connectionState()) {
  document.querySelector("#status").textContent = text;
  document.querySelector("#statusDot").dataset.state = state;
}

function setSession(title, subtitle) {
  document.querySelector("#sessionTitle").textContent = title;
  document.querySelector("#sessionSubtitle").textContent = subtitle;
}

function setCurrentServerSummary(title = "未连接", target = "连接后显示实时状态") {
  setText("#currentServerName", title);
  setText("#currentServerTarget", target);
  setText("#fileServerTitle", target === "连接后显示实时状态" ? "未连接服务器" : target);
  setText("#fileServerSubtitle", target === "连接后显示实时状态" ? "左本地，右远程，适合上传、下载和同步" : "Ubuntu - SSH");
}

function setAiConfigExpanded(expanded) {
  document.querySelector("#aiConfigDetails").hidden = !expanded;
  document.querySelector("#toggleAiConfig").setAttribute("aria-expanded", String(expanded));
}

function updateAiConfigurationSummary(settings) {
  const summary = createAiConfigurationSummary(settings);
  const apiStatus = document.querySelector("#apiStatus");
  apiStatus.textContent = summary.label;
  apiStatus.classList.toggle("enabled", summary.state === "enabled");
  document.querySelector("#aiConfigModel").textContent = `模型：${summary.model}`;
}

function setBusy(button, busy) {
  button.disabled = busy;
  button.setAttribute("aria-busy", String(busy));
}

function setConnectionControls(isConnected) {
  const connectButton = document.querySelector("#connect");
  const disconnectButton = document.querySelector("#disconnect");
  if (connectButton) connectButton.disabled = isConnected;
  if (disconnectButton) disconnectButton.disabled = !isConnected;
}

function focusAiKeyInput() {
  document.querySelector("#apiKey")?.focus();
}

function submitConnectionForm() {
  document.querySelector("#saveServer")?.click();
}

function setAiPanelOpen(open) {
  document.querySelector("#aiPanel").classList.toggle("open", open);
  document.querySelector("#openAi").setAttribute("aria-expanded", String(open));
  setTimeout(fitTerminal, 80);
}

function openAiPanel() {
  setAiPanelOpen(true);
}

function setServerDrawerOpen(open) {
  const drawer = document.querySelector("#serverDrawer");
  if (!drawer) return;
  drawer.classList.toggle("open", open);
  drawer.setAttribute("aria-hidden", String(!open));
}

function openServerDrawer() {
  setServerDrawerOpen(true);
  document.querySelector("#serverName")?.focus();
}

function closeServerDrawer() {
  setServerDrawerOpen(false);
  focusTerminal();
}

function currentServerTarget() {
  const [targetUser, targetHost] = runtime?.currentTarget()?.split("@") || [];
  const host = value("serverHost") || targetHost || "";
  const username = value("serverUsername") || targetUser || "root";
  return { host, username };
}

async function connectWithServerProfile(connection = {}) {
  const host = connection.host || "";
  const username = connection.username || "root";
  const password = connection.password || "";

  setValue("serverName", connection.name || connection.alias || host || "");
  setValue("serverHost", host);
  setValue("serverUsername", username);
  setValue("serverPassword", password);
  setCurrentServerSummary(connection.name || connection.alias || host || "未命名服务器", `${username}@${host || "host"}`);

  if (!password) {
    setStatus("请输入服务器密码后再连接。", "warning");
    openServerDrawer();
    document.querySelector("#serverPassword")?.focus();
    return;
  }

  await runtime.connect(
    {
      host,
      port: Number(connection.port || 22) || 22,
      username,
      password,
      keyPath: connection.keyPath || "",
      proxyJump: connection.proxyJump || "",
      cols: term.cols,
      rows: term.rows
    },
    `${username}@${host}`
  );
}

function setToolCommand(command) {
  document.querySelector("#toolCommandInput").value = command;
}

function setToolPanelOpen(open) {
  const panel = document.querySelector("#toolPanel");
  if (!panel) return;
  panel.hidden = !open;
  setTimeout(fitTerminal, 80);
}

function showToolPanel(kind, options = {}) {
  const tools = {
    quick: {
      title: "快速命令",
      subtitle: "选择常用诊断命令，填入或直接执行",
      panel: "#quickCommandTool",
      command: "uptime"
    },
    sftp: {
      title: "文件管理",
      subtitle: "浏览当前 SSH 服务器文件目录",
      panel: "#sftpTool",
      command: ""
    },
    tunnel: {
      title: "隧道",
      subtitle: "生成 SSH 端口转发命令",
      panel: "#tunnelTool",
      command: ""
    },
    snippets: {
      title: "命令片段",
      subtitle: "选择常用运维片段，填入或执行",
      panel: "#snippetTool",
      command: "systemctl status nginx --no-pager"
    }
  };
  const config = tools[kind];
  if (!config) return;
  document.querySelector("#toolPanelTitle").textContent = config.title;
  document.querySelector("#toolPanelSubtitle").textContent = config.subtitle;
  document.querySelectorAll("#quickCommandTool, #sftpTool, #tunnelTool, #snippetTool").forEach((panel) => {
    panel.hidden = `#${panel.id}` !== config.panel;
  });
  const toolPanel = document.querySelector("#toolPanel");
  if (toolPanel) toolPanel.dataset.activeTool = kind;
  setToolCommand(config.command);
  setToolPanelOpen(true);
  if (!options.silent) setStatus(`${config.title} 已打开`, connectionState());
}

function quoteShellValue(value) {
  const text = value.trim();
  if (!text) return "";
  if (/^[A-Za-z0-9_./:@-]+$/.test(text)) return text;
  return `'${text.replaceAll("'", "'\\''")}'`;
}

function buildFileTransferCommand(direction = "upload") {
  const { host, username } = currentServerTarget();
  const localPath = quoteShellValue(fileManagerState.selectedLocal?.path || value("localPathInput"));
  const remotePath = quoteShellValue(fileManagerState.selectedRemote?.path || value("remotePathInput"));
  const remote = `${username}@${host || "host"}:${remotePath || "/tmp/file"}`;
  const command = direction === "download" ? `scp ${remote} ${localPath || "."}` : `scp ${localPath || "./file"} ${remote}`;
  setToolCommand(command);
}

function joinRemotePath(basePath, name) {
  if (!basePath || basePath === ".") return name;
  if (basePath === "/") return `/${name}`;
  return `${basePath.replace(/\/$/, "")}/${name}`;
}

function formatFileSize(size) {
  if (!Number.isFinite(size) || size <= 0) return "-";
  if (size < 1024) return `${size} B`;
  if (size < 1024 * 1024) return `${(size / 1024).toFixed(1)} KB`;
  return `${(size / 1024 / 1024).toFixed(1)} MB`;
}
function toNumber(value) {
  const number = Number.parseFloat(value);
  return Number.isFinite(number) ? number : 0;
}

function formatRate(kibPerSecond) {
  const value = toNumber(kibPerSecond);
  if (value >= 1024) return `${(value / 1024).toFixed(1)} MB/s`;
  return `${value.toFixed(1)} KB/s`;
}

function updateServerMetrics(metrics = null) {
  if (!metrics) {
    setText("#metricCpu", "--%");
    setText("#metricMemory", "--");
    setText("#metricDisk", "--");
    setText("#metricTx", "-- KB/s");
    setText("#metricRx", "-- KB/s");
    setMetricBar("#metricCpuBar", 0);
    setMetricBar("#metricMemoryBar", 0);
    setMetricBar("#metricDiskBar", 0);
    return;
  }

  const cpu = toNumber(metrics.cpuUsagePercent);
  const memoryUsed = toNumber(metrics.memoryUsedGib);
  const memoryTotal = toNumber(metrics.memoryTotalGib);
  const diskUsed = toNumber(metrics.diskUsedGib);
  const diskTotal = toNumber(metrics.diskTotalGib);
  const memoryPercent = memoryTotal > 0 ? (memoryUsed / memoryTotal) * 100 : 0;
  const diskPercent = diskTotal > 0 ? (diskUsed / diskTotal) * 100 : 0;

  setText("#metricCpu", `${cpu.toFixed(0)}%`);
  setText("#metricMemory", `${memoryPercent.toFixed(0)}%`);
  setText("#metricDisk", `${diskPercent.toFixed(0)}%`);
  setText("#metricTx", formatRate(metrics.networkTxKibPerSec));
  setText("#metricRx", formatRate(metrics.networkRxKibPerSec));
  setMetricBar("#metricCpuBar", cpu);
  setMetricBar("#metricMemoryBar", memoryPercent);
  setMetricBar("#metricDiskBar", diskPercent);
}

async function refreshServerMetrics() {
  if (!runtime?.isConnected()) {
    updateServerMetrics(null);
    setStatus("未连接，无法读取服务器状态", "warning");
    return;
  }
  setStatus("正在读取服务器状态...", "connecting");
  try {
    const metrics = await invokeCommand("server_metrics_current");
    updateServerMetrics(metrics);
    setStatus("服务器状态已刷新", connectionState());
  } catch (error) {
    setStatus(`读取服务器状态失败：${error}`, "error");
  }
}

function fileEntryIcon(entry) {
  if (entry.kind === "dir") return "▸";
  if (entry.kind === "link") return "↗";
  return "•";
}

function localPathDisplay(path) {
  if (path === WINDOWS_HOME_PATH) return "Windows 主页";
  return path;
}

function entryTargetPath(entry, fallbackPath) {
  return entry.path || entry.modifiedAt || entry.modified_at || fallbackPath;
}

function fileEntryPath(side, basePath, entry) {
  if (side === "local") return entryTargetPath(entry, basePath);
  return joinRemotePath(basePath, entry.name);
}

function sortFileEntries(entries = []) {
  return [...entries].sort((left, right) => {
    const leftDir = left.kind === "dir";
    const rightDir = right.kind === "dir";
    return Number(rightDir) - Number(leftDir) || left.name.localeCompare(right.name);
  });
}

function createFileListRow({ side, entry, path }) {
  const row = document.createElement("button");
  row.type = "button";
  row.className = "file-list-row";
  row.dataset.kind = entry.kind || "file";
  row.classList.toggle("is-selected", fileManagerState[side === "local" ? "selectedLocal" : "selectedRemote"]?.path === path);
  row.setAttribute("aria-label", `${entry.kind === "dir" ? "目录" : "文件"} ${entry.name}`);

  const icon = document.createElement("span");
  icon.className = "file-list-icon";
  icon.textContent = fileEntryIcon(entry);

  const name = document.createElement("span");
  name.className = "file-list-name";
  name.textContent = entry.name;

  const meta = document.createElement("span");
  meta.className = "file-list-meta";
  meta.textContent = entry.kind === "dir" ? "目录" : formatFileSize(entry.size);

  const size = document.createElement("span");
  size.className = "file-list-size";
  size.textContent = entry.kind === "dir" && side === "local" && fileManagerState.localPath === WINDOWS_HOME_PATH
    ? entryTargetPath(entry, path)
    : entry.kind === "dir" ? "-" : formatFileSize(entry.size);

  row.replaceChildren(icon, name, meta, size);
  row.addEventListener("click", async () => {
    if (entry.kind === "dir") {
      if (side === "local") await loadLocalDirectory(entryTargetPath(entry, path));
      if (side === "remote") await loadRemoteDirectory(path);
      return;
    }
    if (side === "local") fileManagerState.selectedLocal = { ...entry, path };
    if (side === "remote") fileManagerState.selectedRemote = { ...entry, path };
    renderFilePanels();
  });
  return row;
}

function renderFilePanel(side) {
  const list = document.querySelector(side === "local" ? "#localFileList" : "#remoteFileList");
  if (!list) return;
  const basePath = side === "local" ? fileManagerState.localPath : fileManagerState.remotePath;
  const entries = side === "local" ? fileManagerState.localEntries : fileManagerState.remoteEntries;
  if (!entries.length) {
    setElementNote(list, "目录为空");
    return;
  }
  const sortedEntries = sortFileEntries(entries);
  const visibleEntries = sortedEntries.slice(0, FILE_RENDER_LIMIT);
  const rows = visibleEntries.map((entry) => createFileListRow({ side, entry, path: fileEntryPath(side, basePath, entry) }));
  if (sortedEntries.length > FILE_RENDER_LIMIT) {
    const note = document.createElement("div");
    note.className = "file-list-limit-note";
    note.textContent = `已显示前 ${FILE_RENDER_LIMIT} 项，请进入子目录或缩小范围。`;
    rows.push(note);
  }
  list.replaceChildren(...rows);
}

function createLocalPlaceButton(entry, selectedPath) {
  const targetPath = entryTargetPath(entry, "");
  const button = document.createElement("button");
  button.type = "button";
  button.className = "local-place";
  button.classList.toggle("is-selected", targetPath === selectedPath || (selectedPath === WINDOWS_HOME_PATH && entry.name === "主页"));
  button.textContent = entry.name;
  button.addEventListener("click", () => loadLocalDirectory(targetPath));
  return button;
}

function renderLocalPlaces() {
  const places = document.querySelector("#localPlaces");
  if (!places) return;
  const homeEntry = { name: "主页", kind: "dir", modifiedAt: WINDOWS_HOME_PATH };
  const entries = [homeEntry, ...fileManagerState.localPlaces];
  places.replaceChildren(...entries.map((entry) => createLocalPlaceButton(entry, fileManagerState.localPath)));
}

function renderFilePanels() {
  setValue("localPathInput", localPathDisplay(fileManagerState.localPath));
  setValue("remotePathInput", fileManagerState.remotePath);
  renderLocalPlaces();
  renderFilePanel("local");
  renderFilePanel("remote");
}

async function loadRemoteDirectory(path = "/", options = {}) {
  const list = document.querySelector("#remoteFileList");
  if (list && !options.keepTree) setElementNote(list, "正在读取远程目录...");
  try {
    const listing = await invokeCommand("remote_directory_list", {
      request: { path }
    });
    fileManagerState.remotePath = listing.path || path;
    fileManagerState.remoteEntries = listing.entries || [];
    fileManagerState.selectedRemote = null;
    renderFilePanels();
    setStatus("文件目录已刷新", connectionState());
  } catch (error) {
    if (list && !options.keepTree) setElementNote(list, `读取失败：${error}`);
    setStatus(`读取文件目录失败：${error}`, "error");
  }
}

async function loadLocalDirectory(path = ".") {
  const list = document.querySelector("#localFileList");
  if (list) setElementNote(list, "正在读取本地目录...");
  try {
    const listing = await invokeCommand("local_directory_list", {
      request: { path }
    });
    fileManagerState.localPath = listing.path || path;
    if ((listing.path || path) === WINDOWS_HOME_PATH) {
      fileManagerState.localPlaces = listing.entries || [];
      fileManagerState.localEntries = listing.entries || [];
    } else {
      fileManagerState.localEntries = listing.entries || [];
    }
    fileManagerState.selectedLocal = null;
    renderFilePanels();
  } catch (error) {
    if (list) setElementNote(list, `读取失败：${error}`);
  }
}
function buildTunnelCommand() {
  const { host, username } = currentServerTarget();
  const localPort = value("tunnelLocalPort") || "8080";
  const remoteHost = value("tunnelRemoteHost") || "127.0.0.1";
  const remotePort = value("tunnelRemotePort") || "80";
  const flag = value("tunnelMode") === "remote" ? "-R" : "-L";
  setToolCommand(`ssh -N ${flag} ${localPort}:${remoteHost}:${remotePort} ${username}@${host || "host"}`);
}

function focusTerminal() {
  terminalElement.querySelector(".xterm-helper-textarea")?.focus();
  term.focus();
}

function setAiThinking(state = {}) {
  const card = document.querySelector("#aiThinkingCard");
  const text = document.querySelector("#aiThinkingText");
  if (!card || !text) return;

  const view = createAiThinkingView(state);
  text.textContent = view.text;
  card.hidden = view.hidden;
}

function updateTerminalSize() {
  document.querySelector("#terminalSize").textContent = `${term.cols} × ${term.rows}`;
}

function fitTerminal() {
  fit.fit();
  updateTerminalSize();
  runtime?.resize(term.cols, term.rows);
}

function showCommandDialog(suggestion) {
  return new Promise((resolve) => {
    const view = createCommandDialogView(suggestion);
    const dialog = document.querySelector("#commandDialog");
    const explanation = document.querySelector("#commandDialogExplanation");
    const risk = document.querySelector("#commandDialogRisk");
    const input = document.querySelector("#commandDialogInput");
    const validation = document.querySelector("#commandDialogValidation");
    const cancel = document.querySelector("#commandDialogCancel");
    const execute = document.querySelector("#commandDialogExecute");
    explanation.textContent = view.explanation;
    risk.textContent = view.riskNote;
    risk.dataset.level = view.riskLevel;
    input.value = view.command;

    const syncValidity = () => {
      const hasCommand = input.value.trim().length > 0;
      execute.disabled = !hasCommand;
      input.setAttribute("aria-invalid", String(!hasCommand));
      validation.hidden = hasCommand;
    };

    const handleInput = () => {
      syncValidity();
    };

    const handleCancel = () => {
      dialog.returnValue = "cancel";
      dialog.close();
    };

    const handleSubmit = (event) => {
      if (!input.value.trim()) {
        event.preventDefault();
        syncValidity();
        input.focus();
      }
    };

    const handleClose = () => {
      dialog.removeEventListener("close", handleClose);
      input.removeEventListener("input", handleInput);
      cancel.removeEventListener("click", handleCancel);
      dialog.querySelector("form").removeEventListener("submit", handleSubmit);
      resolve(dialog.returnValue === "execute" ? input.value.trim() : "");
    };

    input.addEventListener("input", handleInput);
    cancel.addEventListener("click", handleCancel);
    dialog.querySelector("form").addEventListener("submit", handleSubmit);
    dialog.addEventListener("close", handleClose);
    syncValidity();
    dialog.showModal();
    input.focus();
    input.select();
  });
}

function showDeleteServerDialog(connection) {
  return new Promise((resolve) => {
    const dialog = document.querySelector("#deleteServerDialog");
    const text = document.querySelector("#deleteServerDialogText");
    const cancel = document.querySelector("#deleteServerCancel");
    const name = connection.name || connection.alias || connection.host || "未命名服务器";
    const target = `${connection.username || "user"}@${connection.host || "host"}`;

    text.textContent = `${name} · ${target}`;

    const handleCancel = () => {
      dialog.returnValue = "cancel";
      dialog.close();
    };

    const handleClose = () => {
      dialog.removeEventListener("close", handleClose);
      cancel.removeEventListener("click", handleCancel);
      resolve(dialog.returnValue === "delete");
    };

    cancel.addEventListener("click", handleCancel);
    dialog.addEventListener("close", handleClose);
    dialog.showModal();
    document.querySelector("#deleteServerConfirm")?.focus();
  });
}

async function deleteServer(connection, index) {
  const confirmed = await showDeleteServerDialog(connection);
  if (!confirmed) {
    focusTerminal();
    return;
  }

  const memory = await invokeCommand("server_profile_delete", {
    request: {
      host: connection.host || "",
      port: connection.port || 22,
      username: connection.username || "",
      index
    }
  });
  renderServerList(memory.recentConnections || []);
  setStatus("服务器已删除。", connectionState());
  focusTerminal();
}

function serverProfileKey(connection = {}, index = 0) {
  return [connection.host || "", connection.port || 22, connection.username || "", index].join("|");
}

function serverProfileMatches(connection = {}, query = "") {
  const normalized = query.trim().toLowerCase();
  if (!normalized) return true;
  return [connection.name, connection.alias, connection.host, connection.username]
    .filter(Boolean)
    .some((part) => String(part).toLowerCase().includes(normalized));
}

function renderServerList(connections = []) {
  serverListState.connections = connections;
  const filteredConnections = connections
    .map((connection, index) => ({ connection, index }))
    .filter(({ connection }) => serverProfileMatches(connection, serverListState.query));

  setText("#serverSavedCount", `${connections.length} 已保存`);
  setText("#serverListCount", serverListState.query ? `${filteredConnections.length}/${connections.length}` : String(connections.length));
  const list = document.querySelector("#serverList");
  if (!list) return;
  if (!connections.length) {
    list.innerHTML = '<div class="empty-note">暂无服务器</div>';
    return;
  }
  if (!filteredConnections.length) {
    list.innerHTML = '<div class="empty-note">没有匹配的服务器</div>';
    return;
  }

  list.replaceChildren(
    ...filteredConnections.map(({ connection, index }) => {
      const profileKey = serverProfileKey(connection, index);
      const button = document.createElement("div");
      button.className = "server-list-item";
      button.classList.toggle("is-selected", serverListState.selectedKey === profileKey);
      button.setAttribute("role", "button");
      button.setAttribute("tabindex", "0");
      button.setAttribute("aria-current", serverListState.selectedKey === profileKey ? "true" : "false");

      const icon = document.createElement("span");
      icon.className = "server-list-icon";
      icon.setAttribute("aria-hidden", "true");
      icon.textContent = "▣";

      const copy = document.createElement("span");
      copy.className = "server-list-copy";

      const name = document.createElement("span");
      name.className = "server-list-name";
      name.textContent = connection.name || connection.alias || connection.host || "未命名服务器";

      const target = document.createElement("span");
      target.className = "server-list-target";
      target.textContent = `${connection.username || "user"}@${connection.host || "host"}`;

      const connectButton = document.createElement("button");
      connectButton.type = "button";
      connectButton.className = "server-list-connect";
      connectButton.textContent = "≋";
      connectButton.setAttribute("aria-label", `连接 ${connection.name || connection.host || "服务器"}`);
      connectButton.addEventListener("click", async (event) => {
        event.preventDefault();
        event.stopPropagation();
        try {
          await connectWithServerProfile(connection);
        } catch (error) {
          setStatus(`连接服务器失败：${error}`, "error");
        }
      });

      const deleteButton = document.createElement("button");
      deleteButton.type = "button";
      deleteButton.className = "server-list-delete";
      deleteButton.title = "删除服务器";
      deleteButton.setAttribute("aria-label", `删除 ${connection.name || connection.host || "服务器"}`);
      deleteButton.textContent = "×";
      deleteButton.addEventListener("click", async (event) => {
        event.preventDefault();
        event.stopPropagation();
        try {
          await deleteServer(connection, index);
        } catch (error) {
          setStatus(`删除服务器失败：${error}`, "error");
        }
      });

      copy.replaceChildren(name, target);
      button.replaceChildren(icon, copy, connectButton, deleteButton);
      button.addEventListener("click", () => {
        serverListState.selectedKey = profileKey;
        document.querySelectorAll(".server-list-item").forEach((item) => {
          item.classList.toggle("is-selected", item === button);
          item.setAttribute("aria-current", item === button ? "true" : "false");
        });
        setValue("serverName", connection.name || connection.alias || connection.host || "");
        setValue("serverHost", connection.host || "");
        setValue("serverUsername", connection.username || "");
        setValue("serverPassword", connection.password || "");
        setCurrentServerSummary(connection.name || connection.alias || connection.host || "未命名服务器", `${connection.username || "user"}@${connection.host || "host"}`);
        setStatus("已选中服务器，可点击连接图标连接。", connectionState());
      });
      button.addEventListener("keydown", (event) => {
        if (event.key !== "Enter" && event.key !== " ") return;
        event.preventDefault();
        button.click();
      });
      return button;
    })
  );
}

function updateAiContextPanel(stateInput = {}) {
  aiContextState = { ...aiContextState, ...stateInput };
  const state = createAiContextPanelState(aiContextState);
  document.querySelector("#aiSuggestionContext").textContent = state.suggestionContext;
  document.querySelector("#aiRiskNote").textContent = state.riskNote;
  document.querySelector("#aiText").textContent = state.analysis;
  document.querySelector("#aiRecoveryText").textContent = state.recovery;

  const cue = document.querySelector("#aiErrorCue");
  cue.hidden = !state.errorCue;
  document.querySelector("#aiErrorCueText").textContent = state.errorCue;

  const history = document.querySelector("#aiSuggestionHistory");
  if (!state.history.length) {
    setElementNote(history, "暂无 AI 建议历史");
    return;
  }
  history.replaceChildren(
    ...state.history.map((entry) => {
      const item = document.createElement("div");
      item.className = "history-item";
      item.innerHTML = `
        <div class="history-command">${entry.command}</div>
        <div class="history-meta">${entry.outcome || "recorded"} · ${entry.riskLevel || "unknown"} · ${entry.connectionTarget || "未连接"}</div>
      `;
      return item;
    })
  );
}

runtime = createTerminalWorkspaceRuntime({
  aiClient,
  terminalSession,
  invokeCommand,
  showCommandDialog,
  writeTerminal: (data) => term.write(data),
  clearTerminal: () => term.clear(),
  onStatus: setStatus,
  onSession: setSession,
  onServerActiveCount: (count) => setText("#serverActiveCount", count),
  onRecentConnections: renderServerList,
  onAiContext: updateAiContextPanel,
  onConnectionChange: (isConnected) => {
    setConnectionControls(isConnected);
    if (isConnected) {
      setCurrentServerSummary("已连接", runtime.currentTarget());
      refreshServerMetrics();
      loadRemoteDirectory("/");
    } else {
      setCurrentServerSummary();
      updateServerMetrics(null);
      fileManagerState.remoteEntries = [];
      fileManagerState.selectedRemote = null;
      renderFilePanels();
    }
  },
  onAiConfigRequired: () => {
    setAiConfigExpanded(true);
    focusAiKeyInput();
  },
  onAiThinking: setAiThinking,
  openAiPanel,
  focusTerminal
});

terminalElement.addEventListener("mousedown", focusTerminal);
terminalElement.addEventListener("touchstart", focusTerminal);

term.onData(async (data) => {
  await runtime.handleTerminalInput(data);
});

window.addEventListener("resize", fitTerminal);

await listenEvent("terminal-output", (event) => {
  runtime.handleTerminalOutput(event.payload);
});

await listenEvent("terminal-ended", (event) => {
  runtime.handleTerminalEnded(event.payload);
});


document.querySelector(".server-drawer-form")?.addEventListener("keydown", (event) => {
  if (event.key !== "Enter") return;
  if (event.target.closest("textarea")) return;
  event.preventDefault();
  submitConnectionForm();
});

document.querySelector("#saveServer").addEventListener("click", async (event) => {
  const button = event.currentTarget;
  setBusy(button, true);
  try {
    const memory = await invokeCommand("server_profile_save", {
      request: {
        name: value("serverName"),
        host: value("serverHost"),
        port: 22,
        username: value("serverUsername"),
        password: value("serverPassword")
      }
    });
    renderServerList(memory.recentConnections || []);
    setStatus("服务器已保存到列表。", connectionState());
    closeServerDrawer();
  } catch (error) {
    setStatus(`保存服务器失败：${error}`, "error");
  } finally {
    setBusy(button, false);
  }
});

document.querySelector("#clear").addEventListener("click", () => {
  runtime.clearOutput();
});

document.querySelector("#copyStatus").addEventListener("click", () => {
  const status = runtime.isConnected() ? `\u5df2\u8fde\u63a5\uff1a${runtime.currentTarget()}` : "\u672a\u8fde\u63a5";
  setStatus(status, connectionState());
  focusTerminal();
});

function bindWindowDrag(element) {
  element?.addEventListener("mousedown", async (event) => {
    if (event.button !== 0) return;
    if (event.target.closest("button, input, select, textarea, a, summary")) return;
    await getAppWindow().startDragging();
  });
}

bindWindowDrag(document.querySelector(".titlebar-shell"));
bindWindowDrag(document.querySelector(".titlebar-left"));
bindWindowDrag(document.querySelector(".titlebar-drag-region"));

document.querySelector("#minimizeWindow").addEventListener("click", async () => {
  try {
    const appWindow = await getAppWindow();
    await appWindow.minimize();
  } catch (error) {
    setStatus(`最小化失败：${error}`, "error");
  }
});

document.querySelector("#maximizeWindow").addEventListener("click", async () => {
  try {
    const appWindow = await getAppWindow();
    if (await appWindow.isMaximized()) {
      await appWindow.unmaximize();
    } else {
      await appWindow.maximize();
    }
    setTimeout(fitTerminal, 120);
  } catch (error) {
    setStatus(`最大化失败：${error}`, "error");
  }
});

document.querySelector("#closeWindow").addEventListener("click", async () => {
  try {
    const appWindow = await getAppWindow();
    await appWindow.close();
  } catch (error) {
    setStatus(`关闭失败：${error}`, "error");
  }
});

document.querySelector("#toggleSidebar").addEventListener("click", (event) => {
  const collapsed = document.querySelector("#app").classList.toggle("sidebar-collapsed");
  event.currentTarget.setAttribute("aria-expanded", String(!collapsed));
  setTimeout(fitTerminal, 80);
});

document.querySelector("#openServerDrawer")?.addEventListener("click", (event) => {
  event.stopPropagation();
  prepareNewServer();
});

document.querySelector("#closeServerDrawer")?.addEventListener("click", closeServerDrawer);

document.querySelector("#serverSearch")?.addEventListener("input", (event) => {
  serverListState.query = event.currentTarget.value;
  renderServerList(serverListState.connections);
});

function prepareNewServer() {
  setValue("serverName", "");
  setValue("serverHost", "");
  setValue("serverUsername", "");
  setValue("serverPassword", "");
  setSession("新建服务器", "填写 SSH 连接信息");
  setStatus("请填写主机、用户和凭据后连接。", "idle");
  openServerDrawer();
}

document.querySelector("#closeToolPanel")?.addEventListener("click", () => {
  setToolPanelOpen(false);
  focusTerminal();
});

document.querySelectorAll("[data-tool-command]").forEach((button) => {
  button.addEventListener("click", (event) => {
    setToolCommand(event.currentTarget.dataset.toolCommand || "");
    document.querySelector("#toolCommandInput")?.focus();
  });
});

document.querySelector("#refreshRemoteFiles")?.addEventListener("click", () => {
  loadRemoteDirectory(value("remotePathInput") || fileManagerState.remotePath || "/");
});
document.querySelector("#refreshLocalFiles")?.addEventListener("click", () => {
  loadLocalDirectory(fileManagerState.localPath || WINDOWS_HOME_PATH);
});
document.querySelector("#localPathInput")?.addEventListener("keydown", (event) => {
  if (event.key === "Enter") loadLocalDirectory(value("localPathInput") || fileManagerState.localPath || WINDOWS_HOME_PATH);
});
document.querySelector("#remotePathInput")?.addEventListener("keydown", (event) => {
  if (event.key === "Enter") loadRemoteDirectory(value("remotePathInput") || "/");
});
document.querySelector("#uploadSelectedFile")?.addEventListener("click", () => buildFileTransferCommand("upload"));
document.querySelector("#downloadSelectedFile")?.addEventListener("click", () => buildFileTransferCommand("download"));
document.querySelector("#syncFilePanels")?.addEventListener("click", () => {
  const { host, username } = currentServerTarget();
  const localPath = quoteShellValue(value("localPathInput") || fileManagerState.localPath || ".");
  const remotePath = quoteShellValue(value("remotePathInput") || fileManagerState.remotePath || "/");
  setToolCommand(`rsync -av ${localPath}/ ${username}@${host || "host"}:${remotePath}/`);
  setStatus("已生成同步命令；如需删除远程多余文件，请手动追加 --delete 并确认风险。", "warning");
});
document.querySelector("#buildTunnelCommand")?.addEventListener("click", buildTunnelCommand);

document.querySelector("#insertToolCommand")?.addEventListener("click", () => {
  const command = value("toolCommandInput");
  if (runtime.draftCommand(command)) setToolPanelOpen(false);
});

document.querySelector("#executeToolCommand")?.addEventListener("click", async () => {
  const command = value("toolCommandInput");
  if (await runtime.runCommand(command)) setToolPanelOpen(false);
});

window.addEventListener("keydown", (event) => {
  if (!(event.ctrlKey || event.metaKey) || event.key.toLowerCase() !== "k") return;
  event.preventDefault();
  showToolPanel("quick");
});

document.querySelectorAll('[data-action="quick-command"], [data-action="open-sftp"], [data-action="open-tunnels"], [data-action="open-snippets"]').forEach((button) => {
  button.addEventListener(
    "click",
    (event) => {
      const action = event.currentTarget.dataset.action;
      event.preventDefault();
      event.stopImmediatePropagation();
      if (action === "quick-command") {
        showToolPanel("quick");
        return;
      }
      if (action === "open-sftp") {
        showToolPanel("sftp");
        loadRemoteDirectory("/");
        return;
      }
      if (action === "open-tunnels") {
        showToolPanel("tunnel");
        buildTunnelCommand();
        return;
      }
      showToolPanel("snippets");
    },
    true
  );
});

document.querySelectorAll('[data-action="refresh-status"]').forEach((button) => {
  button.addEventListener(
    "click",
    (event) => {
      event.preventDefault();
      event.stopImmediatePropagation();
      refreshServerMetrics();
    },
    true
  );
});

showToolPanel("sftp", { silent: true });
loadLocalDirectory(fileManagerState.localPath);

function showFeatureNotice(featureName, recovery = "该功能界面已预留，后续会接入真实后端能力。") {
  openAiPanel();
  updateAiContextPanel({
    analysis: `${featureName} 功能入口已响应。`,
    recovery
  });
  setStatus(`${featureName} 功能入口已响应`, connectionState());
  focusTerminal();
}

document.querySelectorAll("[data-action]").forEach((button) => {
  button.addEventListener("click", (event) => {
    const action = event.currentTarget.dataset.action;
    if (action === "add-server" || action === "new-session") {
      prepareNewServer();
      return;
    }
    if (action === "quick-command") {
      setStatus("请在终端输入命令或中文运维请求。", connectionState());
      focusTerminal();
      return;
    }
    if (action === "open-sftp") {
      showFeatureNotice("文件管理", "双栏文件管理已展开。当前可浏览本地和远程目录，并生成上传、下载、同步命令。");
      return;
    }
    if (action === "open-tunnels") {
      showFeatureNotice("隧道", "隧道入口已响应。后续可接入本地转发、远程转发和动态代理配置。");
      return;
    }
    if (action === "open-snippets") {
      showFeatureNotice("命令片段", "命令片段入口已响应。后续可接入常用命令模板和一键填充。");
      return;
    }
    if (action === "refresh-status") {
      setStatus(runtime.isConnected() ? "\u5df2\u5237\u65b0\u670d\u52a1\u5668\u72b6\u6001\u5165\u53e3" : "\u672a\u8fde\u63a5\uff0c\u65e0\u6cd5\u8bfb\u53d6\u670d\u52a1\u5668\u72b6\u6001", runtime.isConnected() ? "connected" : "warning");
    }
  });
});

document.querySelector("#toggleAiConfig").addEventListener("click", () => {
  const details = document.querySelector("#aiConfigDetails");
  setAiConfigExpanded(details.hidden);
});

document.querySelector("#saveApi").addEventListener("click", async (event) => {
  const button = event.currentTarget;
  setBusy(button, true);
  try {
    const settings = await aiClient.saveSettings({
      apiKey: value("apiKey"),
      model: value("model")
    });
    document.querySelector("#apiKey").value = "";
    runtime.setAiConfigured(settings.configured);
    document.querySelector("#model").value = settings.model;
    updateAiConfigurationSummary(settings);
    if (settings.configured) setAiConfigExpanded(false);
    setStatus(settings.configured ? "DeepSeek API \u5df2\u4fdd\u5b58" : "DeepSeek API \u672a\u542f\u7528\u3002\u8bf7\u586b\u5199 API Key \u540e\u4fdd\u5b58\u3002", settings.configured ? "connected" : "warning");
  } catch (error) {
    document.querySelector("#apiStatus").textContent = `保存失败：${error}`;
    setStatus(`API 保存失败：${error}。请检查 Key 和网络后重试。`, "error");
  } finally {
    setBusy(button, false);
  }
});

document.querySelector("#clearApi").addEventListener("click", async () => {
  document.querySelector("#apiKey").value = "";
  const settings = await aiClient.saveSettings({
    apiKey: "",
    model: value("model")
  });
  runtime.setAiConfigured(settings.configured);
  updateAiConfigurationSummary(settings);
  setAiConfigExpanded(true);
  setStatus("DeepSeek API Key 已清除", "warning");
});

document.querySelector("#openAi").addEventListener("click", () => {
  const aiPanel = document.querySelector("#aiPanel");
  setAiPanelOpen(!aiPanel.classList.contains("open"));
  focusTerminal();
});

document.querySelector("#closeAi").addEventListener("click", () => {
  setAiPanelOpen(false);
});

document.querySelector("#analyze").addEventListener("click", async (event) => {
  const button = event.currentTarget;
  setBusy(button, true);
  try {
    await runtime.analyzeOutput();
  } finally {
    setBusy(button, false);
  }
});

async function loadAiSettings() {
  const settings = await aiClient.loadSettings();
  document.querySelector("#baseUrl").textContent = settings.baseUrl;
  document.querySelector("#anthropicBaseUrl").textContent = settings.anthropicBaseUrl;
  document.querySelector("#model").value = settings.model;
  runtime.setAiConfigured(settings.configured);
  updateAiConfigurationSummary(settings);
  setAiConfigExpanded(false);
}

await loadAiSettings();
await runtime.refreshLocalOperationsMemory();
setConnectionControls(false);
updateAiContextPanel();
fitTerminal();
focusTerminal();
