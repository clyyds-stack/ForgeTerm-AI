# AI 运维终端 · 全量 UI 开发计划

> 版本: v2.0 | 2026-06-18 | 全量实现 · 不缩减 · 复用成熟类库

---

## 一、技术选型 — 可复用成熟类库

| 库名 | 版本 | GitHub Stars | 用途 | 大小 |
|------|------|-------------|------|------|
| [split.js](https://github.com/nathancahill/split) | 1.6.5 | 3.7k | 可拖拽分屏面板 | ~2KB |
| [toastify-js](https://github.com/apvarun/toastify-js) | 1.12.0 | 1.9k | Toast 通知 | ~4KB |
| [@floating-ui/dom](https://github.com/floating-ui/floating-ui) | 1.7.6 | 30k+ | 上下文菜单/弹出层定位 | ~12KB |
| [SortableJS](https://github.com/SortableJS/Sortable) | 1.15.7 | 30k+ | 标签拖拽排序 / 文件列表拖拽 | ~15KB |
| [driver.js](https://github.com/kamranahmedse/driver.js) | 1.4.0 | 22k+ | 新手引导/功能导览 | ~16KB |
| [@xterm/addon-search](https://github.com/xtermjs/xterm.js) | 0.16.0 | 17k+ | 终端内搜索（含正则） | ~5KB |
| [@xterm/addon-webgl](https://github.com/xtermjs/xterm.js) | 0.19.0 | - | WebGL 渲染加速 | ~20KB |
| [@xterm/addon-ligatures](https://github.com/xtermjs/xterm.js) | 0.10.0 | - | 编程连字(FiraCode等) | ~15KB |
| [@xterm/addon-unicode11](https://github.com/xtermjs/xterm.js) | 0.9.0 | - | Unicode 11 字符宽度 | ~3KB |
| [vanilla-tilt](https://github.com/micku7zu/vanilla-tilt.js) | 1.8.1 | 3.9k | 3D 倾斜微交互(可选) | ~5KB |

**选型原则**:
- 必须 **Vanilla JS**（无框架依赖），与现有技术栈一致
- 必须 **经过市场验证**（GitHub Stars > 1k，持续维护）
- 优先 **轻量级**（避免引入大型依赖拖慢 Tauri 启动速度）
- MIT/Apache-2.0 协议，无商业风险

---

## 二、总体架构

```
┌──────────────────────────────────────────────────────────────────────┐
│                           index.html                                  │
├──────────┬──────────────────────────────┬────────────────────────────┤
│          │       header-bar.js           │                            │
│          │  [logo] [server-info] [quick- │ [window-controls]          │
│          │   connect] [ai-btn] [theme]   │                            │
│ sidebar  ├──────────────────────────────┤                            │
│          │       tab-bar.js              │                            │
│ server   │  [tab1] [tab2] [+]            │                            │
│ list     ├────────────────┬─────────────┤                            │
│          │  split-manager  · split pane  │                            │
│ server  │ ┌──────────────┐┌─────────────┐│                            │
│ status   │ │  xterm.js    ││  xterm.js   ││  ← @xterm/addon-search    │
│          │ │  +search     ││  +webgl     ││    @xterm/addon-webgl     │
│          │ │  +ligatures  ││  +unicode11 ││    @xterm/addon-ligatures │
│          │ └──────────────┘└─────────────┘│    @xterm/addon-unicode11 │
│          ├────────────────────────────────┤                           │
│          │       file-panel (dock)         │                           │
│          ├────────────────────────────────┤                           │
│          │       status-bar.js             │                           │
├──────────┴────────────────────────────────┴──────────────────────────┤
│  浮层:  ai-panel.js (floating-ui)  │  toast.js (toastify)             │
│  浮层:  context-menu.js (floating-ui) │  guide.js (driver.js)         │
└──────────────────────────────────────────────────────────────────────┘
```

---

## 三、分阶段实施计划

### 阶段 0: 基础设施 (Day 1)

建立所有 UI 层共用的基础模块，后续阶段依赖于此。

#### 0.1 安装依赖

```bash
npm install split.js toastify-js @floating-ui/dom sortablejs driver.js
npm install @xterm/addon-search @xterm/addon-webgl @xterm/addon-ligatures @xterm/addon-unicode11
```

#### 0.2 CSS 变量设计系统

```
新建: src/css/variables.css
├── :root / [data-theme="dark"]   — 暗色主题（默认）
├── [data-theme="light"]          — 亮色主题
├── [data-theme="tokyo-night"]    — Tokyo Night 主题
├── .theme-matrix                  — 矩阵主题（终端专用）
├── .theme-ocean                   — 海洋主题（终端专用）
├── .theme-amber                   — 琥珀主题（终端专用）
├── .theme-retro                   — 复古主题（终端专用）
└── @media (prefers-contrast: high) — 高对比度可访问性
```

CSS 变量清单（完整）:

```css
/* === 全局色板 === */
--color-bg-primary
--color-bg-secondary
--color-bg-tertiary
--color-bg-elevated      /* 浮层/弹窗背景 */
--color-border
--color-border-hover
--color-text-primary
--color-text-secondary
--color-text-tertiary
--color-text-disabled
--color-accent
--color-accent-hover
--color-success
--color-success-bg
--color-warning
--color-warning-bg
--color-danger
--color-danger-bg
--color-info
--color-info-bg

/* === 排版 === */
--font-family-mono: 'Cascadia Code', 'Fira Code', 'JetBrains Mono', 'Consolas', monospace
--font-family-sans: -apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif
--font-size-xs: 11px
--font-size-sm: 12px
--font-size-base: 13px
--font-size-lg: 14px
--font-size-xl: 16px
--line-height: 1.5

/* === 间距 === */
--spacing-xs: 2px
--spacing-sm: 4px
--spacing-md: 8px
--spacing-lg: 12px
--spacing-xl: 16px
--spacing-2xl: 24px

/* === 圆角 === */
--radius-sm: 4px
--radius-md: 8px
--radius-lg: 12px
--radius-full: 999px

/* === 阴影 === */
--shadow-sm: 0 1px 3px rgba(0,0,0,0.3)
--shadow-md: 0 4px 12px rgba(0,0,0,0.4)
--shadow-lg: 0 8px 32px rgba(0,0,0,0.5)
--shadow-xl: 0 24px 64px rgba(0,0,0,0.6)

/* === 过渡 === */
--transition-fast: 0.1s ease
--transition-normal: 0.2s ease
--transition-slow: 0.3s ease

/* === 布局 === */
--sidebar-width: 260px
--sidebar-collapsed-width: 48px
--header-height: 36px
--statusbar-height: 24px
--tab-height: 32px
--dock-min-height: 120px
```

#### 0.3 事件总线

```
新建: src/js/eventBus.js
├── EventBus 单例
├── on(event, callback)
├── off(event, callback)
├── emit(event, data)
├── once(event, callback)
└── 全局事件常量: EVENTS = { CONNECT, DISCONNECT, FILE_UPLOAD, ... }
```

目的: 解耦各模块通信，替代直接函数调用。例如文件上传进度通过 eventBus 通知 toast 和 statusbar。

#### 0.4 主题管理器

```
新建: src/js/themeManager.js
├── ThemeManager 单例
├── init()                      — 从 localStorage 恢复
├── setUITheme('dark'|'light'|'tokyo-night')
├── setTerminalTheme('night'|'light'|'ocean'|'amber'|'matrix'|'retro')
├── applyToXterm(xtermInstance) — 应用终端主题到指定 xterm
├── getTerminalThemes()         — 返回预设列表
└── on('change', callback)      — 主题变更通知（通过 eventBus）
```

---

### 阶段 1: 信息架构重构 (Day 1-2)

#### 1.1 标题栏升级

```
涉及文件:
  重构: src/js/headerBar.js (替换原 titlebar 逻辑)
  新建: src/css/headerBar.css

原文件: src/js/windowControls.js, src/index.html (titlebar 部分)

功能清单:
├── Logo + 应用名
├── 连接状态指示灯 (●绿/◉黄/○红)
├── 服务器名 · user@host 显示
├── 会话计时器 (HH:MM:SS 递增)
├── CPU 使用率 (实时, 5s 轮询)
├── 内存使用率 (实时, 5s 轮询)
├── 快捷连接输入框 (阶段 4.3 集成)
├── AI 面板切换按钮 (带未读小红点)
├── 主题切换按钮 (亮/暗循环)
├── 设置齿轮按钮 (AI 设置弹窗)
└── 窗口控制按钮 (最小化/最大化/关闭)
```

**实时指标采集**: 后端新增 Tauri 命令 `get_server_metrics`:
```rust
#[tauri::command]
async fn get_server_metrics(session_id: String) -> Result<ServerMetrics, String> {
    // 通过 SSH session 执行: top -bn1 | head -5  (Linux)
    // 或: vm_stat + sysctl -n hw.logicalcpu (macOS)
    // 解析 CPU/Mem 数值，返回结构化数据
}
```

#### 1.2 状态栏重构

```
涉及文件:
  重构: src/js/statusbar.js
  新建: src/css/statusbar.css

功能清单:
├── 连接状态文字
├── 上传速率 (⇅ xx.x KB/s) — 统计 data channel 字节
├── 下载速率 (⇵ xx.x KB/s)
├── 加密状态 (🔒 DPAPI / 🔓 明文)
├── AI 模型名 (DeepSeek v4-pro / v4-flash)
├── 终端尺寸 (cols×rows)
├── 当前标签索引 (标签 1/3)
└── 快捷键提示 (F1 帮助)
```

#### 1.3 AI 面板浮层化

```
涉及文件:
  重构: src/js/aiPanel.js
  重构: src/css/aiPanel.css

集成依赖: @floating-ui/dom (浮层定位)

功能清单:
├── 浮层模式 (position: fixed + floating-ui 定位)
├── 默认位置: 终端右上角, 距边缘 16px
├── 尺寸: width: 380px, max-height: 70vh
├── 拖拽移动 (顶部拖拽句柄, 用 floating-ui 的 autoUpdate)
├── 最小化 (收起为标题栏小图标)
├── 展开/收起动画 (transition: opacity + transform 0.25s)
├── Esc 关闭
├── AI 分析状态: idle / loading / result / error
├── 上下文摘要区: 最近 5 条终端输出
├── 分析结果区: 命令建议 + 风险提示 + 恢复建议
├── 一键复制命令按钮
├── 一键执行按钮 (直接发送到终端)
└── 历史记录 (最近 20 条分析)
```

---

### 阶段 2: 交互增强 (Day 2-3)

#### 2.1 右键上下文菜单

```
新建: src/js/contextMenu.js
新建: src/css/contextMenu.css

集成依赖: @floating-ui/dom (智能定位,防止溢出)

设计: ContextMenu 单例, 全局只有一个 DOM

API:
  ContextMenu.show(items, x, y)  — 在指定位置显示菜单
  ContextMenu.hide()              — 隐藏菜单
  ContextMenu.register(scope, items) — 注册场景菜单

菜单注册表:
├── scope: 'terminal'
│   ├── 复制 (Ctrl+Shift+C)
│   ├── 粘贴 (Ctrl+Shift+V)
│   ├── [分隔线]
│   ├── 搜索选中文本 (Ctrl+Shift+F)      — 打开搜索栏并预填
│   ├── AI 解释选中内容                  — 发送到 AI 浮层
│   ├── 发送选中到终端                   — 粘贴并执行
│   ├── [分隔线]
│   ├── 新建会话 (Ctrl+T)
│   ├── 垂直分屏 (Ctrl+Shift+\)
│   ├── 水平分屏 (Ctrl+Shift+-)
│   ├── 关闭当前标签 (Ctrl+W)
│   └── 清屏 (Ctrl+L)
│
├── scope: 'file'
│   ├── 下载
│   ├── 复制路径
│   ├── 重命名
│   ├── 删除 (红色)
│   ├── [分隔线]
│   ├── 文件信息 (权限/大小/修改时间)
│   └── 用编辑器打开 (如果有)
│
├── scope: 'tab'
│   ├── 重命名标签
│   ├── 复制标签
│   ├── 改变标签颜色标记
│   └── 关闭标签
│
└── scope: 'server-list'
    ├── 连接
    ├── 编辑
    ├── 删除 (红色)
    └── 复制连接信息
```

**智能定位**: `@floating-ui/dom` 自动计算最佳弹出方向，避免溢出 viewport。

#### 2.2 Toast 通知系统

```
新建: src/js/toast.js
新建: src/css/toast.css

集成依赖: toastify-js (基础 Toast) + 自定义进度条扩展

API:
  toast.success(message, options)
  toast.error(message, options)
  toast.warning(message, options)
  toast.info(message, options)
  toast.progress(id, message, percent)  — 可更新的进度条
  toast.dismiss(id)

类型映射:
├── success → 绿色, ✓ 图标, 自动 3s 消失
├── error   → 红色, ✕ 图标, 手动关闭
├── warning → 黄色, ⚠ 图标, 自动 5s 消失
├── info    → 蓝色, ℹ 图标, 自动 3s 消失
└── progress → 带进度条, 不自动关闭, 百分比+速度+ETA

集成的通知触发点:
├── SSH 连接成功 → toast.success("已连接到 生产网关")
├── SSH 连接断开 → toast.error("与 生产网关 的连接已断开")
├── 文件上传开始 → toast.progress(uploadId, "nginx.conf → /etc/nginx/", 0)
├── 文件上传进度 → toast.progress(uploadId, ..., percent)  [Tauri event 驱动]
├── 文件上传完成 → toast.success("nginx.conf 上传完成")
├── 文件下载同上传
├── AI 分析完成   → toast.info("AI 分析完成，按 Ctrl+Shift+A 查看")
├── 命令执行错误  → toast.error("命令执行失败: permission denied")
└── 复制成功      → toast.success("已复制到剪贴板 ✓")
```

#### 2.3 终端搜索增强

```
新建: src/js/terminalSearch.js
新建: src/css/terminalSearch.css

集成依赖: @xterm/addon-search (xterm 官方搜索 addon)

功能清单:
├── Ctrl+Shift+F 打开搜索栏
├── 搜索栏固定在终端底部, 半透明背景
├── 输入框 + 匹配计数 (当前/总数)
├── 导航按钮: ↑ 上一项, ↓ 下一项 (或 Enter/Shift+Enter)
├── 选项开关:
│   ├── [Aa] 区分大小写 (CaseSensitive)
│   ├── [.*] 正则表达式 (Regex)
│   └── [W]  全词匹配 (WholeWord)
├── 所有匹配项高亮 (xterm decorations API)
├── 当前匹配项特殊高亮 (不同颜色)
├── Esc 关闭搜索栏
├── 选中文本后 Ctrl+Shift+F → 自动填充搜索词
└── 搜索结果缩略指示条 (终端右侧滚动条上的标记)
```

---

### 阶段 3: 弹窗统一化与对话框系统 (Day 2)

#### 3.1 统一对话框组件

```
新建: src/js/dialog.js
新建: src/css/dialog.css

基于原生 <dialog> 元素 + CSS 变量

API:
  Dialog.alert(title, message, options)        — 提示框
  Dialog.confirm(title, message, options)      — 确认框, 返回 Promise<boolean>
  Dialog.prompt(title, message, options)       — 输入框, 返回 Promise<string|null>
  Dialog.custom(title, contentFn, options)     — 自定义内容, 传入渲染函数
  Dialog.show(element, options)                — 通用对话框

统一结构:
  .dialog-shell > .dialog-header + .dialog-body + .dialog-footer

迁移现有弹窗:
├── AI 设置弹窗 → Dialog.custom('AI 设置', renderAISettings)
├── 隧道配置弹窗 → Dialog.custom('SSH 隧道', renderTunnelConfig)
├── 删除服务器确认 → Dialog.confirm('删除服务器', '确定删除 xxx?')
├── 新建服务器 → Dialog.custom('新建服务器', renderServerForm)
└── 快捷键帮助 (F1) → Dialog.alert('快捷键', renderShortcuts)
```

---

### 阶段 4: 多标签 & 分屏 (Day 3-5)

#### 4.1 多标签终端

```
新建: src/js/tabManager.js
新建: src/css/tabManager.css

集成依赖: SortableJS (标签拖拽排序)

后端改造:
  修改: src-tauri/src/commands/terminal.rs
  └── terminal_sessions: Arc<Mutex<HashMap<String, TerminalSession>>>
      每个标签一个独立的 session_id

数据结构:
  TabData = {
    id: string,           // 唯一标识 (uuid)
    name: string,         // 标签显示名 (默认: 服务器名)
    serverId: string,     // 关联的服务器 ID
    sessionId: string,    // 后端 TerminalSession ID
    color: string|null,   // 标签颜色标记
    active: boolean,
    terminal: Terminal,   // xterm.js 实例
    fitAddon: FitAddon,
    searchAddon: SearchAddon,
    webglAddon: WebglAddon,
  }

功能清单:
├── 标签栏渲染 (flex 布局, 溢出水平滚动)
├── [+] 按钮新建标签 → 弹出服务器选择
├── 点击标签切换激活
├── 双击标签 → 重命名 (内联编辑)
├── 标签右键菜单 (scope: 'tab')
├── 标签拖拽排序 (SortableJS, 动画)
├── 标签颜色标记 (8色选择)
├── Ctrl+T 新建标签
├── Ctrl+W 关闭当前标签
├── Ctrl+Tab / Ctrl+Shift+Tab 切换标签
├── 关闭标签时 → 清理 xterm + 关闭 SSH session
├── 标签状态图标: ● 已连接 / ◉ 连接中 / ○ 未连接
├── 标签关闭确认 (如果 session 活跃中)
└── 只有一个标签时隐藏关闭按钮
```

**xterm 实例管理**: 预创建并缓存，切换标签时通过 CSS `display` 控制可见性（不 dispose），保持终端状态完整。

#### 4.2 分屏终端

```
新建: src/js/splitManager.js
新建: src/css/splitManager.css

集成依赖: split.js (拖拽分隔条)

架构:
  SplitPane (容器)
  ├── row (flex-direction: row) 或 column (flex-direction: column)
  │   ├── Pane1: { xterm, session }
  │   ├── split.js gutter (可拖拽分隔条, 6px 宽)
  │   └── Pane2: { xterm, session }
  └── 嵌套 Pane (Pane 内可以继续分屏)

数据结构:
  SplitTree = {
    type: 'leaf' | 'row' | 'column',
    // leaf: { tabId, xterm, session }
    // row/column: { children: [SplitTree, SplitTree], sizes: [number, number] }
  }

功能清单:
├── Ctrl+Shift+\ → 垂直分屏 (左右)
├── Ctrl+Shift+- → 水平分屏 (上下)
├── 分隔条拖拽调整比例 (split.js 处理)
├── 分隔条加宽到 6px, hover 高亮
├── 焦点 pane 蓝色边框
├── 键盘输入 → 仅发送到焦点 pane
├── 单击 pane → 切换焦点
├── Ctrl+Shift+W → 关闭焦点 pane
├── 最大 2×2 = 4 个 pane
├── 当某个 pane 关闭时, 相邻 pane 自动扩展
├── 所有 pane 共用同一个 tab 的 session (同级分屏)
│   或每个 pane 独立 session (不同服务器分屏) ← 推荐
└── 分屏状态持久化到布局缓存
```

**split.js 集成**:
```javascript
import Split from 'split.js';

// 垂直分屏
Split(['#pane-1', '#pane-2'], {
  direction: 'horizontal',  // split.js 术语: horizontal = 左右分栏
  sizes: [50, 50],
  minSize: 200,
  gutterSize: 6,
  cursor: 'col-resize',
});
```

#### 4.3 快速连接栏

```
新建: src/js/quickConnect.js
新建: src/css/quickConnect.css

集成依赖: @floating-ui/dom (历史下拉定位)

功能清单:
├── 位于标题栏下方, 标签栏上方
├── 输入框带 placeholder: "ssh user@host:port"
├── 支持格式:
│   ├── user@host
│   ├── user@host:port
│   └── ssh://user@host:port
├── 历史下拉 (最近 10 条, localStorage)
├── 自动补全 (匹配已保存服务器)
├── 回车连接
├── 无匹配服务器 → 弹出密码输入
├── 匹配已有服务器 → 使用保存的凭据
└── 可折叠 (默认展开, 点击收起箭头隐藏)
```

---

### 阶段 5: 文件管理增强 (Day 5-6)

#### 5.1 文件传输进度

```
重构: src/js/fileManagerPanel.js
重构: src/css/fileManagerPanel.css

功能清单:
├── dock 底部传输队列区
├── 每项传输显示:
│   ├── 图标: 📤 上传 / 📥 下载
│   ├── 文件名 → 目标路径
│   ├── 进度条 (百分比)
│   ├── 传输速度 (KB/s 或 MB/s)
│   ├── 剩余时间 (ETA)
│   ├── 暂停/继续/取消 按钮
│   └── 状态: 等待中 / 传输中 / 完成 / 失败
├── 并发限制: 最多 2 个同时传输
├── 完成后 3 秒自动从队列移除
├── 失败项保留, 可重试
├── 传输历史总览按钮
├── 全局进度: dock 标题栏显示 "2 个传输中"
└── 通过 eventBus 接收后端进度更新
```

**后端改造** (`commands/files.rs`):
- `upload_file` / `download_file` 返回 `task_id`
- 通过 Tauri event `file://transfer-progress` 推送进度
- 前端 eventBus 监听 → toast.progress() 更新

#### 5.2 文件列表优化

```
重构: src/css/fileManagerPanel.css (样式部分)

功能清单:
├── 表头排序: 点击名称/大小/时间排序
├── 排序指示箭头 ▲/▼
├── 文件图标按类型: 📁 目录 / 📄 文本 / 🖼 图片 / ⚙️ 配置 / 🗜 压缩
├── 行 hover 高亮
├── 目录双击进入, 面包屑导航
├── 文件双击下载(小文件)/预览(文本文件)
├── 多选模式: Ctrl+点击 / Shift+点击
├── 批量操作: 批量下载(打包 zip) / 批量删除
├── 地址栏: 可直接输入路径跳转
└── 刷新按钮(手动) + 自动刷新开关(5s 轮询)
```

#### 5.3 SFTP 集成 (来自 russh 迁移计划)

```
修改: src-tauri/src/russh_client.rs (已完成)
新建: src-tauri/src/sftp_worker.rs   (rusth 迁移计划阶段1)
集成: Tauri 命令调用 SFTP, 替代 shell 命令
```

---

### 阶段 6: 服务器管理增强 (Day 6)

#### 6.1 服务器分组

```
涉及文件: src/js/serverList.js, src/css/serverList.css

功能清单:
├── 默认分组: "全部" / "生产环境" / "测试环境" / "未分组"
├── 新建分组按钮
├── 右键服务器 → 移动到分组
├── 拖拽服务器到目标分组 (SortableJS 跨列表拖拽)
├── 分组折叠/展开 (带计数 badge)
├── 分组重命名
├── 分组删除 (服务器移到"未分组")
├── 搜索过滤 (实时, 按名称/IP)
├── 排序: 按名称 / 最近连接时间
└── 分组数据持久化到 localStorage
```

#### 6.2 服务器状态监控

```
重构: src/js/serverStatus.js
后端新增: src-tauri/src/commands/monitoring.rs (已有部分)

功能清单:
├── 每个服务器卡片显示:
│   ├── 名称 + IP
│   ├── 连接状态
│   ├── CPU 使用率 (进度环)
│   ├── 内存使用率 (进度环)
│   ├── 磁盘使用率 (进度环)
│   └── 运行时间 (uptime)
├── 批量刷新 / 自动刷新 (10s)
├── 告警阈值: CPU > 90% / Mem > 90% / Disk > 85%
├── 告警时卡片边框变红 + 闪烁动画
├── 离线服务器灰色显示
└── 详情弹窗: 点击卡片展开 (进程列表 / 网络 / 磁盘)
```

---

### 阶段 7: 新手引导 (Day 6)

#### 7.1 Driver.js 导览

```
新建: src/js/guide.js

集成依赖: driver.js

功能清单:
├── 首次启动自动弹出
├── 引导步骤:
│   ├── Step 1: 侧栏 — "在这里管理你的服务器列表"
│   ├── Step 2: 快速连接 — "直接输入 SSH 地址快速连接"
│   ├── Step 3: 终端 — "主要工作区，支持多标签和分屏"
│   ├── Step 4: AI 按钮 — "AI 可以分析终端输出、建议命令"
│   ├── Step 5: 文件管理 — "远程文件浏览器，支持上传下载"
│   └── Step 6: 快捷键 — "按 F1 查看所有快捷键"
├── "不再显示" 复选框 (localStorage)
├── 帮助菜单中可重新触发
└── driver.js 高亮框样式匹配暗色主题
```

---

### 阶段 8: 细节打磨 (Day 7)

#### 8.1 动画系统

```
新建: src/css/animations.css

动画清单:
├── @keyframes pulse-green    — 连接成功脉冲 (状态灯)
├── @keyframes pulse-red      — 连接失败告警
├── @keyframes slide-in-right — 面板从右侧滑入
├── @keyframes slide-up       — Toast 从底部滑入
├── @keyframes fade-in        — 弹窗淡入
├── @keyframes scale-in       — 右键菜单弹出
├── @keyframes check-pop      — 复制成功 ✓ 动画
├── @keyframes spin           — 加载旋转器
├── @keyframes shimmer        — 骨架屏闪烁 (加载状态)
└── transition 辅助类:
    .transition-colors .transition-opacity .transition-transform
```

#### 8.2 快捷键系统

```
新建: src/js/keyboardShortcuts.js (已有, 需扩展)

完整快捷键表:
├── 终端:
│   ├── Ctrl+Shift+C      复制选中
│   ├── Ctrl+Shift+V      粘贴
│   ├── Ctrl+Shift+F      搜索
│   ├── Ctrl+L            清屏
│   ├── Ctrl+Shift+A      打开 AI 面板
│   ├── Ctrl+T            新建标签
│   ├── Ctrl+W            关闭标签
│   ├── Ctrl+Tab          下一标签
│   ├── Ctrl+Shift+Tab    上一标签
│   ├── Ctrl+1~9          切换到第 N 标签
│   ├── Ctrl+Shift+\      垂直分屏
│   ├── Ctrl+Shift+-      水平分屏
│   └── Ctrl+Shift+W      关闭焦点 pane
│
├── 全局:
│   ├── F1                快捷键帮助
│   ├── Ctrl+Shift+P      快速连接
│   ├── Ctrl+Shift+S      切换服务器面板
│   ├── Ctrl+Shift+F      切换文件面板
│   ├── Ctrl+Shift+T      切换主题 (暗/亮)
│   └── Ctrl+Shift+G      开启导览
│
└── F1 快捷键帮助弹窗 → Dialog.custom('快捷键', renderShortcuts)
```

#### 8.3 可访问性 (A11y)

```
涉及文件: 全局 HTML 模板 + CSS

清单:
├── 所有 <button> → aria-label
├── <dialog> → aria-labelledby + aria-describedby
├── statusbar → role="status" + aria-live="polite"
├── 终端 → role="application" aria-label="SSH 终端"
├── 文件列表 → role="treegrid" (如有)
├── 主题切换按钮 → aria-label="切换主题 (当前: 暗色)"
├── :focus-visible → 2px solid accent 焦点环 (全局)
├── [aria-expanded] 用于折叠面板
├── 高对比度 → @media (prefers-contrast: high)
├── 减少动画 → @media (prefers-reduced-motion: reduce)
└── 所有颜色满足 WCAG AA 对比度 ≥ 4.5:1
```

#### 8.4 响应式适配

```
新建: src/css/responsive.css

断点:
├── ≥ 1280px: 完整布局 (默认)
├── 1024-1279px: 侧栏缩窄至 200px
├── 768-1023px: 侧栏抽屉式 (click 展开/收起)
├── < 768px: 侧栏全屏覆盖, 文件面板自动隐藏
└── 移动端(触摸): 增大点击区域, 禁用右键菜单
```

---

## 四、文件结构总览（完成后）

```
tauri-version/src/
├── index.html                          # 主入口 (更新)
├── main.js                             # 主入口 JS (更新, 模块注册)
├── js/
│   ├── eventBus.js                     # 新建: 事件总线
│   ├── themeManager.js                 # 新建: 主题管理器
│   ├── headerBar.js                    # 重构: 标题栏
│   ├── statusbar.js                    # 重构: 状态栏
│   ├── aiPanel.js                      # 重构: AI 浮层
│   ├── dialog.js                       # 新建: 统一对话框
│   ├── contextMenu.js                  # 新建: 右键菜单
│   ├── toast.js                        # 新建: Toast 通知
│   ├── terminalSearch.js              # 新建: 终端搜索
│   ├── tabManager.js                   # 新建: 多标签
│   ├── splitManager.js                 # 新建: 分屏
│   ├── quickConnect.js                 # 新建: 快速连接
│   ├── fileManagerPanel.js            # 重构: 文件管理
│   ├── serverList.js                   # 重构: 服务器分组
│   ├── serverStatus.js                 # 重构: 服务器监控
│   ├── keyboardShortcuts.js           # 扩展: 完整快捷键
│   ├── guide.js                        # 新建: 新手导览
│   └── windowControls.js              # 保留: 窗口控制
│
├── css/
│   ├── variables.css                   # 新建: CSS 变量
│   ├── themes.css                      # 新建: 主题定义
│   ├── animations.css                  # 新建: 动画
│   ├── responsive.css                  # 新建: 响应式
│   ├── headerBar.css                   # 新建
│   ├── statusbar.css                   # 新建
│   ├── aiPanel.css                     # 重构
│   ├── dialog.css                      # 新建
│   ├── contextMenu.css                 # 新建
│   ├── toast.css                       # 新建
│   ├── terminalSearch.css             # 新建
│   ├── tabManager.css                  # 新建
│   ├── splitManager.css                # 新建
│   ├── quickConnect.css                # 新建
│   ├── fileManagerPanel.css           # 重构
│   ├── serverList.css                  # 重构
│   └── style.css                       # 合并精简
│
src-tauri/src/
├── commands/
│   ├── terminal.rs                     # 扩展: 多 session 管理
│   ├── files.rs                        # 扩展: 进度推送
│   └── monitoring.rs                   # 扩展: 实时指标
│
├── russh_client.rs                     # SFTP 客户端
├── sftp_worker.rs                      # 新建: SFTP 后台任务 (russh 迁移)
└── terminal_session.rs                # 扩展: 多实例支持
```

---

## 五、依赖清单

### npm 依赖

```bash
npm install split.js toastify-js @floating-ui/dom sortablejs driver.js
npm install @xterm/addon-search @xterm/addon-webgl @xterm/addon-ligatures @xterm/addon-unicode11
```

| 包名 | 版本 | 用途 | 阶段 |
|------|------|------|------|
| split.js | ^1.6.5 | 分屏拖拽分隔条 | 阶段4 |
| toastify-js | ^1.12.0 | Toast 通知 | 阶段2 |
| @floating-ui/dom | ^1.7.6 | 弹出层/菜单定位 | 阶段1,2,4 |
| sortablejs | ^1.15.7 | 标签+列表拖拽排序 | 阶段4,6 |
| driver.js | ^1.4.0 | 新手引导 | 阶段7 |
| @xterm/addon-search | ^0.16.0 | 终端搜索 | 阶段2 |
| @xterm/addon-webgl | ^0.19.0 | 终端 WebGL 渲染 | 阶段0 |
| @xterm/addon-ligatures | ^0.10.0 | 编程连字 | 阶段0 |
| @xterm/addon-unicode11 | ^0.9.0 | Unicode 字符宽度 | 阶段0 |

### Cargo 依赖

| 包名 | 版本 | 用途 |
|------|------|------|
| russh | 0.61 | 纯 Rust SSH 客户端 |
| russh-sftp | 2.3 | SFTP 文件操作 |
| tokio | 1.x | 异步运行时 |

---

## 六、工时估算

| 阶段 | 内容 | 前端 | 后端 | 合计 |
|------|------|------|------|------|
| 0 | 基础设施 (CSS变量/事件总线/主题/依赖安装) | 4h | — | **4h** |
| 1 | 信息架构 (标题栏/状态栏/AI浮层) | 6h | 2h | **8h** |
| 2 | 交互增强 (右键菜单/Toast/终端搜索) | 8h | 1h | **9h** |
| 3 | 弹窗统一化 | 3h | — | **3h** |
| 4 | 多标签 & 分屏 | 12h | 6h | **18h** |
| 5 | 文件管理增强 (进度/排序/SFTP) | 6h | 4h | **10h** |
| 6 | 服务器管理 (分组/监控) | 6h | 2h | **8h** |
| 7 | 新手引导 (Driver.js) | 2h | — | **2h** |
| 8 | 细节打磨 (动画/快捷键/A11y/响应式) | 6h | — | **6h** |

| **总计** | | **53h** | **15h** | **68h** |
| **工作日 (8h/天)** | | | | **~8.5 天** |

---

## 七、开发顺序建议

```
Day 1 ─── 阶段0 基础设施 ──→ 阶段1 信息架构
Day 2 ─── 阶段2 交互增强 ──→ 阶段3 弹窗统一化
Day 3 ─── 阶段4 多标签 (开始)
Day 4 ─── 阶段4 多标签 (完成) ──→ 阶段4 分屏
Day 5 ─── 阶段5 文件管理增强
Day 6 ─── 阶段6 服务器管理 ──→ 阶段7 新手引导
Day 7 ─── 阶段8 细节打磨
Day 8 ─── 测试 / Bug 修复 / 文档 (缓冲)
```

---

## 八、技术风险 & 缓解

| 风险 | 概率 | 影响 | 缓解措施 |
|------|------|------|----------|
| split.js 与 xterm resize 冲突 | 中 | 终端尺寸错乱 | 分屏后手动调用 `fitAddon.fit()`；debounce resize 事件 |
| sortablejs + tab 拖拽性能 | 低 | 大量标签卡顿 | 限制标签上限 20 个；关闭时销毁 session 释放内存 |
| toastify-js 进度条不满足需求 | 中 | 需自定义扩展 | 封装 toast.progress() 使用原生 DOM 进度条，toastify 仅用于基础通知 |
| driver.js 高亮框样式问题 | 低 | 与暗色主题不匹配 | driver.js 支持自定义 className，覆盖样式即可 |
| WebGL 渲染器兼容性 | 低 | 旧设备无 WebGL2 | fallback 到 Canvas 渲染器 (默认) |
| 多 session 内存开销 | 中 | 5+ session 内存压力 | 每个 session ~20MB，限制同时活跃 session 数；闲置 session 可 suspend |
| floating-ui 在 <dialog> 内定位 | 低 | 弹出层位置偏移 | <dialog> 创建新 stacking context，floating-ui 需以 dialog 内元素为 reference |
