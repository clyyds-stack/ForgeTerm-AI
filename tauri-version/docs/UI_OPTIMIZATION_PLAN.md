# AI 运维终端 UI 优化方案

> 文档版本: v1.0 | 最后更新: 2026-06-18 | 关联: [全量开发计划](./UI_DEVELOPMENT_PLAN.md) | [russh 迁移计划](.hermes/plans/russh-migration-plan.md)

---

## 当前问题诊断

| # | 问题 | 位置 | 影响 |
|---|------|------|------|
| P1 | 标题栏无服务器连接状态指示 | header | 连接后不知道连的是哪台 |
| P2 | 终端与文件面板比例不协调 | dock | 底栏占空间但利用率低 |
| P3 | AI 面板展开后挤压终端 | aiPanel | 三栏同显时终端过窄 |
| P4 | 服务器列表缺少视觉分组 | sidebar | 列表长时难以定位 |
| P5 | 状态栏信息密度低 | statusbar | 只有连接状态和终端尺寸 |
| P6 | 缺少右键上下文菜单 | 全局 | 效率低 |
| P7 | 终端内无内联进度/通知 | terminal | 文件传输无感知 |
| P8 | 弹窗样式不统一 | dialogs | AI设置/隧道/删除各有差异 |
| P9 | 缺少暗色/亮色切换 | 全局 | 单一主题 |
| P10 | 字体大小不可调 | terminal | 不同屏幕适配差 |

---

## 阶段 1: 信息架构优化（P0-P2）

### 1.1 标题栏升级

```
优化前:
  [>_ AI 运维终端  ●SSH 未连接  等待连接 SSH 会话]  [☰] [AI] [清屏] [−] [□] [×]

优化后:
  [>_  ● 生产网关 · root@10.0.0.12  ▸ 2h 14m  CPU 23%  Mem 45%]  [⚡] [☰] [AI] [−] [□] [×]
       │          │                  │         │       │        │
       │          │                  会话时长   实时CPU  实时内存  快捷操作
       │          服务器名+连接目标
       连接状态灯(绿/黄/红)
```

**涉及文件**: `src/js/statusbar.js`, `src/index.html`, `src/css/`

**实现要点**:
- 连接后立即显示 `服务器名 · user@host`
- 每 5 秒通过 `run_capture_command` 获取 CPU/Mem（`top -bn1` 或 `/proc/stat`）
- 会话计时器增量显示，断开后冻结
- 状态灯颜色: 绿=已连接, 黄=连接中, 红=断开/错误

### 1.2 状态栏重构

```
优化前:
  [● 未连接]                    [DeepSeek] [-- × --]

优化后:
  [● 已连接] [⇅ 12.3 KB/s] [⇵ 5.1 KB/s] [🔒 DPAPI] [DeepSeek v4-pro] [120×40] [🖥 主]
                                                                              │
                                                                              快捷键提示(F1)
```

**涉及文件**: `src/js/statusbar.js`, `src/index.html`

**实现要点**:
- 上下行速率通过统计 terminal data channel 字节数实现
- DPAPI 状态从 `ai_settings_store` 读取
- AI 模型名从 `ai_settings_store` 读取当前激活模型
- 终端尺寸实时更新 `terminal.onResize` 回调
- F1 快捷键弹窗显示所有快捷键列表

### 1.3 AI 面板改为浮层

```
优化前: 右侧固定面板，挤压终端

优化后:
  ┌──────────────────────────────────────┐
  │                终端                   │
  │                                      │
  │         ┌──────────────────┐         │
  │         │  AI 分析面板      │         │  ← 浮层覆盖
  │         │  · 命令建议       │         │     不挤压终端
  │         │  · 风险提示       │         │     Esc 关闭
  │         │  · 恢复建议       │         │     拖拽移动
  │         └──────────────────┘         │
  │                                      │
  └──────────────────────────────────────┘
```

**涉及文件**: `src/js/aiPanel.js`, `src/css/aiPanel.css`, `src/index.html`

**实现要点**:
- `position: fixed` 覆盖在终端上方，右上角固定位置
- 宽度固定 380px，最大高度 70vh，内容溢出可滚动
- Esc 键关闭，空区域点击不关闭（防止误触）
- 拖拽句柄在面板顶部，可移动位置
- AI 按钮在标题栏，点击 toggle 浮层显示/隐藏
- 浮层内状态: 分析中/结果/错误/空引导

---

## 阶段 2: 交互体验优化（P3-P5）

### 2.1 右键上下文菜单

```
终端右键:
  ┌─────────────────────┐
  │ 📋 复制              │  Ctrl+Shift+C
  │ 📌 粘贴              │  Ctrl+Shift+V
  │ ─────────────────── │
  │ 🔍 搜索选中文本       │  Ctrl+Shift+F
  │ 🤖 AI 解释选中内容    │
  │ 📝 发送选中到终端      │
  │ ─────────────────── │
  │ 🖥 新建会话           │  Ctrl+T
  │ ❌ 关闭会话           │  Ctrl+W
  │ 🧹 清屏              │  Ctrl+L
  └─────────────────────┘

文件列表右键:
  ┌─────────────────────┐
  │ 📥 下载              │
  │ 📋 复制路径           │
  │ ✏️ 重命名            │
  │ 🗑 删除              │
  │ ─────────────────── │
  │ 📂 在新标签打开       │
  │ 🔍 文件信息           │
  └─────────────────────┘
```

**涉及文件**: `src/js/contextMenu.js` (新建), `src/js/terminal.js`, `src/js/fileManagerPanel.js`

**实现要点**:
- 单例模式，全局只有一个 context menu DOM
- `xterm.onSelectionChange` 判断是否有选中文本，动态显示 AI 解释选项
- 菜单定位: 计算 viewport 边界，防止溢出
- 点击菜单外自动关闭
- "AI 解释选中内容" → 捕获选中文本 → 发送到 AI 分析浮层
- 文件右键需传递当前选中文件路径

### 2.2 终端内联通知/Toast

```
  ┌──────────────────────────────────────────┐
  │  📤 上传中: nginx.conf → 10.0.0.12:/etc  │  ← Toast 浮层
  │  ████████████░░░░░░░░  68%  2.1MB/s     │  ← 进度条
  └──────────────────────────────────────────┘

  ┌──────────────────────────────┐
  │  ⚠️ 检测到错误输出            │  ← 终端内嵌提示
  │  permission denied            │     不打断操作
  │  [AI 分析] [忽略]             │
  └──────────────────────────────┘
```

**涉及文件**: `src/js/toast.js` (新建), `src/js/terminal.js`, `src-tauri/src/commands/files.rs`

**实现要点**:
- Toast 组件: 右上角叠加层，自动3秒消失，支持手动关闭
- 类型: success/error/warning/info/progress
- 进度类型: 显示百分比+速度+剩余时间，不可自动关闭
- 终端内嵌提示: 在 xterm 上方absolute定位，检测到 `stderr` 输出时显示
- 后端文件操作通过 Tauri event 通知前端进度

### 2.3 终端搜索增强

```
当前: Ctrl+F → prompt("搜索终端输出:")  // 浏览器弹窗

优化:
  ┌──────────────────────────────────┐
  │ 🔍 [nginx_______________] [3/12] │  ← 搜索栏
  │  ↑ ↓ 导航  [Aa] 区分大小写  [.*] 正则  │
  └──────────────────────────────────┘
  终端内匹配项高亮显示
```

**涉及文件**: `src/js/terminalSearch.js` (新建)

**实现要点**:
- 搜索栏定位在终端下方，absolute 定位
- 使用 `xterm.addons.search` (xterm 自带 addon)
- 选项: 区分大小写(CaseSensitive)、正则(Regex)、全词匹配(WholeWord)
- Enter 下一项, Shift+Enter 上一项
- 高亮所有匹配项(使用 xterm decorations API)
- Esc 关闭搜索栏
- 匹配计数实时显示 "3/12"

---

## 阶段 3: 视觉一致性（P6-P7）

### 3.1 统一弹窗设计系统

```css
/* 所有弹窗统一基类 */
.dialog-shell {
  width: min(560px, calc(100vw - 32px));
  border: 1px solid var(--border);
  border-radius: 12px;          /* 统一圆角 */
  padding: 0;
  background: var(--surface-1);
  box-shadow: 0 24px 64px rgba(0,0,0,0.5);  /* 统一阴影 */
}

.dialog-shell::backdrop {
  background: rgba(0,0,0,0.6);   /* 统一遮罩 */
  backdrop-filter: blur(4px);    /* 模糊背景 */
}

.dialog-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 16px 20px;
  border-bottom: 1px solid var(--border);
}

.dialog-body {
  padding: 20px;
  max-height: 60vh;
  overflow-y: auto;
}

.dialog-footer {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  padding: 16px 20px;
  border-top: 1px solid var(--border);
}
```

**涉及文件**: `src/css/dialog.css` (新建/统一), `src/js/aiSettingsModal.js`, `src/js/toolPanelView.js`, `src/js/deleteServer.js`

**实现要点**:
- 提取公共 dialog 样式到 `dialog.css`
- 现有弹窗统一套用 `.dialog-shell` class
- `<dialog>` 原生元素，`.showModal()` 打开
- 按钮统一样式: primary/secondary/danger

### 3.2 主题系统

```css
/* 暗色主题（默认） */
:root, [data-theme="dark"] {
  --bg-primary: #0d1117;
  --bg-secondary: #161b22;
  --bg-tertiary: #21262d;
  --border: #30363d;
  --text-primary: #c9d1d9;
  --text-secondary: #8b949e;
  --accent: #58a6ff;
  --accent-hover: #79c0ff;
  --success: #3fb950;
  --warning: #d29922;
  --danger: #f85149;
}

/* 亮色主题 */
[data-theme="light"] {
  --bg-primary: #ffffff;
  --bg-secondary: #f6f8fa;
  --bg-tertiary: #eaeef2;
  --border: #d0d7de;
  --text-primary: #24292f;
  --text-secondary: #57606a;
  --accent: #0969da;
  --accent-hover: #0550ae;
  --success: #1a7f37;
  --warning: #9a6700;
  --danger: #cf222e;
}

/* Tokyo Night 主题 */
[data-theme="tokyo-night"] {
  --bg-primary: #1a1b26;
  --bg-secondary: #24283b;
  --bg-tertiary: #2f3348;
  --border: #565f89;
  --text-primary: #c0caf5;
  --text-secondary: #7dcfff;
  --accent: #7aa2f7;
  --accent-hover: #89b4fa;
  --success: #9ece6a;
  --warning: #e0af68;
  --danger: #f7768e;
}
```

**涉及文件**: `src/css/themes.css` (新建), `src/css/main.css`, `src/js/themeManager.js` (新建), 所有 CSS 文件

**实现要点**:
- 所有颜色值迁移到 CSS 变量
- `document.documentElement.setAttribute('data-theme', theme)` 切换
- 持久化到 localStorage: `theme: dark|light|tokyo-night`
- 设置入口: 标题栏齿轮按钮或状态栏
- 终端主题独立管理（见 3.3）

### 3.3 终端预设主题

| 名称 | 配色 | 代码 |
|------|------|------|
| 夜间 | 黑底绿字 | `bg:#000000, fg:#d7f9df, cursor:#d7f9df` |
| 白天 | 白底黑字 | `bg:#ffffff, fg:#1a1a1a, cursor:#1a1a1a` |
| 海洋 | 深蓝底白字 | `bg:#0d2030, fg:#e0e8f0, cursor:#e0e8f0` |
| 琥珀 | 黑底琥珀色 | `bg:#0a0a0a, fg:#ffb000, cursor:#ffb000` |
| 矩阵 | 黑底亮绿 | `bg:#000000, fg:#00ff41, cursor:#00ff41` |

**涉及文件**: `src/js/terminal.js`, `src/js/themeManager.js`

**实现要点**:
- 通过 `terminal.options.theme` 设置
- 终端主题与 UI 主题独立，可自由组合
- 右键终端 → 主题选择子菜单
- 用户可在设置中自定义前景/背景/光标色

---

## 阶段 4: 核心功能升级（P8-P10）

### 4.1 多标签终端

```
 ┌─────────────────────────────────────────────────┐
 │ [● 生产网关] [● 测试环境] [● 日志服务器]  [+]   │  ← 标签栏
 ├─────────────────────────────────────────────────┤
 │                                                 │
 │                  终端区域                        │
 │                                                 │
 └─────────────────────────────────────────────────┘
```

**涉及文件**: `src/js/tabManager.js` (新建), `src/js/terminal.js`, `src-tauri/src/commands/terminal.rs`, `src/index.html`

**实现要点**:
- 每个标签维护独立的 `TerminalSession` 实例
- 切换标签实现通过 `xterm.dispose()` + 重新创建，或预创建多个 xterm 实例用 display:none 切换
- 推荐方案: 每个 tab 一个 xterm 实例，通过 CSS `display` 切换可见性，保持状态
- 标签数据结构: `{ id, name, serverId, session, terminal, xterm }`
- 标签右键菜单: 关闭/复制/重命名/改变颜色标记
- 拖拽排序用原生 DragEvent
- `Ctrl+T` 新标签，`Ctrl+W` 关闭当前标签
- 后端需要支持多 session 并存，`terminal_sessions` 改为 `HashMap<String, TerminalSession>`
- 关闭标签时调用 `session.close()` 清理 SSH 连接

### 4.2 分屏终端

```
 ┌────────────────┬────────────────┐
 │   终端 1        │   终端 2        │  ← 水平分屏
 │   (生产网关)    │   (测试环境)    │
 │                │                │
 ├────────────────┴────────────────┤
 │         终端 3 (日志)            │  ← 垂直+水平
 └─────────────────────────────────┘
```

**涉及文件**: `src/js/splitManager.js` (新建), `src/js/terminal.js`, `src/index.html`

**实现要点**:
- `Ctrl+Shift+\` 垂直分屏，`Ctrl+Shift+-` 水平分屏
- 分屏容器用 flexbox: `display: flex; flex-direction: row/column`
- 每个 pane 内有独立的 xterm 实例 + session
- 分隔条可拖拽调整比例（mousedown/mousemove/mouseup）
- 焦点 pane 高亮边框
- 最大 2×2 = 4 个 pane
- 数据流: 键盘输入只发送到焦点 pane

### 4.3 快速连接栏

```
标题栏下方:
  ┌──────────────────────────────────────────────┐
  │ [ssh root@10.0.0.12________] [连接] [▼历史] │  ← 快速连接
  └──────────────────────────────────────────────┘
```

**涉及文件**: `src/js/quickConnect.js` (新建), `src/index.html`

**实现要点**:
- 支持格式: `user@host`, `user@host:port`, `ssh://user@host:port`
- 从已保存服务器列表自动补全
- 回车直接连接，不必点击按钮
- 历史下拉: 最近 10 条连接记录 (localStorage)
- 如果host匹配已有服务器，使用其保存的密码/密钥配置
- 否则弹出密码输入框

---

## 阶段 5: 细节打磨

### 5.1 微交互动画

| 动画 | 触发条件 | 实现 |
|------|----------|------|
| 连接成功脉冲 | SSH 连接成功 | 状态灯 scale 1→1.3→1, 绿色光晕扩散 |
| 复制成功 | Ctrl+C | 终端上方短暂显示 ✓ 勾号，0.5s 消失 |
| 面板滑入 | AI 面板/文件面板打开 | `translateX` + `opacity` transition 0.25s ease |
| 按钮 hover | 鼠标悬停 | `transform: scale(1.02)`, transition 0.15s |
| 焦点指示 | xterm 获焦 | 终端容器 border-color 从灰色过渡到 accent |

**涉及文件**: `src/css/animations.css` (新建), `src/css/main.css`

### 5.2 响应式适配

```css
@media (max-width: 1024px) {
  .sidebar { width: 200px; }
}

@media (max-width: 768px) {
  .sidebar {
    /* 抽屉式 */
    position: fixed;
    left: -280px;
    z-index: 100;
    transition: left 0.3s ease;
  }
  .sidebar.open { left: 0; }
  .mobile-sidebar-overlay { display: block; }  /* 点击遮罩关闭 */
}
```

**涉及文件**: `src/css/responsive.css` (新建), `src/index.html`

### 5.3 可访问性 (A11y)

- 所有按钮加 `aria-label` 属性
- `<dialog>` 元素使用 `aria-labelledby` + `aria-describedby`
- 状态栏区域使用 `role="status"` + `aria-live="polite"`
- 终端容器: `role="application" aria-label="SSH 终端"`
- 高对比度模式: `@media (prefers-contrast: high)` 增强边框和文字对比度
- 焦点环: `:focus-visible { outline: 2px solid var(--accent); }`

---

## 优先级总览

| 优先级 | 项目 | 涉及文件 | 工时 | 用户价值 |
|--------|------|----------|------|----------|
| **P0** | 状态栏升级 + 标题栏连接信息 | statusbar.js, index.html, commands/monitoring.rs | 2h | 🔴 高 |
| **P0** | AI 面板改浮层 | aiPanel.js, aiPanel.css, index.html | 2h | 🔴 高 |
| **P1** | 右键上下文菜单 | contextMenu.js (新), terminal.js, fileManagerPanel.js | 4h | 🟡 中 |
| **P1** | 终端内联通知/Toast | toast.js (新), terminal.js, commands/files.rs | 3h | 🟡 中 |
| **P1** | 终端搜索增强 | terminalSearch.js (新), terminal.js | 3h | 🟡 中 |
| **P2** | 统一弹窗设计 | dialog.css (新), 3个弹窗js | 2h | 🟡 中 |
| **P2** | 主题系统 (3套) | themes.css (新), themeManager.js (新), 所有css | 4h | 🟢 低 |
| **P2** | 终端预设主题 | terminal.js, themeManager.js | 1h | 🟢 低 |
| **P3** | 多标签终端 | tabManager.js (新), terminal.js, commands/terminal.rs | 8h | 🔴 高 |
| **P3** | 分屏终端 | splitManager.js (新), terminal.js | 6h | 🟢 低 |
| **P4** | 快速连接栏 | quickConnect.js (新), index.html | 2h | 🟡 中 |
| **P5** | 微交互动画 | animations.css (新) | 2h | 🟢 低 |
| **P5** | 响应式适配 | responsive.css (新) | 2h | 🟢 低 |
| **P5** | 可访问性 | 全局 aria-* 属性 | 1h | 🟢 低 |

**总计工时**: ~42h (约 5-6 个工作日)

**建议执行顺序**: P0 → P1 → P3(多标签) → P2(主题+弹窗) → P4 → P5

---

## 技术风险

| 风险 | 级别 | 缓解措施 |
|------|------|----------|
| 多标签/分屏导致 Session 管理复杂 | 中 | 先做多标签，稳定后再加分屏 |
| 后端 CPU/Mem 采集指令兼容性 | 低 | `uname` 分流 Linux/BSD/macOS 各自命令 |
| 主题 CSS 变量迁移影响大 | 中 | 分 PR 逐文件替换，保持暗色默认可用 |
| 拖拽分屏分割条性能 | 低 | 使用 `requestAnimationFrame` 节流 |
