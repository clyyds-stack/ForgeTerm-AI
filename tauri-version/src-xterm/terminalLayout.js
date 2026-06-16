export function renderTerminalLayout(app) {
  app.innerHTML = terminalLayout;
}

const terminalLayout = `
  <header class="titlebar-shell">
    <div class="titlebar-left" data-tauri-drag-region>
      <span class="titlebar-prompt" data-tauri-drag-region>&gt;_</span>
      <span class="titlebar-name" data-tauri-drag-region>AI 运维终端</span>
      <span class="titlebar-session" data-tauri-drag-region>
        <span class="status-dot mini" aria-hidden="true"></span>
        <span>SSH</span>
        <span id="sessionTitle">未连接</span>
      </span>
      <span class="titlebar-subtitle" id="sessionSubtitle" data-tauri-drag-region>等待连接 SSH 会话</span>
    </div>
    <div class="titlebar-drag-region" data-tauri-drag-region aria-hidden="true"></div>
    <div class="titlebar-actions">
      <button class="window-control" id="toggleSidebar" type="button" title="服务器列表" aria-label="展开或收起服务器列表" aria-controls="sidebar" aria-expanded="true">☰</button>
      <button class="window-control" id="openAi" type="button" aria-controls="aiPanel" aria-expanded="false">AI</button>
      <button class="window-control" id="clear" type="button">清屏</button>
      <button class="window-control" id="copyStatus" type="button">状态</button>
      <button class="window-control" id="minimizeWindow" type="button" aria-label="最小化">−</button>
      <button class="window-control" id="maximizeWindow" type="button" aria-label="最大化或还原">□</button>
      <button class="window-control danger" id="closeWindow" type="button" aria-label="关闭">×</button>
    </div>
  </header>

  <aside class="sidebar app-sidebar" id="sidebar" aria-label="服务器">
    <div class="server-list-shell">
      <div class="server-list-header">
        <div>
          <div class="server-heading">
            <span class="server-heading-icon" aria-hidden="true">▣</span>
            <span>服务器</span>
          </div>
          <div class="server-count-line">
            <span id="serverSavedCount">0 已保存</span>
            <span class="separator-dot"></span>
            <span id="serverActiveCount">0 活跃</span>
          </div>
        </div>
      </div>

      <section class="server-group server-list-section" aria-labelledby="serverListTitle">
        <div class="group-heading server-list-toolbar">
          <span>⌄</span>
          <span id="serverListTitle">服务器列表</span>
          <span class="group-count" id="serverListCount">0</span>
          <span class="group-spacer"></span>
          <button class="group-add-button" id="openServerDrawer" type="button" aria-label="添加服务器" title="添加服务器">+</button>
        </div>
        <label class="server-search-label" for="serverSearch">
          <span>搜索服务器</span>
          <input id="serverSearch" type="search" placeholder="名称 / 主机 / 用户" autocomplete="off" />
        </label>
        <div class="server-scroll">
          <div class="server-list server-items" id="serverList" aria-live="polite">
            <div class="empty-note">暂无服务器</div>
          </div>
        </div>
      </section>

      <section class="server-status-panel" aria-labelledby="serverStatusTitle">
        <div class="group-heading">
          <span>◎</span>
          <span id="serverStatusTitle">当前服务器</span>
          <span class="group-spacer"></span>
          <button class="group-add-button" type="button" data-action="refresh-status" aria-label="刷新服务器状态" title="刷新服务器状态">↻</button>
        </div>
        <div class="current-server-summary">
          <div class="current-server-name" id="currentServerName">未连接</div>
          <div class="current-server-target" id="currentServerTarget">连接后显示实时状态</div>
        </div>
        <div class="server-metrics" id="serverMetrics">
          <div class="metric-row">
            <div class="metric-top"><span>CPU</span><strong id="metricCpu">--%</strong></div>
            <div class="metric-bar" role="progressbar" aria-label="CPU 使用率" aria-valuemin="0" aria-valuemax="100" aria-valuenow="0"><span id="metricCpuBar"></span></div>
          </div>
          <div class="metric-row">
            <div class="metric-top"><span>内存</span><strong id="metricMemory">--</strong></div>
            <div class="metric-bar" role="progressbar" aria-label="内存使用率" aria-valuemin="0" aria-valuemax="100" aria-valuenow="0"><span id="metricMemoryBar"></span></div>
          </div>
          <div class="metric-row">
            <div class="metric-top"><span>磁盘</span><strong id="metricDisk">--</strong></div>
            <div class="metric-bar" role="progressbar" aria-label="磁盘使用率" aria-valuemin="0" aria-valuemax="100" aria-valuenow="0"><span id="metricDiskBar"></span></div>
          </div>
          <div class="metric-network">
            <div><span>上行</span><strong id="metricTx">-- KB/s</strong></div>
            <div><span>下行</span><strong id="metricRx">-- KB/s</strong></div>
          </div>
        </div>
      </section>
    </div>

    <div class="sidebar-actions">
      <div class="actions-title">操作</div>
      <button class="sidebar-action" type="button" data-action="quick-command"><span>⚡</span><span>快速命令</span><kbd>Ctrl+K</kbd></button>
      <button class="sidebar-action" type="button" data-action="open-sftp"><span>▣</span><span>文件管理</span></button>
      <button class="sidebar-action" type="button" data-action="open-tunnels"><span>⇄</span><span>隧道</span></button>
      <button class="sidebar-action" type="button" data-action="open-snippets"><span>&gt;_</span><span>命令片段</span></button>
      <button class="sidebar-action" id="toggleAiConfig" type="button" aria-controls="aiConfigDetails" aria-expanded="false">
        <span>◎</span><span>AI 设置</span><kbd id="apiStatus" aria-live="polite">未启用</kbd>
      </button>
      <div class="ai-config-summary">
        <span id="aiConfigModel">模型：--</span>
      </div>
      <div class="ai-config-details" id="aiConfigDetails" hidden>
        <label>OpenAI Base URL <div class="readonly" id="baseUrl">https://api.deepseek.com</div></label>
        <label>Anthropic URL <div class="readonly" id="anthropicBaseUrl">https://api.deepseek.com/anthropic</div></label>
        <label>模型
          <select id="model" name="model">
            <option value="deepseek-v4-pro">deepseek-v4-pro</option>
            <option value="deepseek-v4-flash">deepseek-v4-flash</option>
          </select>
        </label>
        <label>API Key <input id="apiKey" name="apiKey" type="password" placeholder="sk-..." autocomplete="off" /></label>
        <div class="button-row">
          <button id="saveApi" type="button">保存</button>
          <button id="clearApi" type="button">清除</button>
        </div>
      </div>
    </div>
  </aside>

  <aside class="server-drawer" id="serverDrawer" aria-label="添加服务器" aria-hidden="true">
    <div class="server-drawer-header">
      <div>
        <div class="drawer-title">添加服务器</div>
        <div class="drawer-subtitle">保存后可从服务器列表连接</div>
      </div>
      <button class="icon-button dark" id="closeServerDrawer" type="button" aria-label="关闭添加服务器面板">×</button>
    </div>
    <section class="connection-form server-drawer-form">
      <label>服务器名称<input id="serverName" name="serverName" placeholder="例如 生产网关" autocomplete="off" /></label>
      <label>主机 <input id="serverHost" name="serverHost" placeholder="例如 10.0.0.12" autocomplete="off" /></label>
      <label>用户 <input id="serverUsername" name="serverUsername" placeholder="root" autocomplete="username" /></label>
      <label>密码 <input id="serverPassword" name="serverPassword" type="password" autocomplete="current-password" /></label>
      <button class="primary full" id="saveServer" type="button">保存</button>
    </section>
  </aside>

  <main class="workspace main-workspace">
    <nav class="session-tabbar" aria-label="会话">
      <div class="session-rail" aria-hidden="true">
        <span class="session-rail-bars"><i></i><i></i><i></i></span>
        <span>0</span>
      </div>
      <button class="session-new" type="button" data-action="new-session" aria-label="新建会话">+ 新建</button>
      <span class="input-mode-indicator" title="中文输入走 AI，非中文直接发送 SSH">智能输入</span>
    </nav>

    <section class="terminal-shell" id="terminalShell">
      <div class="terminal-stage" id="terminalStage">
        <div class="terminal-frame">
          <div class="terminal-header">
            <span class="terminal-dot blue" aria-hidden="true"></span>
            <span class="terminal-label">AI 运维工作区</span>
            <span class="terminal-route" id="terminalRoute">未连接 SSH 会话</span>
          </div>
          <div class="terminal-output-wrap">
            <div id="terminal" aria-label="SSH 终端"></div>
            <div class="ai-thinking-card" id="aiThinkingCard" role="status" aria-live="polite" hidden>
              <span class="ai-thinking-dot" aria-hidden="true"></span>
              <span id="aiThinkingText">正在生成命令...</span>
            </div>
          </div>
        </div>
      </div>
      <aside class="ai-panel" id="aiPanel" aria-label="AI 分析面板">
        <div class="ai-panel-header">
          <div>
            <div class="ai-title">AI 集成</div>
            <div class="ai-subtitle">命令建议、风险提示、失败恢复</div>
          </div>
          <button class="icon-button dark" id="closeAi" type="button" aria-label="关闭 AI 面板">×</button>
        </div>
        <div class="ai-context-grid">
          <section class="ai-context-block"><div class="context-label">建议说明</div><p id="aiSuggestionContext">暂无命令建议。</p></section>
          <section class="ai-context-block"><div class="context-label">风险提示</div><p id="aiRiskNote">暂无风险提示。</p></section>
          <section class="ai-context-block error-cue" id="aiErrorCue" hidden><div class="context-label">错误提示</div><p id="aiErrorCueText"></p></section>
        </div>
        <button class="primary full" id="analyze" type="button">分析当前输出</button>
        <section class="ai-context-block analysis-block"><div class="context-label">输出分析</div><pre id="aiText" aria-live="polite">暂无输出分析。</pre></section>
        <section class="ai-context-block"><div class="context-label">恢复建议</div><p id="aiRecoveryText">暂无恢复建议。</p></section>
        <section class="ai-context-block history-block"><div class="context-label">最近建议</div><div id="aiSuggestionHistory" class="history-list" aria-live="polite"><div class="empty-note">暂无 AI 建议历史</div></div></section>
      </aside>
    </section>

    <section class="workspace-dock" aria-label="工作区面板">
      <details class="dock-panel">
        <summary data-action="open-sftp"><span>⌄</span><span>文件管理</span><span class="dock-spacer"></span><span class="dock-open-indicator" aria-hidden="true">↗</span></summary>
      </details>
      <section class="tool-panel" id="toolPanel" hidden>
        <div class="tool-panel-header">
          <div>
            <div class="context-label" id="toolPanelTitle">文件管理</div>
            <div class="tool-panel-subtitle" id="toolPanelSubtitle">浏览当前 SSH 服务器文件目录</div>
          </div>
          <button class="icon-button dark" id="closeToolPanel" type="button" aria-label="关闭工具面板">×</button>
        </div>
        <div class="tool-grid" id="quickCommandTool" hidden>
          <button type="button" data-tool-command="uptime">负载</button>
          <button type="button" data-tool-command="free -h">内存</button>
          <button type="button" data-tool-command="df -h">磁盘</button>
          <button type="button" data-tool-command="systemctl --failed --no-pager">失败服务</button>
          <button type="button" data-tool-command="journalctl -xe --no-pager | tail -80">最近错误</button>
          <button type="button" data-tool-command="ss -lntp">监听端口</button>
        </div>
        <div class="tool-grid" id="snippetTool" hidden>
          <button type="button" data-tool-command="systemctl status nginx --no-pager">查看 nginx</button>
          <button type="button" data-tool-command="tail -n 120 /var/log/nginx/error.log">nginx 错误日志</button>
          <button type="button" data-tool-command="docker ps --format 'table {{.Names}}\\t{{.Status}}\\t{{.Ports}}'">Docker 列表</button>
          <button type="button" data-tool-command="du -xh /var/log 2>/dev/null | sort -h | tail -20">日志占用</button>
        </div>
        <div class="file-manager" id="sftpTool">
          <div class="file-manager-header">
            <div><div class="file-server-title" id="fileServerTitle">文件管理</div><div class="file-server-subtitle" id="fileServerSubtitle">本地 Windows 文件与远程服务器文件</div></div>
            <div class="file-transfer-actions" aria-label="文件传输操作"><button type="button" id="uploadSelectedFile">上传 →</button><button type="button" id="downloadSelectedFile">← 下载</button><button type="button" id="syncFilePanels">同步预览</button></div>
          </div>
          <div class="dual-file-manager">
            <section class="file-pane local-pane" aria-labelledby="localFilePaneTitle">
              <div class="file-pane-toolbar"><div><div class="file-pane-title" id="localFilePaneTitle">本地</div><div class="file-pane-subtitle">Windows</div></div><button type="button" id="refreshLocalFiles">刷新</button></div>
              <div class="local-file-shell">
                <nav class="local-places" id="localPlaces" aria-label="Windows 系统目录"></nav>
                <div class="file-browser">
                  <label class="file-path-field"><span>路径</span><input id="localPathInput" name="localPath" value="Windows 主页" autocomplete="off" /></label>
                  <div class="file-table-head"><span>名称</span><span>类型</span><span>大小</span></div>
                  <div class="file-list" id="localFileList" aria-live="polite"><div class="empty-note">正在读取本地目录...</div></div>
                </div>
              </div>
            </section>
            <section class="file-pane" aria-labelledby="remoteFilePaneTitle">
              <div class="file-pane-toolbar"><div><div class="file-pane-title" id="remoteFilePaneTitle">远程</div><div class="file-pane-subtitle">SSH 服务器</div></div><button type="button" id="refreshRemoteFiles">刷新</button></div>
              <label class="file-path-field"><span>路径</span><input id="remotePathInput" name="remotePath" value="/" autocomplete="off" /></label>
              <div class="file-table-head"><span>名称</span><span>类型</span><span>大小</span></div>
              <div class="file-list" id="remoteFileList" aria-live="polite"><div class="empty-note">连接服务器后显示远程目录</div></div>
            </section>
          </div>
          <section class="transfer-queue" aria-labelledby="transferQueueTitle">
            <div><strong id="transferQueueTitle">传输队列</strong><span>上传、下载和同步任务会显示在这里</span></div>
            <div id="transferQueueList" class="transfer-queue-list"><div class="empty-note">暂无传输任务</div></div>
          </section>
        </div>
        <div class="tool-form tunnel-form" id="tunnelTool" hidden>
          <label>本地端口 <input id="tunnelLocalPort" placeholder="8080" /></label>
          <label>目标主机 <input id="tunnelRemoteHost" placeholder="127.0.0.1" /></label>
          <label>目标端口 <input id="tunnelRemotePort" placeholder="80" /></label>
          <label>模式 <select id="tunnelMode"><option value="local">本地转发 -L</option><option value="remote">远程转发 -R</option></select></label>
          <button type="button" id="buildTunnelCommand">生成隧道命令</button>
        </div>
        <label class="tool-command-field">命令 <input id="toolCommandInput" autocomplete="off" /></label>
        <div class="tool-actions"><button type="button" id="insertToolCommand">填入</button><button class="primary" type="button" id="executeToolCommand">执行</button></div>
      </section>
    </section>

    <footer class="statusbar"><span class="status-dot" id="statusDot" aria-hidden="true"></span><span id="status" aria-live="polite">未连接</span><span class="status-spacer"></span><span class="status-pill">DeepSeek</span><span id="terminalSize">-- × --</span></footer>
  </main>

  <dialog class="command-dialog" id="commandDialog" aria-labelledby="commandDialogTitle" aria-describedby="commandDialogExplanation commandDialogRisk commandDialogValidation">
    <form method="dialog"><div class="dialog-kicker">AI 命令建议</div><h2 class="dialog-title" id="commandDialogTitle">确认要执行的命令</h2><p class="dialog-explanation" id="commandDialogExplanation"></p><p class="dialog-risk" id="commandDialogRisk"></p><label>命令 <input id="commandDialogInput" name="command" autocomplete="off" /></label><p class="dialog-validation" id="commandDialogValidation" hidden>命令不能为空。</p><div class="dialog-actions"><button id="commandDialogCancel" type="button" value="cancel">取消</button><button class="primary" id="commandDialogExecute" type="submit" value="execute">执行</button></div></form>
  </dialog>

  <dialog class="confirm-dialog" id="deleteServerDialog" aria-labelledby="deleteServerDialogTitle" aria-describedby="deleteServerDialogText">
    <form method="dialog"><div class="dialog-kicker">删除服务器</div><h2 class="dialog-title" id="deleteServerDialogTitle">确认删除这台服务器？</h2><p class="dialog-explanation" id="deleteServerDialogText"></p><div class="dialog-actions"><button id="deleteServerCancel" type="button" value="cancel">取消</button><button class="danger-action" id="deleteServerConfirm" type="submit" value="delete">删除</button></div></form>
  </dialog>
`;
