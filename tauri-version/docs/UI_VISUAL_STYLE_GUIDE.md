# AI 运维终端 — UI 视觉样式规范（颜色 · 字体 · 排版 · 尺寸）

> **版本:** 1.0 | **日期:** 2026-06-22 | **适用范围:** `ai-operations-assistant-tauri` 全项目

---

## 目录

1. [色彩系统](#1-色彩系统)
2. [字体系统](#2-字体系统)
3. [间距系统](#3-间距系统)
4. [圆角系统](#4-圆角系统)
5. [阴影系统](#5-阴影系统)
6. [过渡动画系统](#6-过渡动画系统)
7. [布局尺寸系统](#7-布局尺寸系统)
8. [Z-Index 层级系统](#8-z-index-层级系统)
9. [滚动条样式](#9-滚动条样式)
10. [各组件视觉规格](#10-各组件视觉规格)

---

## 1. 色彩系统

### 1.1 暗色主题（默认 `[data-theme="dark"]`）

```
┌────────────────────────────────────────────────────────────────────┐
│                         背景色层                                    │
├───────────────────────┬────────────────────────────────────────────┤
│ --color-bg-primary    │ #0d1117  最深背景（app 根容器）              │
│ --color-bg-secondary  │ #161b22  次背景（标题栏、侧栏）              │
│ --color-bg-tertiary   │ #21262d  三级背景（面板、卡片）              │
│ --color-bg-elevated   │ #1c2128  浮层背景（弹窗、弹出框）            │
│ --color-bg-input      │ #0d1117  输入框背景                          │
│ --color-bg-hover      │ #1c2128  hover 状态                         │
│ --color-bg-active     │ #292e36  active/pressed 状态                │
├───────────────────────┼────────────────────────────────────────────┤
│                         边框色                                      │
├───────────────────────┬────────────────────────────────────────────┤
│ --color-border        │ #30363d  主边框                              │
│ --color-border-hover  │ #484f58  hover 边框                          │
│ --color-border-focus  │ #58a6ff  focus 边框（蓝色）                  │
│ --color-border-subtle │ #21262d  微边框（分隔线）                    │
├───────────────────────┼────────────────────────────────────────────┤
│                         文字色                                      │
├───────────────────────┬────────────────────────────────────────────┤
│ --color-text-primary  │ #c9d1d9  主文字                              │
│ --color-text-secondary│ #8b949e  次要文字                            │
│ --color-text-tertiary │ #6e7681  辅助文字                            │
│ --color-text-disabled │ #484f58  禁用文字                            │
│ --color-text-inverse  │ #0d1117  反色文字（深色底白字变深色底深字）   │
│ --color-text-link     │ #58a6ff  链接色                              │
└───────────────────────┴────────────────────────────────────────────┘
```

**语义色：**

| 变量 | 色值 | 用途 |
|------|------|------|
| `--color-accent` | `#58a6ff` | 主强调色（按钮、链接、激活态） |
| `--color-accent-hover` | `#79c0ff` | 强调色 hover |
| `--color-accent-muted` | `rgba(88,166,255,0.15)` | 强调色弱化背景 |
| `--color-success` | `#3fb950` | 成功/已连接/绿色 |
| `--color-success-bg` | `rgba(63,185,80,0.12)` | 成功背景 |
| `--color-success-border` | `rgba(63,185,80,0.3)` | 成功边框 |
| `--color-warning` | `#d29922` | 警告/连接中/黄色 |
| `--color-warning-bg` | `rgba(210,153,34,0.12)` | 警告背景 |
| `--color-warning-border` | `rgba(210,153,34,0.3)` | 警告边框 |
| `--color-danger` | `#f85149` | 危险/错误/红色 |
| `--color-danger-bg` | `rgba(248,81,73,0.12)` | 危险背景 |
| `--color-danger-border` | `rgba(248,81,73,0.3)` | 危险边框 |
| `--color-danger-hover` | `#ff7b72` | 危险色 hover |
| `--color-info` | `#79c0ff` | 信息/青色 |
| `--color-info-bg` | `rgba(121,192,255,0.12)` | 信息背景 |

**状态指示灯：**

| 变量 | 色值 | 状态 |
|------|------|------|
| `--color-dot-connected` | `#3fb950` | 已连接 |
| `--color-dot-connecting` | `#d29922` | 连接中 |
| `--color-dot-disconnected` | `#f85149` | 已断开/错误 |
| `--color-dot-idle` | `#484f58` | 空闲 |

**遮罩：**

| 变量 | 色值 | 用途 |
|------|------|------|
| `--color-overlay` | `rgba(0,0,0,0.6)` | 弹窗背景遮罩 |
| `--color-overlay-light` | `rgba(0,0,0,0.3)` | 浅遮罩 |

**兼容别名（旧代码使用）：**

| 别名 | 映射到 |
|------|--------|
| `--tokyo-bg` | `--color-bg-secondary` (#161b22) |
| `--tokyo-bg-dark` | `--color-bg-primary` (#0d1117) |
| `--tokyo-bg-deep` | #0d1117 |
| `--tokyo-bg-hl` | `--color-bg-tertiary` (#21262d) |
| `--tokyo-fg` | `--color-text-primary` (#c9d1d9) |
| `--tokyo-fg-strong` | #f3f6ff |
| `--tokyo-comment` | `--color-text-tertiary` (#6e7681) |
| `--tokyo-red` | `--color-danger` (#f85149) |
| `--tokyo-green` | `--color-success` (#3fb950) |
| `--tokyo-yellow` | `--color-warning` (#d29922) |
| `--tokyo-blue` | `--color-accent` (#58a6ff) |
| `--tokyo-magenta` | #bb9af7 |
| `--tokyo-cyan` | `--color-info` (#79c0ff) |

---

### 1.2 Tokyo Night 主题（`[data-theme="tokyo-night"]`）

| 变量 | 色值 | 用途 |
|------|------|------|
| `--color-bg-primary` | `#1a1b26` | 最深背景 |
| `--color-bg-secondary` | `#24283b` | 次背景 |
| `--color-bg-tertiary` | `#2f3348` | 三级背景 |
| `--color-bg-elevated` | `#24283b` | 浮层背景 |
| `--color-text-primary` | `#c0caf5` | 主文字 |
| `--color-text-secondary` | `#a9b1d6` | 次要文字 |
| `--color-accent` | `#7aa2f7` | 主强调色 |
| `--color-success` | `#9ece6a` | 成功色 |
| `--color-warning` | `#e0af68` | 警告色 |
| `--color-danger` | `#f7768e` | 危险色 |
| `--color-info` | `#7dcfff` | 信息色 |

---

### 1.3 ANSI 终端色（xterm.js 内嵌）

**用途：** AI 分析在终端内的内嵌彩色输出

| 语义 | ANSI 代码 | 用途 |
|------|----------|------|
| `\x1b[1;36m` | **加粗青色** | AI 分析框线（上/中/下） |
| `\x1b[1;33m` | **加粗黄色** | 建议标签 |
| `\x1b[1;31m` | **加粗红色** | 风险标签、错误标签 |
| `\x1b[36m` | 青色（普通） | 分析内容逐行输出 |
| `\x1b[1;32m` | **加粗绿色** | 恢复建议标签 |
| `\x1b[90m` | 灰色 | 底部提示、灯泡标记 |
| `\x1b[0m` | 重置 | 结束着色 |

**xterm 终端主题色（16 色 ANSI 调色板）：**

| 16色索引 | 变量值 |
|----------|--------|
| background | `#000000` |
| foreground | `#d7f9df` |
| cursor | `#22ff88` |
| selection | `#155e3b` |
| black | `#000000` |
| red | `#ff5c57` |
| green | `#5af78e` |
| yellow | `#f3f99d` |
| blue | `#57c7ff` |
| magenta | `#ff6ac1` |
| cyan | `#9aedfe` |
| white | `#f1f5f9` |
| brightBlack | `#686868` |
| brightGreen | `#9cffb5` |

---

## 2. 字体系统

### 2.1 字体系列

| 变量 | 值 | 用途 |
|------|-----|------|
| `--font-family-mono` | `"Cascadia Code", "JetBrains Mono", "Fira Code", Consolas, "Microsoft YaHei UI", monospace` | 代码/终端/命令 |
| `--font-family-sans` | `-apple-system, BlinkMacSystemFont, "Segoe UI", "Noto Sans", Helvetica, Arial, sans-serif` | 系统 UI |
| `--font-family-ui` | `"Cascadia Mono", "JetBrains Mono", Consolas, "Microsoft YaHei UI", monospace` | 等宽 UI 字体（控件用） |

### 2.2 字号阶梯

| 变量 | 值 | 用途示例 |
|------|-----|---------|
| `--font-size-xs` | `11px` | 状态栏文本、辅助标签、提示 |
| `--font-size-sm` | `12px` | 服务器列表名、弹窗说明、按钮 |
| `--font-size-base` | `13px` | 默认正文、侧栏文本 |
| `--font-size-lg` | `14px` | 标题栏标题、弹窗标题 |
| `--font-size-xl` | `16px` | 大标题 |
| `--font-size-2xl` | `18px` | - |
| `--font-size-3xl` | `24px` | - |

### 2.3 行高

| 变量 | 值 | 用途 |
|------|-----|------|
| `--line-height` | `1.5` | 默认行高 |
| `--line-height-tight` | `1.25` | 紧凑行高 |

### 2.4 各组件字体规格

| 组件 | 字体 | 字号 | 字重 | 行高 |
|------|------|------|------|------|
| 标题栏 Logo `>_` | monospace | 14px | 700 | - |
| 标题栏服务器名 | monospace | 12px | 600 | 1.1 |
| 标题栏目标地址 | monospace | 11px | 400 | 1.1 |
| 标题栏计时器 | monospace | 11px | 400 | - |
| 标题栏指标 pill | monospace | 11px | 400 | - |
| 标题栏按钮 | monospace | 13px | 400 | - |
| 侧栏服务器标题 | monospace | 13px | 800 | - |
| 侧栏统计数 | monospace | 11px | 400 | - |
| 侧栏分组标题 | monospace | 11px | 800 | - |
| 侧栏分组标题 letter-spacing | - | - | - | `0.03em` |
| 侧栏 AI 设置按钮 `<kbd>` | monospace | 11px | - | - |
| 弹窗 kicker | monospace | 11px | 800 | - |
| 弹窗 kicker text-transform | - | - | - | `uppercase` |
| 弹窗标题 h2 | monospace | 20px | 800 | - |
| 弹窗说明 | monospace | 13px | - | 1.6 |
| 弹窗验证错误 | monospace | 12px | - | 1.45 |
| AI 思考卡片文本 | sans-serif | 13px | - | 1.45 |
| AI 浮层面板标题 | monospace | 14px | 600 | - |
| AI 浮层面板副标题 | monospace | 11px | - | - |
| AI 浮层面板内容标签 | monospace | 11px | - | - |
| AI 浮层面板内容标签 letter-spacing | - | - | - | `0.05em` |
| AI 浮层面板内容标签 text-transform | - | - | - | `uppercase` |
| AI 浮层正文 | monospace | 12px | - | - |
| AI 浮层按钮 | monospace | 12px | 600 | - |
| 灯泡弹窗标题 | monospace | 13px | 600 | - |
| 灯泡弹窗正文 | monospace | 12px | - | 1.5 |
| 灯泡弹窗标签 | monospace | 11px | - | - |
| 灯泡弹窗标签 letter-spacing | - | - | - | `0.04em` |
| 灯泡弹窗标签 text-transform | - | - | - | `uppercase` |
| 灯泡弹窗 pre 代码 | monospace | 11px | - | - |
| 灯泡加载提示 | monospace | 12px | - | - |
| 状态栏全部 | monospace | 11px | - | - |
| 文件面板路径 | monospace | 11px | - | - |
| 服务器 drawer 表单 | monospace | 13px | - | - |
| 终端工作区标签 | monospace | 13px | - | - |
| 弹出菜单项 (desktop) | monospace | 13px | - | - |
| 弹出菜单项 (mobile) | monospace | 13px | - | - |

### 2.5 终端内字号

| 属性 | 值 |
|------|-----|
| `fontSize` | `15`（xterm.js 构造函数） |
| `fontFamily` | `"Cascadia Mono", Consolas, "Microsoft YaHei UI", monospace` |
| `lineHeight` | `1.18` |

---

## 3. 间距系统

| 变量 | 值 | 用途示例 |
|------|-----|---------|
| `--spacing-3xs` | `1px` | 微间隙 |
| `--spacing-2xs` | `2px` | 极小间隙 |
| `--spacing-xs` | `4px` | 图标间距、tag 内边距 |
| `--spacing-sm` | `6px` | 按钮组 gap |
| `--spacing-md` | `8px` | 卡片内边距、段落间距 |
| `--spacing-lg` | `12px` | 面板内边距 |
| `--spacing-xl` | `16px` | 区域间距 |
| `--spacing-2xl` | `24px` | 大区块间距 |
| `--spacing-3xl` | `32px` | 页面级间距 |

### 3.1 各组件内边距/间距

| 组件 | 内边距(padding) | 间距(gap) |
|------|----------------|-----------|
| 标题栏 (.header-shell) | `0 8px` | - |
| 标题栏左侧 (.header-left) | `0 8px` | `6px` |
| 标题栏指标 (.header-metrics) | - | `8px` (ml:12px) |
| AI 浮层面板头部 | `12px 12px 8px` | - |
| AI 浮层面板主体 | `8px 12px` | `8px` |
| AI 浮层面板内容块 | `8px` | - |
| 灯泡弹窗头部 | `10px 14px` | `8px` |
| 灯泡弹窗主体 | `12px 14px` | - |
| 灯泡弹窗区块 | - | mb:`10px` |
| 弹窗 form | `20px` | `14px` |
| 弹窗设置网格 (.settings-grid) | - | `12px` |
| 弹窗按钮 (.dialog-actions) | `0 16px` | `8px` |
| 状态栏 (.statusbar-shell) | `0 8px` | - |
| 状态栏分段 (.statusbar-left/center/right) | - | `6px` |
| 服务器列表头部 | `9px 12px` | `10px` |
| 服务器列表滚动 | `0 6px 8px` | - |
| 服务器列表项 | `6px 8px` | `9px` (grid) |
| 工作区面板 (.tool-panel) | `8px 12px` | - |
| AI 思考卡片 | `14px 16px` | `10px` |
| 右键菜单项 (desktop) | `6px 12px` | - |
| 右键菜单项 (mobile) | `8px 12px` | - |
| 标签页项 (.tab-item) | `0 12px` | - |
| 标签页项 (mobile) | `0 8px` | - |

---

## 4. 圆角系统

| 变量 | 值 | 用途示例 |
|------|-----|---------|
| `--radius-none` | `0` | 直角 |
| `--radius-sm` | `4px` | 小标签、状态栏 pill、小按钮 |
| `--radius-md` | `6px` | 卡片、面板、搜索框 |
| `--radius-lg` | `8px` | 弹窗、服务器列表项、面板 |
| `--radius-xl` | `12px` | 浮层面板、灯泡弹窗、服务器列表项 |
| `--radius-2xl` | `16px` | 大型面板 |
| `--radius-full` | `999px` | 圆点、圆角按钮 |

### 4.1 各组件圆角规格

| 组件 | 圆角 |
|------|------|
| 弹窗 (.command-dialog/.settings-dialog/.confirm-dialog) | `8px` |
| AI 浮层面板 | `12px` |
| AI 浮层移动端 (底部弹出) | `12px 12px 0 0` |
| 灯泡弹窗 | `12px` |
| 服务器列表项 | `8px` |
| 分组标题 | `5px` |
| 分组添加按钮 | `5px` |
| 搜索输入框 | `6px` |
| 服务器 drawer | `8px` |
| 标题栏指标 pill | `4px` |
| 状态栏 pill | `4px` |
| 弹窗按钮 | `5px` |
| AI 浮层按钮 | `4px` |
| AI 浮层主按钮 (.primary.full) | `6px` |
| AI 浮层卡片 (.ai-context-block) | `6px` |
| 弹窗说明框 (.dialog-explanation) | `6px` |
| 弹窗风险框 (.dialog-risk) | `5px` |
| AI 思考卡片 | `6px` |
| 骨架屏 | `4px` |
| 旋转器 spinner | `999px` |
| 状态指示灯 | `999px` |
| 滚动条拇指 | `4px` |

---

## 5. 阴影系统

### 5.1 阴影变量

| 变量 | 值 | 用途 |
|------|-----|------|
| `--shadow-sm` | `0 1px 3px rgba(0,0,0,0.4)` | 轻微浮起 |
| `--shadow-md` | `0 4px 12px rgba(0,0,0,0.5)` | 卡片浮起 |
| `--shadow-lg` | `0 8px 32px rgba(0,0,0,0.6)` | 弹窗/下拉 |
| `--shadow-xl` | `0 24px 64px rgba(0,0,0,0.7)` | 大型浮层面板 |
| `--shadow-glow-accent` | `0 0 12px rgba(88,166,255,0.25)` | 蓝色发光 |
| `--shadow-glow-success` | `0 0 12px rgba(63,185,80,0.25)` | 绿色发光 |
| `--shadow-glow-danger` | `0 0 12px rgba(248,81,73,0.25)` | 红色发光 |

### 5.2 各组件阴影规格

| 组件 | 阴影 |
|------|------|
| 弹窗 (.command-dialog 等) | `0 28px 90px rgba(0,0,0,0.62)` |
| 弹窗 backdrop | `rgba(10,10,18,0.72)` |
| AI 浮层面板 | `--shadow-xl` |
| AI 浮层面板固定 (.pinned) | `--shadow-xl` + `--shadow-glow-accent` |
| AI 浮层面板拖拽中 (.dragging) | `--shadow-xl` + `0 0 0 1px --color-accent` |
| 灯泡弹窗 | `--shadow-xl` |
| AI 思考卡片 | `0 18px 42px rgba(0,0,0,0.42)` |
| 标题栏指示灯 (connected) | `0 0 6px var(--color-dot-connected)` |
| 标题栏指示灯 (connecting) | `0 0 6px var(--color-dot-connecting)` |
| AI 思考圆点 (.ai-thinking-dot) | `0 0 0 6px rgba(122,162,247,0.14)` |
| focus-visible 全局 | `0 0 0 4px rgba(125,207,255,0.14)` |
| 标题栏底部 | `inset 0 -1px 0 #0b0c13` |
| 选中服务器项 | `inset 2px 0 0 var(--tokyo-blue)` |
| 侧栏移动端 | `--shadow-xl` |
| 不透明度遮罩 (.sidebar-overlay) | `--color-overlay` |

---

## 6. 过渡动画系统

### 6.1 过渡变量

| 变量 | 值 | 用途 |
|------|-----|------|
| `--transition-fast` | `0.1s ease` | 即时反馈（hover 色变） |
| `--transition-normal` | `0.2s ease` | 常规过渡（显隐、颜色切换） |
| `--transition-slow` | `0.3s ease` | 面板滑入/滑出 |
| `--transition-very-slow` | `0.5s ease` | 大型动画 |

### 6.2 过渡属性速查

| 元素 | 过渡属性 | 时长 |
|------|---------|------|
| 全局 button 基础 | `border-color, background, color, opacity` | `140ms ease` |
| 标题栏 window-control | `background, color` | `150ms ease` |
| 状态指示灯 | `background` | `0.2s ease` |
| AI 浮层面板显隐 | `opacity, transform` | `0.2s ease` |
| AI 浮层按钮 hover | `background, color` | `0.1s ease` |
| 侧栏移动端滑入 | `left` | `0.3s ease` |
| 状态栏提示 hover | `color` | `0.1s ease` |
| 灯泡弹窗入场 | 自定义 `bulbIn` | `0.2s ease` |

### 6.3 关键帧动画

| 动画名 | 效果 | 时长 | 使用场景 |
|--------|------|------|---------|
| `pulse-green` | 绿色脉冲光环 | 1.2s ease-out | 连接成功指示灯 |
| `pulse-yellow` | 黄色脉冲闪烁 | 1.2s ease-in-out ∞ | 连接中指示灯 |
| `pulse-red` | 红色脉冲闪烁 | 1.2s ease-in-out ∞ | 错误指示灯 |
| `slide-in-right` | 从右滑入 | - | 面板入场 |
| `slide-out-right` | 向右滑出 | - | 面板退场 |
| `slide-up` | 向上滑入 (translateY(16px)→0) | - | 内容入场 |
| `slide-down` | 向下滑入 (translateY(-8px)→0) | - | 下拉内容 |
| `fade-in` | 淡入 (opacity 0→1) | - | 通用入场 |
| `fade-out` | 淡出 (opacity 1→0) | - | 通用退场 |
| `scale-in` | 缩放弹出 (0.9→1) | - | 模态弹窗 |
| `scale-out` | 缩放消失 (1→0.9) | - | 模态弹窗关闭 |
| `check-pop` | 勾号弹出 (0→1.3→1) | - | 确认动画 |
| `spin` | 旋转 360° | 0.6s linear ∞ | 加载旋转器 |
| `ai-think-pulse` | AI 圆点脉冲 | 1.2s ease-in-out ∞ | AI 思考圆点 |
| `shimmer` | 骨架屏闪烁 | 1.5s ease-in-out ∞ | 骨架屏占位 |
| `alert-flash` | 告警边框闪烁 | 1s ease-in-out ×3 | 指标告警 |
| `bulbIn` | 灯泡弹窗入场 (opacity+translateY) | 0.2s ease | 灯泡弹窗 |
| `bulbSpin` | 灯泡加载旋转 | 0.6s linear ∞ | 灯泡加载 spinner |

### 6.4 无障碍动画偏好

```css
@media (prefers-reduced-motion: reduce) {
  *, *::before, *::after {
    animation-duration: 0.01ms !important;
    animation-iteration-count: 1 !important;
    transition-duration: 0.01ms !important;
  }
}
```

---

## 7. 布局尺寸系统

### 7.1 布局变量

| 变量 | 值 | 用途 |
|------|-----|------|
| `--sidebar-width` | `260px` | 侧栏宽度（响应式: 200px / 0 / 280px 绝对定位) |
| `--sidebar-collapsed-width` | `48px` | 侧栏收起宽度 |
| `--header-height` | `36px` | 标题栏高度（移动端: 40px） |
| `--statusbar-height` | `24px` | 状态栏高度（移动端: 28px） |
| `--tab-height` | `32px` | 标签页高度（移动端: 36px） |
| `--dock-min-height` | `180px` | 底部工作区最小高度 |
| `--dock-height` | `300px` (初始) | 底部工作区高度（用户可拖拽调整） |

### 7.2 App 根布局

```
┌──────────────────────────────────────────────────────────────┐
│ 标题栏 (36px, grid-column: 1/-1)                              │
├──────────────┬───────────────────────────────────────────────┤
│ 侧栏         │ 主工作区                                       │
│ (260px)      │                                                │
│              │  ┌──────────────────────────────────────────┐ │
│  服务器列表   │  │ 终端工作区                                │ │
│              │  │   (xterm.js, 占满剩余高度)                │ │
│  服务器状态   │  │                                          │ │
│              │  └──────────────────────────────────────────┘ │
│  AI 设置     │  ┌──────────────────────────────────────────┐ │
│              │  │ 工作区面板 (可拖拽高度, 初始300px)         │ │
│              │  │   文件管理 | 工具面板                      │ │
│              │  └──────────────────────────────────────────┘ │
├──────────────┴───────────────────────────────────────────────┤
│ 状态栏 (24px, 固定底部)                                       │
└──────────────────────────────────────────────────────────────┘
```

**CSS Grid 定义：**
```css
#app {
  display: grid;
  grid-template-columns: var(--sidebar-width) minmax(0, 1fr);
  grid-template-rows: 36px minmax(0, 1fr);
}
```

### 7.3 各组件固定尺寸

| 组件 | 宽度 | 高度/最大高度 |
|------|------|--------------|
| 搜索输入框 | auto | `30px` |
| 分组添加按钮 | `30px` | `30px` |
| 分组标题 | auto | `28px` |
| 服务器列表项 | `100%` | `48px` |
| 服务器列表头部 | auto | `52px` |
| 标题栏按钮 | `36px` | `36px` (移动端: 32px) |
| 标题栏关闭按钮 (danger) | `44px` | `100%` |
| AI 浮层按钮 | `28px` | `28px` |
| 灯泡弹窗 | `400px` | `50vh` |
| 灯泡弹窗 (移动端) | `calc(100vw-32px)` | `40vh` |
| AI 浮层面板 | `380px` | `70vh` |
| AI 浮层 (移动端) | `100vw` | `80vh` |
| 弹窗 (.command-dialog) | `min(620px, calc(100vw-32px))` | auto |
| 弹窗 (.settings-dialog) | `min(560px, calc(100vw-32px))` | auto |
| 弹窗 (.confirm-dialog) | `min(420px, calc(100vw-32px))` | auto |
| 弹窗按钮 | auto | `44px` |
| 弹窗按钮 (移动端) | auto | `44px` |
| AI 思考卡片 | `left:18px; right:18px` | `54px` |
| AI 思考圆点 | `12px` | `12px` |
| 状态栏圆点 | `6px` | `6px` |
| 标题栏指示灯 | `8px` | `8px` |
| 标题栏 AI 未读圆点 | `6px` | `6px` |
| 旋转器 spinner | `16px` | `16px` |
| 旋转器边框宽 | `2px` | - |
| 拖拽调节器 (.dock-resizer) | auto | `8px` |
| 右键菜单项 (desktop) | auto | `32px` |
| 右键菜单项 (mobile) | auto | `44px` |
| 标签页项 | `min-width:100px; max-width:200px` | `32px` |
| 标签页项 (mobile) | `min-width:60px` | `36px` |
| 侧栏搜索输入 | auto | `30px` |
| 服务器 drawer | `320px` | auto |

### 7.4 工作区面板拖拽范围

| 约束 | 值 |
|------|-----|
| 最小高度 | `MIN_DOCK_HEIGHT = 180px` |
| 最大高度 | `Math.floor(window.innerHeight * 0.7)` |
| 持久化 key | `ai-ops-terminal-dock-height` (localStorage) |

---

## 8. Z-Index 层级系统

| 变量 | 值 | 层级 |
|------|-----|------|
| `--z-dock` | `10` | 工作区面板 |
| `--z-dropdown` | `100` | 下拉菜单 |
| `--z-overlay` | `200` | 浮层面板、侧栏遮罩 |
| `--z-dialog` | `300` | 模态弹窗、灯泡弹出框 |
| `--z-toast` | `400` | Toast 通知 |
| `--z-tooltip` | `500` | 工具提示 |

### 实际组件 Z-Index

| 组件 | Z-Index |
|------|---------|
| AI 思考卡片 (.ai-thinking-card) | `8` (absolute, 终端区内) |
| AI 浮层面板 | `--z-overlay` (200) |
| 灯泡弹窗 (.ai-bulb-popup) | `300` |
| 侧栏移动端 (.app-sidebar) | `--z-overlay` (200) |
| 侧栏遮罩 (.sidebar-overlay) | `calc(--z-overlay - 1)` (199) |
| 弹窗 (dialog) | 原生层叠上下文 |
| 弹窗 ::backdrop | 原生层叠上下文 |

---

## 9. 滚动条样式

```css
::-webkit-scrollbar           { width: 8px; height: 8px; }
::-webkit-scrollbar-track     { background: var(--tokyo-bg-dark); }
::-webkit-scrollbar-thumb     { border-radius: 4px; background: var(--tokyo-bg-hl); }
::-webkit-scrollbar-thumb:hover { background: var(--tokyo-comment); }
```

xterm.js 终端内滚动条：
```css
#terminal .xterm-viewport {
  overflow-y: scroll !important;
  overflow-x: hidden !important;
  background: var(--tokyo-bg) !important;
}
```

---

## 10. 各组件视觉规格

### 10.1 命令确认弹窗

```
┌──────────────────────────────────────┐
│  AI 命令建议                          │ ← .dialog-kicker: 11px 800 uppercase, --tokyo-blue
│                                      │
│  确认要执行的命令                      │ ← .dialog-title: 20px 800, --tokyo-fg-strong
│                                      │
│  {explanation}                       │ ← .dialog-explanation: --tokyo-comment, line-height:1.6
│                                      │
│  ┌──────────────────────────────────┐│
│  │ {riskNote}                       ││ ← .dialog-risk: border --tokyo-cyan, bg rgba
│  └──────────────────────────────────┘│    data-level="low":  青色边框+背景
│                                      │    data-level="medium": 黄色边框+背景
│  ┌──────────────────────────────────┐│    data-level="high": 红色边框+背景
│  │ [command.....................]   ││
│  └──────────────────────────────────┘│
│  命令不能为空。                       │ ← .dialog-validation: --tokyo-red, 12px (hidden默认)
│                                      │
│               [取消]   [执行]         │ ← .dialog-actions: flex-end, gap:8px
└──────────────────────────────────────┘   buttons: 44px高, border --tokyo-bg-hl, bg --tokyo-bg
                                           disabled: opacity 0.45, cursor not-allowed
```

**弹窗遮罩：**
```css
dialog::backdrop {
  background: rgba(10, 10, 18, 0.72);
}
```

### 10.2 AI 设置弹窗

```
┌──────────────────────────────────────┐
│  AI 设置                              │
│  DeepSeek 配置                        │
│  配置 API Key 和模型后，中文运维请求    │
│  会生成可确认的命令建议。               │
│                                      │
│  OpenAI Base URL                     │ ← .readonly 灰色不可编辑
│  https://api.deepseek.com            │
│                                      │
│  Anthropic URL                       │
│  https://api.deepseek.com/anthropic  │
│                                      │
│  模型  [deepseek-v4-pro ▼]           │ ← select
│                                      │
│  API Key [●●●●●●●●●●●●●●]           │ ← type=password, placeholder="sk-..."
│                                      │
│            [取消] [清除] [保存]        │
└──────────────────────────────────────┘
```

**readonly 样式：**
- `--color-text-tertiary`
- monospace 字体
- 显示为只读 div

### 10.3 AI 思考卡片

```
┌──────────────────────────────────────────┐
│  ●  正在生成命令...：查看 nginx 日志        │
└──────────────────────────────────────────┘
    ↑ 圆点: 12×12px, --tokyo-blue,
           box-shadow: 0 0 0 6px rgba(122,162,247,0.14)
           animation: ai-think-pulse 1.2s ease-in-out infinite
    文字: 13px/1.45 sans-serif, --tokyo-fg-strong
    
    卡片: 
      position: absolute, left:18px, right:18px, bottom:18px
      min-height: 54px, border-radius: 6px
      border: 1px solid rgba(122,162,247,0.4)
      background: rgba(24,32,56,0.96)
      box-shadow: 0 18px 42px rgba(0,0,0,0.42)
      pointer-events: none
```

### 10.4 AI 浮层面板

```
┌──────────────────────────────────────┐
│  分析面板                    [×] [📍] │ ← .ai-floating-header: grab cursor
│  正在分析...                          │    padding: 12px 12px 8px
├──────────────────────────────────────┤
│  ┌──────────────────────────────────┐│
│  │  命令建议                         ││ ← .context-label: 11px, uppercase
│  │  {suggestionContext}             ││    letter-spacing: 0.05em
│  └──────────────────────────────────┘│    --color-text-tertiary
│                                      │
│  ┌──────────────────────────────────┐│ ← .ai-context-block:
│  │  输出分析                         ││    bg --color-bg-secondary
│  │  {analysis}                      ││    border: 1px --color-border-subtle
│  │  (最大高度 200px, overflow-y)     ││    border-radius: 6px
│  └──────────────────────────────────┘│    padding: 8px
│                                      │
│  ┌──────────────────────────────────┐│
│  │  ⚠ 错误                          ││ ← .error-cue:
│  │  {errorCue}                      ││    border-color: --color-danger-border
│  └──────────────────────────────────┘│    background: --color-danger-bg
│                                      │
│  ┌──────────────────────────────────┐│
│  │  操作历史                         ││ ← 最大高度 150px, overflow-y
│  │  {command}   {meta}              ││    .history-command: --color-accent, mono
│  │  ─────────────────               ││    .history-meta: 11px, --color-text-tertiary
│  │  {command}   {meta}              ││    分隔线: border-bottom --color-border-subtle
│  └──────────────────────────────────┘│
└──────────────────────────────────────┘
   面板: 
     fixed, top:52px, right:16px
     width: 380px, max-height: 70vh
     border-radius: 12px
     border: 1px --color-border
     shadow: --shadow-xl
     z-index: 200
     
   固定(.pinned):
     border-color: --color-accent
     shadow: --shadow-xl + --shadow-glow-accent

   拖拽(.dragging):
     shadow: --shadow-xl + 0 0 0 1px --color-accent
     transition: none

   移动端:
     width: 100vw, max-height: 80vh
     left:0, right:0, bottom:0
     border-radius: 12px 12px 0 0
```

### 10.5 灯泡弹出框

```
┌──────────────────────────────────────┐
│  💡 AI 输出解释                  [×] │ ← 头部: 10px 14px, border-bottom
├──────────────────────────────────────┤
│  分析结果                             │ ← .ai-bulb-label: 11px, uppercase
│  ┌──────────────────────────────────┐│    letter-spacing: 0.04em
│  │ {analysis}                       ││    --color-text-tertiary
│  └──────────────────────────────────┘│
│                                      │ ← pre: 11px, mono, --color-text-primary
│  恢复建议                             │    white-space: pre-wrap
│  {recovery}                          │
│                                      │
│  ⚠ 错误                              │ ← .error: --color-danger
│  {errorCue}                         │
└──────────────────────────────────────┘
   面板:
     fixed, 终端右下角定位
     width: 400px, max-height: 50vh
     transform: translateY(-100%)
     border-radius: 12px
     border: 1px --color-border
     bg: --color-bg-elevated
     shadow: --shadow-xl
     z-index: 300
     animation: bulbIn 0.2s ease
     
   移动端:
     width: calc(100vw - 32px)
     left:16px, right:16px
     max-height: 40vh

   加载中:
     display: flex, gap:8px
     12px text, --color-text-tertiary
     spinner: 14px, border:2px --color-border, border-top --color-accent
```

### 10.6 标题栏

```
┌──────────────────────────────────────────────────────────────────┐
│  >_  ● 生产网关                    CPU 23%  MEM 1.2/4G    ⎚ ◐ − □ × │
│       root@10.0.0.12                                            │
└──────────────────────────────────────────────────────────────────┘
   高度: 36px
   背景: --color-bg-secondary
   底部边框: 1px solid --color-border
   
   Logo ">_": 14px, 700, --color-accent
   指示灯: 8×8px, border-radius: 999px
   服务器名: 12px, 600, --color-text-primary
   目标地址: 11px, 400, --color-text-secondary
   指标 pill: 11px, 400, --color-text-secondary, bg --color-bg-tertiary, border --color-border-subtle
   按钮: 36×36px, 13px, hover: bg --color-bg-hover, active: bg --color-bg-active
   关闭按钮 hover: bg --color-danger-bg, color --color-danger
   
   AI 未读圆点 (.ai-unread-dot):
     position: absolute, top:6px, right:6px
     6×6px, border-radius: 999px
     bg: --color-dot-connected
     opacity: 0 → .visible opacity: 1
```

### 10.7 状态栏

```
┌──────────────────────────────────────────────────────────────────┐
│  ● 已连接     ⇅ --  ⇵ --  |  🔒 DPAPI     DeepSeek v4-pro | 120×40 | F1 帮助 │
└──────────────────────────────────────────────────────────────────┘
   高度: 24px
   背景: --color-bg-secondary
   顶部边框: 1px solid --color-border-subtle
   字体: 11px, mono, --color-text-tertiary
   
   状态圆点: 6×6px, border-radius: 999px
     [data-state="connected"] → --color-dot-connected
     [data-state="connecting"] → --color-dot-connecting + pulse-yellow animation
     [data-state="disconnected"/"error"] → --color-dot-disconnected
   
   状态文本: --color-text-secondary
   速率: mono, --color-text-secondary
   分隔线: --color-border, 11px
   Pill: 11px, --color-text-secondary, bg --color-bg-tertiary, border --color-border-subtle, radius 4px
   帮助提示: --color-text-tertiary, hover → --color-accent
```

### 10.8 侧栏（服务器管理）

```
┌──────────────────────┐
│  ▣ 服务器             │ ← 13px, 800, --tokyo-fg-strong
│  3 已保存 · 1 活跃    │ ← 11px, --tokyo-comment
├──────────────────────┤
│  ⌄ 服务器列表  3  [+] │ ← .group-heading: 11px, 800, --tokyo-comment
│  [搜索...           ] │ ← 搜索框: 30px高, border-radius:6px, bg #141722
│                      │
│  ▣ 生产网关           │ ← .server-list-item: min-height 48px
│     root@10.0.0.12   │    grid: 34px icon | 1fr text | 18px buttons
│              [≋] [×] │    border-radius: 8px, gap:9px
│                      │    hover: bg --control-hover
│  ▣ 开发服务器         │    选中(.is-selected): bg rgba(51,70,124,0.36)
│     dev@10.0.1.5     │       + inset 2px 0 0 --tokyo-blue
│              [≋] [×] │    连接按钮 [≋]: 18px, --tokyo-blue
│                      │    删除按钮 [×]: 18px, --tokyo-comment
├──────────────────────┤
│  ◎ 当前服务器  [↻]   │ ← 服务器状态面板
│  未连接               │    border-top: 1px --tokyo-bg-hl
│  连接后显示实时状态    │    bg rgba(17,17,26,0.36)
│                      │
│  CPU   --%           │ ← .metric-row: 进度条
│  ▓▓▓▓▓░░░░░          │    .metric-bar: 4px高, radius 999px
│  内存  --            │       bg --tokyo-bg-hl
│  ▓▓▓░░░░░░░          │       span: --tokyo-blue, radius 999px
│  磁盘  --            │
│  ▓░░░░░░░░░          │
│  上行 -- KB/s         │
│  下行 -- KB/s         │
├──────────────────────┤
│  操作                 │
│  ⇄ 隧道              │ ← .sidebar-action: flex, gap:8px
│  ◎ AI 设置  [未启用]  │    border-radius: 6px, padding: 7px 9px
│  模型：--             │    hover: bg --control-hover
└──────────────────────┘
   宽度: 260px
   背景: --surface-1 (#161923)
   右边框: 1px --tokyo-bg-hl
```

### 10.9 服务器 Drawer（添加服务器面板）

```
┌──────────────────────┐
│  添加服务器      [×]  │
│  保存后可从服务器列表   │
│  连接                 │
├──────────────────────┤
│  服务器名称            │
│  [例如 生产网关     ] │
│  主机                 │
│  [例如 10.0.0.12   ] │
│  用户                 │
│  [root             ] │
│  密码                 │
│  [●●●●●●●●●●●●●● ] │
│                      │
│  [        保存      ] │ ← button.primary.full: bg --color-accent, color --color-text-inverse
└──────────────────────┘
   宽度: 320px
   border-radius: 8px
   表单 gap: 12px
```

### 10.10 终端工作区

```
┌──────────────────────────────────────┐
│  ●  AI 运维工作区                     │ ← .terminal-header: height:0 (隐藏)
│     未连接 SSH 会话                   │
├──────────────────────────────────────┤
│                                      │
│   root@server:~$ _                   │ ← xterm.js 终端
│                                      │    bg: --tokyo-bg
│                                      │    padding: 0
│                                      │
├──────────────────────────────────────┤
│  ●  正在生成命令...                   │ ← .ai-thinking-card (absolute bottom)
└──────────────────────────────────────┘
```

### 10.11 工作区面板（文件管理）

```
┌──────────────────────────────────────────────────────────┐
│  ≡≡≡≡≡≡≡≡≡≡≡≡≡≡≡≡≡≡≡≡≡≡≡≡≡≡≡≡≡≡≡≡≡≡≡≡≡≡≡≡≡≡≡≡≡≡≡≡≡≡ │ ← .dock-resizer: 8px高
├──────────────────────────────────────────────────────────┤
│  文件管理                                                 │
│  浏览当前 SSH 服务器文件目录                                │
│                                                          │
│  [/                               ] [历史][刷新][新建][上传][下载][同步] │
│  ┌────────────┬─────────────────────────────────────────┐│
│  │ 目录树     │ 文件名   大小   类型   修改时间  权限 用户││
│  │ /          │                                        ││
│  │  ├─ etc    │                                        ││
│  │  ├─ var    │                                        ││
│  │  └─ home   │                                        ││
│  └────────────┴─────────────────────────────────────────┘│
└──────────────────────────────────────────────────────────┘
   高度: var(--dock-height), 初始300px
   最大高度: min(70vh, 720px)
   背景: --tokyo-bg-dark
   顶部边框: 1px solid --tokyo-bg-hl
```

### 10.12 右键菜单

```
┌──────────────────────┐
│  复制        Ctrl+Shift+C │ ← .context-menu-item
│  粘贴        Ctrl+Shift+V │    padding: 6px 12px (移动端: 8px 12px)
│  ───────────────────── │    font: 13px, --tokyo-fg
│  搜索选中文本  Ctrl+Shift+F │    hover: bg --control-hover
│  AI 解释选中内容         │    分隔线: border-top 1px --tokyo-bg-hl
│  ───────────────────── │
│  清屏        Ctrl+L    │
└──────────────────────┘
   背景: --tokyo-bg-dark
   边框: 1px --tokyo-bg-hl
   border-radius: 8px
   shadow: 0 12px 42px rgba(0,0,0,0.5)
   min-width: 180px
```

### 10.13 Toast 通知

| 类型 | 颜色 | 图标 |
|------|------|------|
| success | `--color-success` | ✓ |
| error | `--color-danger` | ✕ |
| warning | `--color-warning` | ⚠ |
| info | `--color-info` | ℹ |

**样式：**
- 顶部居中 fixed，z-index: 400
- 内边距: 10px 20px
- border-radius: 8px
- 动画: slide-down 0.3s ease 入场
- 自动消失: 3s

### 10.14 全局可聚焦元素

```css
button:focus-visible,
input:focus-visible,
select:focus-visible {
  outline: 2px solid var(--tokyo-cyan);
  outline-offset: 2px;
  box-shadow: 0 0 0 4px rgba(125, 207, 255, 0.14);
}
```

---

## 附录 A：响应式断点与覆盖

| 断点 | 侧栏宽度 | AI 浮层宽度 | 其他变化 |
|------|---------|------------|---------|
| ≥1280px | `260px` | `380px` | 完整布局 |
| 1024-1279px | `200px` | `min(380px, calc(100vw-220px))` | 标题栏指标隐藏 |
| 768-1023px | `0` (drawer 280px fixed) | `min(380px, calc(100vw-32px))` | 侧栏变为 drawer 模式 |
| < 768px | `0` (drawer 280px fixed) | `100vw` (底部弹出) | 标题栏 40px, 状态栏 28px |

**移动端 (< 768px) 额外变化：**
- 标题栏按钮: 32×32px
- 标题栏目标地址: `display:none`
- 标签页项: min-width 60px
- 工作区面板: max-height 40vh
- 右键菜单项: min-height 44px
- AI 浮层: border-radius `12px 12px 0 0`

**触摸设备 (hover:none + pointer:coarse)：**
- 所有按钮/标签/菜单项: min-height 44px
- 禁用 hover 效果

**高对比度 (prefers-contrast:high)：**
- `--color-border` → `#8b949e`
- `--color-text-secondary` → `#c9d1d9`
- 边框宽度 → 2px
- `outline-offset` → 2px

---

## 附录 B：关键 CSS 文件索引

| 文件 | 内容 | 行数 |
|------|------|------|
| `src/css/variables.css` | CSS 变量设计系统（颜色/字体/间距/圆角/阴影/过渡/z-index/布局） | 247 |
| `src/css/animations.css` | @keyframes 动画定义 + 骨架屏 + 旋转器 + prefers-reduced-motion | 139 |
| `src/css/headerBar.css` | 标题栏: 布局/指示灯/按钮/指标 pill/窗口控制/AI 未读圆点 | 185 |
| `src/css/statusbar.css` | 状态栏: 圆点/文本/速率/pill/分隔线/帮助提示 | 94 |
| `src/css/aiFloatingPanel.css` | AI 浮层面板: 布局/头部/主体/卡片/拖拽/移动端 | 208 |
| `src/css/responsive.css` | 响应式 4 断点 + 触摸 + 高对比度 | 163 |
| `src/style.css` | 主样式: App 布局/侧栏/服务器列表/终端/弹窗/按钮/文件管理/右键菜单等 | 2054 |
