export const WINDOWS_HOME_PATH = "windows://home";

const FILE_RENDER_LIMIT = 500;

function quoteShellValue(value) {
  const text = value.trim();
  if (!text) return "";
  if (/^[A-Za-z0-9_./:@-]+$/.test(text)) return text;
  return `'${text.replaceAll("'", "'\\''")}'`;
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

function formatModifiedTime(entry) {
  const raw = entry.modifiedAt || entry.modified_at || "";
  if (!raw || !/^\d+$/.test(String(raw))) return "-";
  const date = new Date(Number(raw) * 1000);
  if (Number.isNaN(date.getTime())) return "-";
  return date.toLocaleString("zh-CN", {
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit"
  });
}

function fileEntryKindLabel(entry) {
  if (entry.kind === "dir") return "文件夹";
  if (entry.kind === "link") return "链接";
  return "文件";
}

function sortFileEntries(entries = []) {
  return [...entries].sort((left, right) => {
    const leftDir = left.kind === "dir";
    const rightDir = right.kind === "dir";
    return Number(rightDir) - Number(leftDir) || left.name.localeCompare(right.name);
  });
}

export function createFileManager({
  invokeCommand,
  value,
  setValue,
  setStatus,
  setElementNote,
  currentServerTarget,
  connectionState,
  setToolCommand
}) {
  const state = {
    localPath: WINDOWS_HOME_PATH,
    localPlaces: [],
    remotePath: "/",
    selectedLocal: null,
    selectedRemote: null,
    localEntries: [],
    remoteEntries: [],
    transferPreviews: []
  };

  function addTransferPreview(label, command) {
    state.transferPreviews = [
      {
        label,
        command,
        createdAt: new Date().toLocaleTimeString("zh-CN", {
          hour: "2-digit",
          minute: "2-digit"
        })
      },
      ...state.transferPreviews
    ].slice(0, 4);
    renderTransferQueue();
  }

  function renderTransferQueue() {
    const list = document.querySelector("#transferQueueList");
    if (!list) return;
    if (!state.transferPreviews.length) {
      setElementNote(list, "暂无传输任务");
      return;
    }
    list.replaceChildren(
      ...state.transferPreviews.map((item) => {
        const row = document.createElement("div");
        row.className = "transfer-preview-row";
        const title = document.createElement("strong");
        title.textContent = item.label;
        const command = document.createElement("span");
        command.textContent = item.command;
        const time = document.createElement("em");
        time.textContent = item.createdAt;
        row.replaceChildren(title, command, time);
        return row;
      })
    );
  }

  function createFileListRow({ side, entry, path }) {
    const row = document.createElement("button");
    row.type = "button";
    row.className = "file-list-row";
    row.dataset.kind = entry.kind || "file";
    row.classList.toggle("is-selected", state[side === "local" ? "selectedLocal" : "selectedRemote"]?.path === path);
    row.setAttribute("aria-label", `${entry.kind === "dir" ? "目录" : "文件"} ${entry.name}`);

    const icon = document.createElement("span");
    icon.className = "file-list-icon";
    icon.textContent = fileEntryIcon(entry);

    const name = document.createElement("span");
    name.className = "file-list-name";
    name.textContent = entry.name;

    const meta = document.createElement("span");
    meta.className = "file-list-meta";
    meta.textContent = side === "remote" ? formatFileSize(entry.size) : fileEntryKindLabel(entry);

    const size = document.createElement("span");
    size.className = "file-list-size";
    size.textContent = side === "remote"
      ? fileEntryKindLabel(entry)
      : entry.kind === "dir" && state.localPath === WINDOWS_HOME_PATH
        ? entryTargetPath(entry, path)
        : entry.kind === "dir" ? "-" : formatFileSize(entry.size);

    if (side === "remote") {
      const modified = document.createElement("span");
      modified.className = "file-list-modified";
      modified.textContent = formatModifiedTime(entry);
      const permission = document.createElement("span");
      permission.className = "file-list-permission";
      permission.textContent = entry.kind === "dir" ? "drwxr-xr-x" : "-rw-r--r--";
      const owner = document.createElement("span");
      owner.className = "file-list-owner";
      owner.textContent = "root/root";
      row.replaceChildren(icon, name, meta, size, modified, permission, owner);
    } else {
      row.replaceChildren(icon, name, meta, size);
    }
    row.addEventListener("click", async () => {
      if (entry.kind === "dir") {
        if (side === "local") await loadLocalDirectory(entryTargetPath(entry, path));
        if (side === "remote") await loadRemoteDirectory(path);
        return;
      }
      if (side === "local") state.selectedLocal = { ...entry, path };
      if (side === "remote") state.selectedRemote = { ...entry, path };
      renderFilePanels();
    });
    return row;
  }

  function renderFilePanel(side) {
    const list = document.querySelector(side === "local" ? "#localFileList" : "#remoteFileList");
    if (!list) return;
    const basePath = side === "local" ? state.localPath : state.remotePath;
    const entries = side === "local" ? state.localEntries : state.remoteEntries;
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
    const entries = [homeEntry, ...state.localPlaces];
    places.replaceChildren(...entries.map((entry) => createLocalPlaceButton(entry, state.localPath)));
  }

  function renderFilePanels() {
    setValue("localPathInput", localPathDisplay(state.localPath));
    setValue("remotePathInput", state.remotePath);
    renderLocalPlaces();
    renderFilePanel("local");
    renderFilePanel("remote");
    renderRemoteTree();
    renderTransferQueue();
  }

  function renderRemoteTree() {
    document.querySelectorAll("#remoteFileTree [data-remote-path]").forEach((button) => {
      const path = button.dataset.remotePath || "/";
      button.classList.toggle("is-selected", path === state.remotePath);
    });
  }

  async function loadRemoteDirectory(path = "/", options = {}) {
    const list = document.querySelector("#remoteFileList");
    if (list && !options.keepTree) setElementNote(list, "正在读取远程目录...");
    try {
      const listing = await invokeCommand("remote_directory_list", {
        request: { path }
      });
      state.remotePath = listing.path || path;
      state.remoteEntries = listing.entries || [];
      state.selectedRemote = null;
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
      state.localPath = listing.path || path;
      if ((listing.path || path) === WINDOWS_HOME_PATH) {
        state.localPlaces = listing.entries || [];
        state.localEntries = listing.entries || [];
      } else {
        state.localEntries = listing.entries || [];
      }
      state.selectedLocal = null;
      renderFilePanels();
    } catch (error) {
      if (list) setElementNote(list, `读取失败：${error}`);
    }
  }

  function buildFileTransferCommand(direction = "upload") {
    const { host, username } = currentServerTarget();
    const localPath = quoteShellValue(state.selectedLocal?.path || value("localPathInput"));
    const remotePath = quoteShellValue(state.selectedRemote?.path || value("remotePathInput"));
    const remote = `${username}@${host || "host"}:${remotePath || "/tmp/file"}`;
    const command = direction === "download" ? `scp ${remote} ${localPath || "."}` : `scp ${localPath || "./file"} ${remote}`;
    setToolCommand(command);
    addTransferPreview(direction === "download" ? "下载预览" : "上传预览", command);
  }

  function buildSyncCommand() {
    const { host, username } = currentServerTarget();
    const localPath = quoteShellValue(value("localPathInput") || state.localPath || ".");
    const remotePath = quoteShellValue(value("remotePathInput") || state.remotePath || "/");
    const command = `rsync -av ${localPath}/ ${username}@${host || "host"}:${remotePath}/`;
    setToolCommand(command);
    addTransferPreview("同步预览", command);
    setStatus("已生成同步命令；如需删除远程多余文件，请手动追加 --delete 并确认风险。", "warning");
  }

  function clearRemote() {
    state.remoteEntries = [];
    state.selectedRemote = null;
    renderFilePanels();
  }

  function bindEvents() {
    document.querySelector("#refreshRemoteFiles")?.addEventListener("click", () => {
      loadRemoteDirectory(value("remotePathInput") || state.remotePath || "/");
    });
    document.querySelector("#refreshLocalFiles")?.addEventListener("click", () => {
      loadLocalDirectory(state.localPath || WINDOWS_HOME_PATH);
    });
    document.querySelector("#localPathInput")?.addEventListener("keydown", (event) => {
      if (event.key === "Enter") loadLocalDirectory(value("localPathInput") || state.localPath || WINDOWS_HOME_PATH);
    });
    document.querySelector("#remotePathInput")?.addEventListener("keydown", (event) => {
      if (event.key === "Enter") loadRemoteDirectory(value("remotePathInput") || "/");
    });
    document.querySelector("#uploadSelectedFile")?.addEventListener("click", () => buildFileTransferCommand("upload"));
    document.querySelector("#downloadSelectedFile")?.addEventListener("click", () => buildFileTransferCommand("download"));
    document.querySelector("#syncFilePanels")?.addEventListener("click", buildSyncCommand);
    document.querySelectorAll("#remoteFileTree [data-remote-path]").forEach((button) => {
      button.addEventListener("click", () => loadRemoteDirectory(button.dataset.remotePath || "/"));
    });
  }

  return {
    state,
    bindEvents,
    clearRemote,
    loadLocalDirectory,
    loadRemoteDirectory,
    renderFilePanels
  };
}
