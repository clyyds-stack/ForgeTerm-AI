export function createToolPanelView({ value, setStatus, connectionState, currentServerTarget, fitTerminal, focusTerminal }) {
  function setToolCommand(command) {
    document.querySelector("#toolCommandInput").value = command;
  }

  function setOpen(open) {
    const panel = document.querySelector("#toolPanel");
    if (!panel) return;
    panel.hidden = !open;
    setTimeout(fitTerminal, 80);
  }

  function show(kind, options = {}) {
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
      }
    };
    const config = tools[kind];
    if (!config) return;
    document.querySelector("#toolPanelTitle").textContent = config.title;
    document.querySelector("#toolPanelSubtitle").textContent = config.subtitle;
    document.querySelectorAll("#quickCommandTool, #sftpTool, #tunnelTool").forEach((panel) => {
      panel.hidden = `#${panel.id}` !== config.panel;
    });
    const toolPanel = document.querySelector("#toolPanel");
    if (toolPanel) toolPanel.dataset.activeTool = kind;
    setToolCommand(config.command);
    setOpen(true);
    if (!options.silent) setStatus(`${config.title} 已打开`, connectionState());
  }

  function buildTunnelCommand() {
    const { host, username } = currentServerTarget();
    const localPort = value("tunnelLocalPort") || "8080";
    const remoteHost = value("tunnelRemoteHost") || "127.0.0.1";
    const remotePort = value("tunnelRemotePort") || "80";
    const flag = value("tunnelMode") === "remote" ? "-R" : "-L";
    setToolCommand(`ssh -N ${flag} ${localPort}:${remoteHost}:${remotePort} ${username}@${host || "host"}`);
  }

  function bindClose() {
    document.querySelector("#closeToolPanel")?.addEventListener("click", () => {
      setOpen(false);
      focusTerminal();
    });
  }

  return {
    bindClose,
    buildTunnelCommand,
    setCommand: setToolCommand,
    setOpen,
    show
  };
}
