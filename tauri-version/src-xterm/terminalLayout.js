export function renderTerminalLayout(app) {
  app.innerHTML = terminalLayout;
}

const terminalLayout = `
  <header class="titlebar-shell">
    <div class="titlebar-left" data-tauri-drag-region>
      <span class="titlebar-prompt" data-tauri-drag-region>&gt;_</span>
      <span class="titlebar-name" data-tauri-drag-region>AI 杩愮淮缁堢</span>
      <span class="titlebar-session" data-tauri-drag-region>
        <span class="status-dot mini" aria-hidden="true"></span>
        <span>SSH</span>
        <span id="sessionTitle">鏈繛鎺?/span>
      </span>
      <span class="titlebar-subtitle" id="sessionSubtitle" data-tauri-drag-region>绛夊緟杩炴帴 SSH 浼氳瘽</span>
    </div>
    <div class="titlebar-drag-region" data-tauri-drag-region aria-hidden="true"></div>
    <div class="titlebar-actions">
      <button class="window-control" id="toggleSidebar" type="button" title="鏈嶅姟鍣ㄥ垪琛? aria-label="灞曞紑鎴栨敹璧锋湇鍔″櫒鍒楄〃" aria-controls="sidebar" aria-expanded="true">鈽?/button>
      <button class="window-control" id="openAi" type="button" aria-controls="aiPanel" aria-expanded="false">AI</button>
      <button class="window-control" id="clear" type="button">娓呭睆</button>
      <button class="window-control" id="copyStatus" type="button">鐘舵�?/button>
      <button class="window-control" id="minimizeWindow" type="button" aria-label="鏈�灏忓寲">锛?/button>
      <button class="window-control" id="maximizeWindow" type="button" aria-label="鏈�澶у寲鎴栬繕鍘?>鈻?/button>
      <button class="window-control danger" id="closeWindow" type="button" aria-label="鍏抽棴">脳</button>
    </div>
  </header>

  <aside class="sidebar app-sidebar" id="sidebar" aria-label="鏈嶅姟鍣?>
    <div class="server-list-shell">
      <div class="server-list-header">
        <div>
          <div class="server-heading">
            <span class="server-heading-icon" aria-hidden="true">鈻?/span>
            <span>鏈嶅姟鍣?/span>
          </div>
          <div class="server-count-line">
            <span id="serverSavedCount">0 宸蹭繚瀛?/span>
            <span class="separator-dot"></span>
            <span id="serverActiveCount">0 娲昏穬</span>
          </div>
        </div>
      </div>

      <section class="server-group server-list-section" aria-labelledby="serverListTitle">
        <div class="group-heading server-list-toolbar">
          <span>鈱?/span>
          <span id="serverListTitle">鏈嶅姟鍣ㄥ垪琛?/span>
          <span class="group-count" id="serverListCount">0</span>
          <span class="group-spacer"></span>
          <button class="group-add-button" id="openServerDrawer" type="button" aria-label="娣诲姞鏈嶅姟鍣? title="娣诲姞鏈嶅姟鍣?>+</button>
        </div>
        <label class="server-search-label" for="serverSearch">
          <span>鎼滅储鏈嶅姟鍣?/span>
          <input id="serverSearch" type="search" placeholder="鍚嶇О / 涓绘満 / 鐢ㄦ埛" autocomplete="off" />
        </label>
        <div class="server-scroll">
          <div class="server-list server-items" id="serverList" aria-live="polite">
            <div class="empty-note">鏆傛棤鏈嶅姟鍣?/div>
          </div>
        </div>
      </section>

      <section class="server-status-panel" aria-labelledby="serverStatusTitle">
        <div class="group-heading">
          <span>鈼?/span>
          <span id="serverStatusTitle">褰撳墠鏈嶅姟鍣?/span>
          <span class="group-spacer"></span>
          <button class="group-add-button" type="button" data-action="refresh-status" aria-label="鍒锋柊鏈嶅姟鍣ㄧ姸鎬? title="鍒锋柊鏈嶅姟鍣ㄧ姸鎬?>鉄?/button>
        </div>
        <div class="current-server-summary">
          <div class="current-server-name" id="currentServerName">鏈繛鎺?/div>
          <div class="current-server-target" id="currentServerTarget">杩炴帴鍚庢樉绀哄疄鏃剁姸鎬?/div>
        </div>
        <div class="server-metrics" id="serverMetrics">
          <div class="metric-row">
            <div class="metric-top"><span>CPU</span><strong id="metricCpu">--%</strong></div>
            <div class="metric-bar" role="progressbar" aria-label="CPU 浣跨敤鐜? aria-valuemin="0" aria-valuemax="100" aria-valuenow="0"><span id="metricCpuBar"></span></div>
          </div>
          <div class="metric-row">
            <div class="metric-top"><span>鍐呭瓨</span><strong id="metricMemory">--</strong></div>
            <div class="metric-bar" role="progressbar" aria-label="鍐呭瓨浣跨敤鐜? aria-valuemin="0" aria-valuemax="100" aria-valuenow="0"><span id="metricMemoryBar"></span></div>
          </div>
          <div class="metric-row">
            <div class="metric-top"><span>纾佺洏</span><strong id="metricDisk">--</strong></div>
            <div class="metric-bar" role="progressbar" aria-label="纾佺洏浣跨敤鐜? aria-valuemin="0" aria-valuemax="100" aria-valuenow="0"><span id="metricDiskBar"></span></div>
          </div>
          <div class="metric-network">
            <div><span>涓婅</span><strong id="metricTx">-- KB/s</strong></div>
            <div><span>涓嬭</span><strong id="metricRx">-- KB/s</strong></div>
          </div>
        </div>
      </section>

    </div>

    <div class="sidebar-actions">
      <div class="actions-title">鎿嶄綔</div>
      <button class="sidebar-action" type="button" data-action="quick-command"><span>鈿?/span><span>蹇�熷懡浠?/span><kbd>Ctrl+K</kbd></button>
      <button class="sidebar-action" type="button" data-action="open-sftp"><span>鈻?/span><span>鏂囦欢绠＄悊</span></button>
      <button class="sidebar-action" type="button" data-action="open-tunnels"><span>鈬?/span><span>闅ч亾</span></button>
      <button class="sidebar-action" type="button" data-action="open-snippets"><span>&gt;_</span><span>鍛戒护鐗囨</span></button>
      <button class="sidebar-action" id="toggleAiConfig" type="button" aria-controls="aiConfigDetails" aria-expanded="false">
        <span>鈼?/span><span>AI 璁剧疆</span><kbd id="apiStatus" aria-live="polite">鏈惎鐢?/kbd>
      </button>
      <div class="ai-config-summary">
        <span id="aiConfigModel">妯″瀷锛?</span>
      </div>
      <div class="ai-config-details" id="aiConfigDetails" hidden>
        <label>OpenAI Base URL <div class="readonly" id="baseUrl">https://api.deepseek.com</div></label>
        <label>Anthropic URL <div class="readonly" id="anthropicBaseUrl">https://api.deepseek.com/anthropic</div></label>
        <label>妯″瀷
          <select id="model" name="model">
            <option value="deepseek-v4-pro">deepseek-v4-pro</option>
            <option value="deepseek-v4-flash">deepseek-v4-flash</option>
          </select>
        </label>
        <label>API Key <input id="apiKey" name="apiKey" type="password" placeholder="sk-..." autocomplete="off" /></label>
        <div class="button-row">
          <button id="saveApi" type="button">淇濆瓨</button>
          <button id="clearApi" type="button">娓呴櫎</button>
        </div>
      </div>
    </div>
  </aside>

  <aside class="server-drawer" id="serverDrawer" aria-label="娣诲姞鏈嶅姟鍣? aria-hidden="true">
    <div class="server-drawer-header">
      <div>
        <div class="drawer-title">娣诲姞鏈嶅姟鍣?/div>
        <div class="drawer-subtitle">淇濆瓨鍚庡彲浠庢湇鍔″櫒鍒楄〃杩炴帴</div>
      </div>
      <button class="icon-button dark" id="closeServerDrawer" type="button" aria-label="鍏抽棴娣诲姞鏈嶅姟鍣ㄩ潰鏉?>脳</button>
    </div>
    <section class="connection-form server-drawer-form">
      <label>鏈嶅姟鍣ㄥ悕绉?<input id="serverName" name="serverName" placeholder="渚嬪 鐢熶骇缃戝叧" autocomplete="off" /></label>
      <label>涓绘満 <input id="serverHost" name="serverHost" placeholder="渚嬪 10.0.0.12" autocomplete="off" /></label>
      <label>鐢ㄦ埛 <input id="serverUsername" name="serverUsername" placeholder="root" autocomplete="username" /></label>
      <label>瀵嗙爜 <input id="serverPassword" name="serverPassword" type="password" autocomplete="current-password" /></label>
      <button class="primary full" id="saveServer" type="button">淇濆瓨</button>
    </section>
  </aside>

  <main class="workspace main-workspace">
    <nav class="session-tabbar" aria-label="浼氳瘽">
      <div class="session-rail" aria-hidden="true">
        <span class="session-rail-bars"><i></i><i></i><i></i></span>
        <span>0</span>
      </div>
      <button class="session-new" type="button" data-action="new-session" aria-label="鏂板缓浼氳瘽">锛?鏂板缓</button>
      <span class="input-mode-indicator" title="涓枃杈撳叆璧?AI锛岄潪涓枃鐩存帴鍙戦�?SSH">鏅鸿兘杈撳叆</span>
    </nav>

    <section class="terminal-shell" id="terminalShell">
      <div class="terminal-stage" id="terminalStage">
        <div class="terminal-frame">
          <div class="terminal-header">
            <span class="terminal-dot blue" aria-hidden="true"></span>
            <span class="terminal-label">AI 杩愮淮宸ヤ綔鍖?/span>
            <span class="terminal-route" id="terminalRoute">鏈繛鎺?SSH 浼氳瘽</span>
          </div>
          <div class="terminal-output-wrap">
            <div id="terminal" aria-label="SSH 缁堢"></div>
            <div class="ai-thinking-card" id="aiThinkingCard" role="status" aria-live="polite" hidden>
              <span class="ai-thinking-dot" aria-hidden="true"></span>
              <span id="aiThinkingText">姝ｅ湪鐢熸垚鍛戒护...</span>
            </div>
          </div>
        </div>
      </div>
      <aside class="ai-panel" id="aiPanel" aria-label="AI 鍒嗘瀽闈㈡澘">
        <div class="ai-panel-header">
          <div>
            <div class="ai-title">AI 闆嗘垚</div>
            <div class="ai-subtitle">鍛戒护寤鸿銆侀闄╂彁绀恒�佸け璐ユ仮澶?/div>
          </div>
          <button class="icon-button dark" id="closeAi" type="button" aria-label="鍏抽棴 AI 闈㈡澘">脳</button>
        </div>
        <div class="ai-context-grid">
          <section class="ai-context-block">
            <div class="context-label">寤鸿璇存槑</div>
            <p id="aiSuggestionContext">鏆傛棤鍛戒护寤鸿銆?/p>
          </section>
          <section class="ai-context-block">
            <div class="context-label">椋庨櫓鎻愮ず</div>
            <p id="aiRiskNote">鏆傛棤椋庨櫓鎻愮ず銆?/p>
          </section>
          <section class="ai-context-block error-cue" id="aiErrorCue" hidden>
            <div class="context-label">閿欒鎻愮ず</div>
            <p id="aiErrorCueText"></p>
          </section>
        </div>
        <button class="primary full" id="analyze" type="button">鍒嗘瀽褰撳墠杈撳嚭</button>
        <section class="ai-context-block analysis-block">
          <div class="context-label">杈撳嚭鍒嗘瀽</div>
          <pre id="aiText" aria-live="polite">鏆傛棤杈撳嚭鍒嗘瀽銆?/pre>
        </section>
        <section class="ai-context-block">
          <div class="context-label">鎭㈠寤鸿</div>
          <p id="aiRecoveryText">鏆傛棤鎭㈠寤鸿銆?/p>
        </section>
        <section class="ai-context-block history-block">
          <div class="context-label">鏈�杩戝缓璁?/div>
          <div id="aiSuggestionHistory" class="history-list" aria-live="polite">
            <div class="empty-note">鏆傛棤 AI 寤鸿鍘嗗彶</div>
          </div>
        </section>
      </aside>
    </section>

    <section class="workspace-dock" aria-label="宸ヤ綔鍖洪潰鏉?>
      <details class="dock-panel">
        <summary><span>鈱?/span><span>鏂囦欢绠＄悊</span><span class="dock-spacer"></span><button type="button" data-action="open-sftp">鈫?/button></summary>
      </details>
      <section class="tool-panel" id="toolPanel">
        <div class="tool-panel-header">
          <div>
            <div class="context-label" id="toolPanelTitle">鏂囦欢绠＄悊</div>
            <div class="tool-panel-subtitle" id="toolPanelSubtitle">娴忚褰撳墠 SSH 鏈嶅姟鍣ㄦ枃浠剁洰褰?/div>
          </div>
          <button class="icon-button dark" id="closeToolPanel" type="button" aria-label="鍏抽棴宸ュ叿闈㈡澘">脳</button>
        </div>
        <div class="tool-grid" id="quickCommandTool" hidden>
          <button type="button" data-tool-command="uptime">璐熻浇</button>
          <button type="button" data-tool-command="free -h">鍐呭瓨</button>
          <button type="button" data-tool-command="df -h">纾佺洏</button>
          <button type="button" data-tool-command="systemctl --failed --no-pager">澶辫触鏈嶅姟</button>
          <button type="button" data-tool-command="journalctl -xe --no-pager | tail -80">鏈�杩戦敊璇?/button>
          <button type="button" data-tool-command="ss -lntp">鐩戝惉绔彛</button>
        </div>
        <div class="tool-grid" id="snippetTool" hidden>
          <button type="button" data-tool-command="systemctl status nginx --no-pager">鏌ョ湅 nginx</button>
          <button type="button" data-tool-command="tail -n 120 /var/log/nginx/error.log">nginx 閿欒鏃ュ織</button>
          <button type="button" data-tool-command="docker ps --format 'table {{.Names}}\\t{{.Status}}\\t{{.Ports}}'">Docker 鍒楄〃</button>
          <button type="button" data-tool-command="du -xh /var/log 2>/dev/null | sort -h | tail -20">鏃ュ織鍗犵敤</button>
        </div>
        <div class="file-manager" id="sftpTool">
          <div class="file-manager-header">
            <div>
              <div class="file-server-title" id="fileServerTitle">未连接服务器</div>
              <div class="file-server-subtitle" id="fileServerSubtitle">左本地，右远程，适合上传、下载和同步</div>
            </div>
            <div class="file-transfer-actions" aria-label="文件传输操作">
              <button type="button" id="uploadSelectedFile">上传 →</button>
              <button type="button" id="downloadSelectedFile">← 下载</button>
              <button type="button" id="syncFilePanels">同步</button>
            </div>
          </div>
          <div class="dual-file-manager">
            <section class="file-pane" aria-labelledby="localFilePaneTitle">
              <div class="file-pane-toolbar">
                <div>
                  <div class="file-pane-title" id="localFilePaneTitle">本地</div>
                  <div class="file-pane-subtitle">当前电脑</div>
                </div>
                <button type="button" id="refreshLocalFiles">刷新</button>
              </div>
              <label class="file-path-field">
                <span>路径</span>
                <input id="localPathInput" value="." autocomplete="off" />
              </label>
              <div class="file-list" id="localFileList" aria-live="polite">
                <div class="empty-note">正在读取本地目录...</div>
              </div>
            </section>
            <section class="file-pane" aria-labelledby="remoteFilePaneTitle">
              <div class="file-pane-toolbar">
                <div>
                  <div class="file-pane-title" id="remoteFilePaneTitle">远程</div>
                  <div class="file-pane-subtitle">SSH 服务器</div>
                </div>
                <button type="button" id="refreshRemoteFiles">刷新</button>
              </div>
              <label class="file-path-field">
                <span>路径</span>
                <input id="remotePathInput" value="/" autocomplete="off" />
              </label>
              <div class="file-list" id="remoteFileList" aria-live="polite">
                <div class="empty-note">连接服务器后显示远程目录</div>
              </div>
            </section>
          </div>
        </div>
        <div class="tool-form tunnel-form" id="tunnelTool" hidden>          <label>鏈湴绔彛 <input id="tunnelLocalPort" placeholder="8080" /></label>
          <label>鐩爣涓绘満 <input id="tunnelRemoteHost" placeholder="127.0.0.1" /></label>
          <label>鐩爣绔彛 <input id="tunnelRemotePort" placeholder="80" /></label>
          <label>妯″紡
            <select id="tunnelMode">
              <option value="local">鏈湴杞彂 -L</option>
              <option value="remote">杩滅▼杞彂 -R</option>
            </select>
          </label>
          <button type="button" id="buildTunnelCommand">鐢熸垚闅ч亾鍛戒护</button>
        </div>
        <label class="tool-command-field">鍛戒护 <input id="toolCommandInput" autocomplete="off" /></label>
        <div class="tool-actions">
          <button type="button" id="insertToolCommand">濉叆</button>
          <button class="primary" type="button" id="executeToolCommand">鎵ц</button>
        </div>
      </section>
    </section>

    <footer class="statusbar">
      <span class="status-dot" id="statusDot" aria-hidden="true"></span>
      <span id="status" aria-live="polite">鏈繛鎺?/span>
      <span class="status-spacer"></span>
      <span class="status-pill">DeepSeek</span>
      <span id="terminalSize">-- 脳 --</span>
    </footer>
  </main>

  <dialog class="command-dialog" id="commandDialog" aria-labelledby="commandDialogTitle" aria-describedby="commandDialogExplanation commandDialogRisk commandDialogValidation">
    <form method="dialog">
      <div class="dialog-kicker">AI 鍛戒护寤鸿</div>
      <h2 class="dialog-title" id="commandDialogTitle">纭瑕佹墽琛岀殑鍛戒护</h2>
      <p class="dialog-explanation" id="commandDialogExplanation"></p>
      <p class="dialog-risk" id="commandDialogRisk"></p>
      <label>鍛戒护 <input id="commandDialogInput" name="command" autocomplete="off" /></label>
      <p class="dialog-validation" id="commandDialogValidation" hidden>鍛戒护涓嶈兘涓虹┖銆?/p>
      <div class="dialog-actions">
        <button id="commandDialogCancel" type="button" value="cancel">鍙栨秷</button>
        <button class="primary" id="commandDialogExecute" type="submit" value="execute">鎵ц</button>
      </div>
    </form>
  </dialog>

  <dialog class="confirm-dialog" id="deleteServerDialog" aria-labelledby="deleteServerDialogTitle" aria-describedby="deleteServerDialogText">
    <form method="dialog">
      <div class="dialog-kicker">鍒犻櫎鏈嶅姟鍣?/div>
      <h2 class="dialog-title" id="deleteServerDialogTitle">纭鍒犻櫎杩欏彴鏈嶅姟鍣紵</h2>
      <p class="dialog-explanation" id="deleteServerDialogText"></p>
      <div class="dialog-actions">
        <button id="deleteServerCancel" type="button" value="cancel">鍙栨秷</button>
        <button class="danger-action" id="deleteServerConfirm" type="submit" value="delete">鍒犻櫎</button>
      </div>
    </form>
  </dialog>
`;
