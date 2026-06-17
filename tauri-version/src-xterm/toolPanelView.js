export function createToolPanelView({ value, setStatus, connectionState, currentServerTarget, fitTerminal }) {
  function openPanel() {
    const panel = document.querySelector("#toolPanel");
    if (!panel) return;
    panel.hidden = false;
    setTimeout(fitTerminal, 80);
  }

  function showTunnel() {
    document.querySelector("#toolPanelTitle").textContent = "隧道";
    document.querySelector("#toolPanelSubtitle").textContent = "生成 SSH 端口转发命令";
    document.querySelectorAll("#sftpTool, #tunnelTool").forEach((panel) => {
      panel.hidden = panel.id !== "tunnelTool";
    });
    const toolPanel = document.querySelector("#toolPanel");
    if (toolPanel) toolPanel.dataset.activeTool = "tunnel";
    openPanel();
    setStatus("隧道已打开", connectionState());
  }

  function buildTunnelCommand() {
    const { host, username } = currentServerTarget();
    const localPort = value("tunnelLocalPort") || "8080";
    const remoteHost = value("tunnelRemoteHost") || "127.0.0.1";
    const remotePort = value("tunnelRemotePort") || "80";
    const flag = value("tunnelMode") === "remote" ? "-R" : "-L";
    setStatus(`ssh -N ${flag} ${localPort}:${remoteHost}:${remotePort} ${username}@${host || "host"}`, connectionState());
  }

  return {
    buildTunnelCommand,
    showTunnel
  };
}
