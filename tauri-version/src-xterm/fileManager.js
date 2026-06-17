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

function parentRemotePath(path) {
  if (!path || path === "/") return "";
  const normalized = path.replace(/\/$/, "");
  const index = normalized.lastIndexOf("/");
  return index <= 0 ? "/" : normalized.slice(0, index);
}

function formatFileSize(size) {
  if (!Number.isFinite(size) || size <= 0) return "";
  if (size < 1024) return `${size} B`;
  if (size < 1024 * 1024) return `${(size / 1024).toFixed(1)} KB`;
  return `${(size / 1024 / 1024).toFixed(1)} MB`;
}

function fileEntryIcon(entry) {
  if (entry.kind === "dir") return "▰";
  if (entry.kind === "link") return "↗";
  return "□";
}

function fileEntryKindLabel(entry) {
  if (entry.kind === "dir") return "文件夹";
  if (entry.kind === "link") return "链接";
  const extension = entry.name.includes(".") ? entry.name.split(".").pop().toUpperCase() : "";
  return extension ? `${extension} 文件` : "文件";
}

function formatModifiedTime(entry) {
  const raw = entry.modifiedAt || entry.modified_at || "";
  if (!raw || !/^\d+$/.test(String(raw))) return "";
  const date = new Date(Number(raw) * 1000);
  if (Number.isNaN(date.getTime())) return "";
  return date.toLocaleString("zh-CN", {
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit"
  });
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
  connectionState
}) {
  const state = {
    remotePath: "/",
    selectedRemote: null,
    remoteEntries: []
  };

  function showTransferToast(label, command) {
    const toast = document.querySelector("#transferToast");
    if (!toast) return;

    toast.innerHTML = `
      <div class="transfer-toast-title">
        <strong>${label}</strong>
        <span>准备中</span>
      </div>
      <div class="transfer-toast-command"></div>
      <div class="transfer-toast-progress" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow="35">
        <span></span>
      </div>
    `;
    toast.querySelector(".transfer-toast-command").textContent = command;
    toast.hidden = false;
    window.clearTimeout(showTransferToast.hideTimer);
    showTransferToast.hideTimer = window.setTimeout(() => {
      toast.hidden = true;
    }, 5200);
  }

  function createFileListRow(entry, path) {
    const row = document.createElement("button");
    row.type = "button";
    row.className = "file-list-row";
    row.dataset.kind = entry.kind || "file";
    row.classList.toggle("is-selected", state.selectedRemote?.path === path);
    row.setAttribute("aria-label", `${entry.kind === "dir" ? "目录" : "文件"} ${entry.name}`);

    const icon = document.createElement("span");
    icon.className = "file-list-icon";
    icon.textContent = fileEntryIcon(entry);

    const name = document.createElement("span");
    name.className = "file-list-name";
    name.textContent = entry.name;

    const size = document.createElement("span");
    size.className = "file-list-size";
    size.textContent = formatFileSize(entry.size);

    const type = document.createElement("span");
    type.className = "file-list-meta";
    type.textContent = fileEntryKindLabel(entry);

    const modified = document.createElement("span");
    modified.className = "file-list-modified";
    modified.textContent = formatModifiedTime(entry);

    const permission = document.createElement("span");
    permission.className = "file-list-permission";
    permission.textContent = entry.permission || (entry.kind === "dir" ? "drwxr-xr-x" : "-rw-r--r--");

    const owner = document.createElement("span");
    owner.className = "file-list-owner";
    owner.textContent = entry.owner || "root/root";

    row.replaceChildren(icon, name, size, type, modified, permission, owner);
    row.addEventListener("click", async () => {
      if (entry.kind === "dir") {
        await loadRemoteDirectory(path);
        return;
      }
      state.selectedRemote = { ...entry, path };
      renderFilePanels();
    });
    return row;
  }

  function renderRemoteList() {
    const list = document.querySelector("#remoteFileList");
    if (!list) return;
    if (!state.remoteEntries.length) {
      setElementNote(list, "目录为空");
      return;
    }

    const rows = [];
    const parentPath = parentRemotePath(state.remotePath);
    if (parentPath) {
      rows.push(createFileListRow({ name: "..", kind: "dir", size: 0 }, parentPath));
    }

    const sortedEntries = sortFileEntries(state.remoteEntries);
    rows.push(
      ...sortedEntries
        .slice(0, FILE_RENDER_LIMIT)
        .map((entry) => createFileListRow(entry, joinRemotePath(state.remotePath, entry.name)))
    );

    if (sortedEntries.length > FILE_RENDER_LIMIT) {
      const note = document.createElement("div");
      note.className = "file-list-limit-note";
      note.textContent = `已显示前 ${FILE_RENDER_LIMIT} 项，请进入子目录或缩小范围。`;
      rows.push(note);
    }

    list.replaceChildren(...rows);
  }

  function renderRemoteTree() {
    const tree = document.querySelector("#remoteFileTree");
    if (!tree) return;

    const roots = ["/", "/root", "/home", "/etc", "/var", "/usr", "/tmp"];
    const directoryPaths = sortFileEntries(state.remoteEntries)
      .filter((entry) => entry.kind === "dir")
      .slice(0, 22)
      .map((entry) => joinRemotePath(state.remotePath, entry.name));
    const paths = [...new Set([...roots, state.remotePath, ...directoryPaths])];

    tree.replaceChildren(
      ...paths.map((path) => {
        const button = document.createElement("button");
        button.type = "button";
        button.dataset.remotePath = path;
        button.className = "remote-tree-node";
        button.classList.toggle("is-selected", path === state.remotePath);
        button.textContent = path === "/" ? "/" : path.replace(/^\//, "");
        button.addEventListener("click", () => loadRemoteDirectory(path));
        return button;
      })
    );
  }

  function renderFilePanels() {
    setValue("remotePathInput", state.remotePath);
    document.querySelector("#fileServerTitle").textContent = state.remotePath || "/";
    renderRemoteTree();
    renderRemoteList();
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

  function buildFileTransferCommand(direction = "upload") {
    const { host, username } = currentServerTarget();
    const remotePath = quoteShellValue(state.selectedRemote?.path || value("remotePathInput"));
    const remote = `${username}@${host || "host"}:${remotePath || "/tmp/file"}`;
    const command = direction === "download" ? `scp ${remote} .` : `scp ./file ${remote}`;
    showTransferToast(direction === "download" ? "下载任务" : "上传任务", command);
  }

  function buildSyncCommand() {
    const { host, username } = currentServerTarget();
    const remotePath = quoteShellValue(value("remotePathInput") || state.remotePath || "/");
    const command = `rsync -av ./ ${username}@${host || "host"}:${remotePath}/`;
    showTransferToast("同步任务", command);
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
    document.querySelector("#remoteHistoryButton")?.addEventListener("click", () => {
      showTransferToast("历史", "文件访问历史后续显示在这里");
    });
    document.querySelector("#remotePathInput")?.addEventListener("keydown", (event) => {
      if (event.key === "Enter") loadRemoteDirectory(value("remotePathInput") || "/");
    });
    document.querySelector("#uploadSelectedFile")?.addEventListener("click", () => buildFileTransferCommand("upload"));
    document.querySelector("#downloadSelectedFile")?.addEventListener("click", () => buildFileTransferCommand("download"));
    document.querySelector("#syncFilePanels")?.addEventListener("click", buildSyncCommand);
  }

  return {
    state,
    bindEvents,
    clearRemote,
    loadRemoteDirectory,
    renderFilePanels
  };
}
