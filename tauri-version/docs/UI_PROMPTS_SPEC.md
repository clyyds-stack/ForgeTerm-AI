# AI 运维助手 — UI 提示词与交互规范全量文档

> **版本:** 1.0 | **日期:** 2026-06-22 | **适用范围:** `ai-operations-assistant-tauri` 全项目

---

## 目录

1. [AI System Prompts（发送给大模型的系统提示词）](#1-ai-system-prompts发送给大模型的系统提示词)
2. [UI 显示文本全量清单](#2-ui-显示文本全量清单)
3. [错误提示词与边界情况](#3-错误提示词与边界情况)
4. [ANSI 终端内嵌输出规范](#4-ansi-终端内嵌输出规范)
5. [弹窗与对话框 UI 文本](#5-弹窗与对话框-ui-文本)
6. [交互流程事件序列](#6-交互流程事件序列)
7. [命令安全分类规则](#7-命令安全分类规则)
8. [新手引导文本](#8-新手引导文本)
9. [状态栏与辅助文本](#9-状态栏与辅助文本)

---

## 1. AI System Prompts（发送给大模型的系统提示词）

### 1.1 终端输出解释（`build_deepseek_terminal_explain_request`）

**用途：** 分析 SSH 终端输出，解释内容、诊断风险、建议下一步操作

**接口：** `terminal_explain` Tauri 命令

```
You are a Chinese AI operations assistant. Explain SSH terminal output in Chinese.
Prioritize risks, likely causes, and the next read-only diagnostic command.
If an action changes server state, remind the user to confirm it explicitly.
```

| 参数 | 值 |
|------|-----|
| `model` | 用户在 AI 设置中选择的模型（默认 `deepseek-v4-pro`） |
| `temperature` | `0.2` |
| `max_tokens` | 默认（不限制） |
| `response_format` | 无（自由文本） |
| 输入截断 | 取终端输出**末尾** 12,000 字符 |

**响应解析：**
```
choices[0].message.content → trim → 纯文本字符串
```

---

### 1.2 命令建议（`build_deepseek_terminal_agent_request`）

**用途：** 用户输入中文运维意图，AI 生成一条可执行命令建议

**接口：** `terminal_command_suggestion` Tauri 命令

```
You are a Chinese SSH operations agent. The user describes an operations goal in Chinese.
Return JSON only, no Markdown.
Shape: {"command":"one shell command","explanation":"short Chinese explanation for why this command is suggested"}.
Return exactly one command. Do not return arrays or multi-step plans.
Prefer read-only diagnostic commands.
```

| 参数 | 值 |
|------|-----|
| `model` | **固定** `deepseek-v4-flash` (不随用户设置) |
| `temperature` | `0.1` |
| `max_tokens` | `180` |
| `response_format` | `{ "type": "json_object" }` |
| 输入截断 | 取终端输出**末尾** 3,000 字符 |
| User Message 格式 | `{"query":"用户输入","recentTerminalOutput":"截断后的输出"}` |

**响应 JSON 格式约束（前端期望）：**
```json
{
  "command": "一条 shell 命令",
  "explanation": "简短的命令解释（中文）",
  "riskLevel": "low|medium|high",      // 由 Rust 后端 safety.rs 计算，非 AI 返回
  "riskNote": "风险提示文本",           // 由 Rust 后端计算
  "interactive": true|false,           // 由 Rust 后端计算
  "interactiveNote": "交互式命令提示"    // 由 Rust 后端计算
}
```

> **注意：** AI 只返回 `command` + `explanation`。`riskLevel`/`riskNote`/`interactive`/`interactiveNote` 4 个字段由 Rust 后端 `classify_ai_command_safety()` 在解析后追加，前端 `commandDialogView.js` 直接使用。

---

### 1.3 操作计划（`build_deepseek_terminal_agent_request` + `parse_deepseek_command_plan_response`）

**用途：** 生成多步操作计划（**当前未在 UI 中使用**，保留在 `crates/core/src/ai.rs` 供后续扩展）

**预期 JSON 格式：**
```json
{
  "summary": "操作概述",
  "conversationId": "对话ID",
  "historyInfoSummary": "历史摘要",
  "commandBlocks": [
    {
      "title": "步骤标题",
      "command": "shell命令",
      "risk": "read-only | state-changing | destructive",
      "explanation": "步骤解释"
    }
  ]
}
```

> **当前状态：** 此功能码在 Rust 后端已实现解析器，但前端暂未调用。可在后续版本中启用多步骤 AI 操作计划。

---

## 2. UI 显示文本全量清单

### 2.1 终端内嵌 AI 分析（`aiTerminalOutput.js`）

**触发时机：** 命令执行后，输出停歇 500ms，自动触发 `analyzeOutput()`

**输出格式（ANSI 彩色）：**
```
┌─── AI 分析 ──────────────────────────────┐     ← \x1b[1;36m 加粗青色
│ 建议: {suggestionContext}                      ← \x1b[1;33m 加粗黄色
│ ⚠ 风险: {riskNote}                           ← \x1b[1;31m 加粗红色
│ ✕ 错误: {errorCue}                            ← \x1b[1;31m 加粗红色
│
│ {analysis逐行输出}                             ← \x1b[36m 青色
│
│ 恢复: {recovery}                              ← \x1b[1;32m 加粗绿色
└──────────────────────────────────────────┘     ← \x1b[1;36m 加粗青色

按 Ctrl+L 清屏  |  输入中文触发 AI 命令建议           ← \x1b[90m 灰色
```

**各字段来源与默认值：**

| 字段 | 来源 | 空值时的默认文本 |
|------|------|------------------|
| `suggestionContext` | `aiContextState.suggestion.explanation` | `暂无命令建议。` |
| `riskNote` | `aiContextState.suggestion.riskNote` | `暂无风险提示。` |
| `errorCue` | `aiContextState.errorCue` | 不显示（空字符串时跳过） |
| `analysis` | `aiContextState.analysis` | `暂无输出分析。` |
| `recovery` | `aiContextState.recovery` | `暂无恢复建议。` |

---

### 2.2 灯泡弹出框（`aiPopup.js`）

**触发时机：** 命令执行后，输出停歇时自动弹出 `aiBulb.open()`

**DOM 结构：**
```
┌─────────────────────────────────────┐
│ 💡 AI 输出解释                  [×] │  ← 头部
├─────────────────────────────────────┤
│ 分析结果                            │
│ ┌─────────────────────────────────┐ │
│ │ {analysis}                      │ │  ← <pre> 格式
│ └─────────────────────────────────┘ │
│ 恢复建议                            │
│ {recovery}                         │
│ ⚠ 错误                             │
│ {errorCue}                         │
└─────────────────────────────────────┘
```

**加载状态文本：**
| 状态 | HTML |
|------|------|
| 分析中 | `<span class="ai-bulb-spinner"></span> AI 正在分析终端输出...` |
| 分析失败 | `分析失败: {error}` |
| 无结果 | `暂无分析结果` |

**样式规格：**
| 属性 | 值 |
|------|-----|
| 宽度 | `400px`（移动端 `calc(100vw - 32px)`） |
| 最大高度 | `50vh`（移动端 `40vh`） |
| 定位 | 终端右下角，`transform: translateY(-100%)` |
| 背景 | `var(--color-bg-elevated, #1c2128)` |
| 边框 | `var(--color-border, #30363d)` |
| 圆角 | `var(--radius-xl, 12px)` |
| 阴影 | `var(--shadow-xl)` |
| z-index | `300` |
| 动画 | `bulbIn` 0.2s ease（opacity + translateY） |

**交互行为：**
- 点击 × 按钮 → `hide()`
- 点击外部区域 → `hide()` + `focusTerminal()`
- 终端右键任意位置 → `open()`（简化实现，非精确定位）

---

### 2.3 AI 思考中指示器（`aiThinkingView.js`）

**DOM 元素：**
```html
<div class="ai-thinking-card" id="aiThinkingCard" role="status" aria-live="polite" hidden>
  <span class="ai-thinking-dot" aria-hidden="true"></span>
  <span id="aiThinkingText">正在生成命令...</span>
</div>
```

**状态文本规则：**

| 状态 | 显示文本 | 说明 |
|------|---------|------|
| 初始（非活跃） | `hidden=true` | 不显示 |
| 请求短于 88 字符 | `正在生成命令...：{完整请求}` | 直接拼接 |
| 请求长于 88 字符 | `正在生成命令...：{前87字}…` | 截断+省略号 |
| 无请求文本 | `正在生成命令...` | 默认消息 |
| 完成 | `hidden=true` + `message: "已完成 · {elapsed}"` | 时间格式 ms/s |

---

### 2.4 命令确认弹窗（`commandDialogView.js`）

**DOM 结构（`terminalLayout.js` 中定义）：**
```html
<dialog class="command-dialog" id="commandDialog">
  <form method="dialog">
    <div class="dialog-kicker">AI 命令建议</div>
    <h2 class="dialog-title" id="commandDialogTitle">确认要执行的命令</h2>
    <p class="dialog-explanation" id="commandDialogExplanation">{explanation}</p>
    <p class="dialog-risk" id="commandDialogRisk" data-level="{riskLevel}">{riskNote}</p>
    <label>命令 <input id="commandDialogInput" name="command" /></label>
    <p class="dialog-validation" id="commandDialogValidation" hidden>命令不能为空。</p>
    <div class="dialog-actions">
      <button id="commandDialogCancel" type="button" value="cancel">取消</button>
      <button class="primary" id="commandDialogExecute" type="submit" value="execute">执行</button>
    </div>
  </form>
</dialog>
```

**data-level 样式映射：**
| riskLevel | CSS 含义 |
|-----------|---------|
| `low` | 默认（低风险，无特殊样式） |
| `medium` | 中风险（警告色） |
| `high` | 高风险（红色警示） |

**交互流程：**
1. 弹窗显示，命令自动填入 input，全选
2. 用户可编辑命令文本
3. 命令为空时 "执行" 按钮 disabled + "命令不能为空" 显示
4. 取消 → 记录 `outcome: "cancelled"` 到 AI 历史
5. 执行 → 记录 `outcome: "executed"` → 通过 SSH 发送命令

---

### 2.5 AI 配置弹窗（`terminalLayout.js` + `main.js`）

**DOM 结构：**
```html
<dialog class="settings-dialog" id="aiConfigDialog">
  <form method="dialog">
    <div class="dialog-kicker">AI 设置</div>
    <h2 class="dialog-title" id="aiConfigDialogTitle">DeepSeek 配置</h2>
    <p class="dialog-explanation">配置 API Key 和模型后，中文运维请求会生成可确认的命令建议。</p>
    <div class="settings-grid">
      <label>OpenAI Base URL <div class="readonly" id="baseUrl">https://api.deepseek.com</div></label>
      <label>Anthropic URL <div class="readonly" id="anthropicBaseUrl">https://api.deepseek.com/anthropic</div></label>
      <label>模型
        <select id="model">
          <option value="deepseek-v4-pro">deepseek-v4-pro</option>
          <option value="deepseek-v4-flash">deepseek-v4-flash</option>
        </select>
      </label>
      <label>API Key <input id="apiKey" type="password" placeholder="sk-..." /></label>
    </div>
    <div class="dialog-actions">
      <button id="closeAiConfig" type="button" value="cancel">取消</button>
      <button id="clearApi" type="button">清除</button>
      <button class="primary" id="saveApi" type="button">保存</button>
    </div>
  </form>
</dialog>
```

**AI 状态摘要（侧边栏 + 状态栏）：**

| 位置 | 元素 ID | 配置完成 | 未配置 |
|------|---------|---------|--------|
| 侧边栏按钮 | `apiStatus` | `AI 已启用` + `.enabled` class | `AI 未启用` |
| 侧边栏模型 | `aiConfigModel` | `模型：{model}` | `模型：--` |
| 状态栏模型 | `statusbarModel` | `{model}` | `DeepSeek` |

---

## 3. 错误提示词与边界情况

### 3.1 终端错误检测（`terminalErrorCue.js`）

**检测正则模式（不区分大小写）：**

| 正则 | 匹配含义 |
|------|---------|
| `/permission denied/i` | 权限不足 |
| `/command not found/i` | 命令不存在 |
| `/no such file/i` | 文件/目录不存在 |
| `/\bfailed\b/i` | 操作失败 |
| `/\berror\b/i` | 错误输出 |
| `/connection timed out/i` | 连接超时 |
| `/could not resolve hostname/i` | DNS 解析失败 |

**输出：** 匹配到任一模式 → 返回 `"发现可能错误，可手动分析。"`；否则返回空字符串。

---

### 3.2 AI 服务错误提示（全量）

| 场景 | 错误消息 | 显示位置 |
|------|---------|---------|
| API Key 未配置（建议命令） | `请先配置 DeepSeek API Key。填写左侧 API Key 并点击保存。` | 状态栏 + AI 上下文 |
| API Key 未配置（建议命令，英文版） | `Please configure the DeepSeek API Key first.` | Rust 返回 |
| API Key 未配置（分析输出） | `请先在左侧填写并保存 DeepSeek API Key，然后再分析终端输出。` | 状态栏 + AI 上下文 |
| API Key 未配置（分析输出，纯文本） | `请先在左侧填写并保存 DeepSeek API Key，然后再输入中文运维请求。` | AI 上下文面板 |
| 网络错误 | `DeepSeek 请求失败: {error}` | Rust 错误 |
| 响应解析失败 | `DeepSeek 响应解析失败: {error}` | Rust 错误 |
| 空响应 | `DeepSeek 响应中没有可显示的解释内容` | Rust 错误 |
| 命令建议无 JSON | `DeepSeek response did not contain a JSON command suggestion` | Rust 错误 |
| 命令建议无 command 字段 | `DeepSeek command suggestion did not include a command` | Rust 错误 |
| 命令建议无 explanation 字段 | `DeepSeek command suggestion did not include an explanation` | Rust 错误 |
| 操作计划无 JSON | `DeepSeek 响应中没有 JSON 操作计划` | Rust 错误 |
| 客户端构建失败 | `DeepSeek client setup failed: {error}` | Rust 错误 |
| HTTP 错误 | `DeepSeek 返回错误 {status}: {text}` | Rust 错误 |
| AI 建议失败（前端捕获） | `AI 命令建议失败：{error}。请检查 API Key、模型和网络后重试。` | 状态栏 |
| AI 建议失败恢复建议 | `请检查 API Key、模型和网络后重试。` | AI 上下文 |
| AI 分析失败（前端捕获） | `AI 分析失败：{error}` | 灯泡弹窗 |
| AI 分析失败恢复建议 | `请检查 API Key、模型和网络后重试。` | 灯泡弹窗 |
| AI 忙 | `AI 正在处理上一条请求，请稍等。` | 状态栏 |
| 未连接 SSH | `请先连接 SSH 会话，再发送命令。` | 状态栏 |
| API 保存成功 | `DeepSeek API 已保存` | 状态栏 |
| API 未启用 | `DeepSeek API 未启用。请填写 API Key 后保存。` | 状态栏 |
| API 保存失败 | `API 保存失败：{error}。请检查 Key 和网络后重试。` | 状态栏 + API 状态 |
| API 已清除 | `DeepSeek API Key 已清除` | 状态栏 |

---

### 3.3 SSH/终端相关错误提示

| 场景 | 消息 |
|------|------|
| 发送失败 | `SSH 未连接或会话已结束：{error}。请重新连接 SSH 会话。` |
| 连接中 | `正在连接...` |
| 已连接 | `已连接` |
| 已断开 | `已断开` |
| 会话结束 | `SSH 会话已结束` |
| 输入取消 | `输入已取消` |
| 命令不能为空 | `命令不能为空。` |
| 命令已填入 | `命令已填入终端。` |
| 已发送命令 | `已发送 AI 建议命令` |
| 工具命令已发送 | `已发送工具命令` |
| 连接失败 | `连接服务器失败：{error}` |
| 需要密码 | `请输入服务器密码后再连接。` |

---

## 4. ANSI 终端内嵌输出规范

### 4.1 颜色方案

| 用途 | ANSI 代码 | 前景色/样式 |
|------|----------|------------|
| AI 分析框线（上/下） | `\x1b[1;36m` | **加粗青色** |
| AI 分析框中间线 | `\x1b[1;36m` | **加粗青色** |
| 建议标签 `│ 建议:` | `\x1b[1;33m` | **加粗黄色** |
| 风险标签 `│ ⚠ 风险:` | `\x1b[1;31m` | **加粗红色** |
| 错误标签 `│ ✕ 错误:` | `\x1b[1;31m` | **加粗红色** |
| 分析内容 `│ xxx` | `\x1b[36m` | 青色（普通） |
| 恢复标签 `│ 恢复:` | `\x1b[1;32m` | **加粗绿色** |
| 底部提示文本 | `\x1b[90m` | 灰色 |
| 💡 灯泡提示 | `\x1b[90m` | 灰色 |

### 4.2 灯泡标记写入（`aiPopup.js showBulb()`）

```
\r\n\x1b[90m💡 点击这里查看 AI 解释\x1b[0m\r\n
```

**写入时机：** 终端输出末尾（在 `showBulb()` 中调用，当前由 `onOutputSettled` 触发链调用）

### 4.3 xterm.js 终端配置

| 设置 | 值 |
|------|-----|
| `cursorBlink` | `true` |
| `convertEol` | `true` |
| `fontFamily` | `Cascadia Mono, Consolas, 'Microsoft YaHei UI', monospace` |
| `fontSize` | `15` |
| `lineHeight` | `1.18` |
| `scrollback` | `10000` |
| `allowProposedApi` | `true` |
| `theme.background` | `#000000` |
| `theme.foreground` | `#d7f9df` |
| `theme.cursor` | `#22ff88` |
| `theme.selectionBackground` | `#155e3b` |

---

## 5. 弹窗与对话框 UI 文本

### 5.1 删除服务器确认弹窗

```
┌──────────────────────────────────┐
│ 删除服务器                        │
│ 确认删除这台服务器？               │
│ {name} · {username}@{host}       │
│                  [取消]  [删除]   │
└──────────────────────────────────┘
```

### 5.2 快速连接弹窗（`Dialog.prompt`）

```
┌──────────────────────────────────┐
│ 快速连接                          │
│ 输入 SSH 连接地址                  │
│ [ssh user@host:port            ] │
│ placeholder: root@              │
└──────────────────────────────────┘
```

**解析规则：** 正则 `/^(?:ssh:\/\/)?([^@]+)@([^:]+)(?::(\d+))?$/`

### 5.3 SSH 隧道弹窗

```
┌──────────────────────────────────────┐
│ SSH 隧道                              │
│ 端口转发配置                          │
│ 通过当前 SSH 连接创建端口转发隧道…      │
│                                      │
│ 本地端口 [8080]                       │
│ 目标主机 [127.0.0.1]                 │
│ 目标端口 [80]                         │
│ 转发模式 [本地转发(-L)▼]              │
│                                      │
│ 生成的隧道命令                        │
│ ┌──────────────────────────────────┐ │
│ │ ssh -L 8080:127.0.0.1:80 ...    │ │
│ └──────────────────────────────────┘ │
│                    [关闭] [生成] [复制]│
└──────────────────────────────────────┘
```

### 5.4 快捷键帮助弹窗（F1）

```
┌──────────────────────────────┐
│ 快捷键帮助                    │
│                              │
│ Ctrl+T        新建标签        │
│ Ctrl+W        关闭标签        │
│ Ctrl+Tab      下一标签        │
│ Ctrl+Shift+Tab 上一标签       │
│ Ctrl+Shift+\  垂直分屏        │
│ Ctrl+Shift+-  水平分屏        │
│ Ctrl+Shift+C  复制            │
│ Ctrl+Shift+V  粘贴            │
│ Ctrl+Shift+F  终端搜索        │
│ Ctrl+Shift+P  快速连接        │
│ Ctrl+L        清屏            │
│ Esc           关闭AI面板/搜索  │
└──────────────────────────────┘
```

---

## 6. 交互流程事件序列

### 6.1 中文输入 → AI 命令建议 → 执行完整流程

```
用户输入中文
  │
  ├─► term.onData(data)
  │     │
  │     ├─► classifyTerminalInput(input)
  │     │     └─► 含中文字符 → "natural-language"
  │     │
  │     ├─► submitCurrentLine()
  │     │     └─► handleNaturalLanguageRequest(input)
  │     │
  │     ├─► aiConfigured? 
  │     │     ├─ No → onAiConfigRequired() → focusAiKeyInput()
  │     │     │      状态栏: "请先配置 DeepSeek API Key..."
  │     │     │
  │     │     └─ Yes → aiBusy = true
  │     │              │
  │     │              ├─► onAiThinking({active:true, request:input})
  │     │              │     DOM: aiThinkingCard 显示 "正在生成命令...：{input}"
  │     │              │
  │     │              ├─► aiClient.suggestTerminalCommand({userRequest, output}) 
  │     │              │     └─► Tauri invoke "terminal_command_suggestion"
  │     │              │           ├─► load_ai_provider_settings()
  │     │              │           ├─► unprotect_secret(api_key)  [DPAPI 解密]
  │     │              │           ├─► build_deepseek_terminal_agent_request()
  │     │              │           ├─► send_deepseek_request()  [HTTP POST]
  │     │              │           ├─► parse_deepseek_command_suggestion_response()
  │     │              │           └─► 返回 AiCommandSuggestionView
  │     │              │
  │     │              ├─► onAiContext({suggestion})
  │     │              │     更新 aiContextState + 灯泡面板
  │     │              │
  │     │              ├─► showCommandDialog(suggestion)
  │     │              │     ┌──────────────────────────┐
  │     │              │     │ AI 命令建议               │
  │     │              │     │ 确认要执行的命令          │
  │     │              │     │ {explanation}            │
  │     │              │     │ {riskNote}               │
  │     │              │     │ [command..............]  │
  │     │              │     │        [取消]  [执行]    │
  │     │              │     └──────────────────────────┘
  │     │              │
  │     │              ├─► 取消?
  │     │              │     └─► recordAiSuggestionHistory(outcome:"cancelled")
  │     │              │         状态栏: "已取消 AI 建议命令"
  │     │              │
  │     │              └─► 执行?
  │     │                    ├─► sendTerminalData(`${command}\r`)
  │     │                    ├─► recordAiSuggestionHistory(outcome:"executed")
  │     │                    ├─► onCommandExecuted(command)
  │     │                    │     ├─► commandHistory.record(command)
  │     │                    │     └─► runtime._pendingAnalysis = true
  │     │                    │
  │     │                    ├─► 终端输出到达...
  │     │                    │     └─► appendTerminalOutput(text)
  │     │                    │           ├─► detectErrorCue(text)
  │     │                    │           └─► 重置 settle timer (500ms)
  │     │                    │
  │     │                    └─► 输出停歇 500ms
  │     │                          └─► onOutputSettled()
  │     │                                ├─► _pendingAnalysis? Yes
  │     │                                ├─► aiBulb.open()  [灯泡弹出框打开]
  │     │                                │     └─► analyzeOutput()
  │     │                                │
  │     │                                └─► runtime.analyzeOutput()
  │     │                                      ├─► aiClient.explainTerminalOutput(outputBuffer)
  │     │                                      │     └─► Tauri invoke "terminal_explain"
  │     │                                      │           ├─► build_deepseek_terminal_explain_request()
  │     │                                      │           ├─► send_deepseek_request()
  │     │                                      │           └─► parse_deepseek_terminal_explain_response()
  │     │                                      │
  │     │                                      └─► onAiContext({analysis, recovery})
  │     │                                            └─► aiBulb.showAnalysis(data)
  │     │                                                  └─► 灯泡弹窗更新内容
  │     │
  │     └─► aiBusy = false, onAiThinking({active:false})
  │
  └─► focusTerminal()
```

### 6.2 非中文输入（直接 SSH 发送）

```
用户输入非中文
  │
  ├─► classifyTerminalInput(input)
  │     └─► "shell-command" 或 "empty"
  │
  ├─► submitCurrentLine()
  │     ├─► empty → return
  │     ├─► !connected → 状态栏："请先连接 SSH 会话，再发送命令。"
  │     └─► connected → sendTerminalData(`${input}\r`)
  │                     └─► recordCommandExecution(input)
  │
  └─► 终端输出到达 → appendTerminalOutput() → 检测错误 + 停歇后触发分析
```

### 6.3 事件总线事件列表

| 事件名 | 触发时机 | 数据 |
|--------|---------|------|
| `EVENTS.CONNECT_SUCCESS` | SSH 连接成功 | `{target, name}` |
| `EVENTS.CONNECT_FAIL` | SSH 连接失败 | `{error}` |
| `EVENTS.DISCONNECT` | SSH 断开 | `{}` |
| `EVENTS.CLIPBOARD_COPY` | 复制操作 | - |
| `EVENTS.AI_PANEL_TOGGLE` | AI 面板开/关 | `{open: bool}` |
| `EVENTS.AI_ANALYSIS_START` | AI 分析开始 | - |
| `EVENTS.AI_ANALYSIS_DONE` | AI 分析完成 | - |
| `EVENTS.TAB_SWITCH` | 标签切换 | - |
| `EVENTS.SPLIT_*` | 分屏操作 | - |

### 6.4 右键菜单项

**终端右键菜单：**
```
复制                    Ctrl+Shift+C
粘贴                    Ctrl+Shift+V
───────────────
搜索选中文本             Ctrl+Shift+F
AI 解释选中内容
───────────────
清屏                    Ctrl+L
```

**文件管理右键菜单：**
```
下载
复制路径
重命名
删除 (danger)
───────────────
文件信息
```

---

## 7. 命令安全分类规则

### 7.1 高风险命令片段（不区分大小写，前后加空格精确匹配）

| 片段 | 风险类别 |
|------|---------|
| ` rm ` ` rm -` | 删除文件/目录 |
| ` chmod ` ` chown ` | 修改权限 |
| ` useradd ` ` userdel ` ` passwd ` | 用户管理 |
| ` reboot` ` shutdown` ` poweroff` | 系统重启/关机 |
| ` docker rm` ` docker stop` ` docker restart` | 容器生命周期 |
| ` systemctl restart ` ` systemctl stop ` ` systemctl start ` ` systemctl enable ` ` systemctl disable ` | 服务生命周期 |
| ` sudo systemctl restart ` ` sudo systemctl stop ` ` sudo systemctl start ` ` sudo systemctl enable ` ` sudo systemctl disable ` | sudo 服务操作 |

**高风险输出：**
```
risk_level: "high"
risk_note: "高风险：该命令会修改服务、文件、用户或系统状态。执行前请仔细检查目标和参数。"
```

### 7.2 交互式/流式命令检测

| 命令 |
|------|
| `journalctl -f` `tail -f` |
| `top` `htop` |
| `vim` `vi` `nano` |
| `mysql` `psql` |
| `ssh` |
| `sudo su` |

**交互式输出：**
```
interactive: true
interactive_note: "交互式或流式命令，可能需要手动退出或继续输入。"
```

### 7.3 安全分类优先级

1. **高风险检查** → 匹配任一高风险片段 → `risk_level: "high"`
2. **交互式检查** → 仅交互式无高风险 → `risk_level: "medium"` + `risk_note: "中风险：该命令可能持续输出或进入交互模式。"`
3. **默认** → `risk_level: "low"` + `risk_note: "低风险：该命令看起来是只读诊断命令。"`

---

## 8. 新手引导文本

### 8.1 引导步骤（`driver.js`）

| 步骤 | 目标元素 | 标题 | 内容 |
|------|---------|------|------|
| 1 | `.app-sidebar` | 服务器管理 | 在这里管理你的服务器列表。<br>点击 + 按钮添加新服务器，点击 ▣ 连接。 |
| 2 | `.header-left` | 标题栏 | 连接后这里会显示服务器名称、连接时长和实时 CPU/内存使用率。 |
| 3 | `#terminalStage` | 终端工作区 | 核心工作区，支持多标签页和分屏。<br>中文输入走 AI 命令建议，非中文直接发送 SSH。 |
| 4 | `#headerToggleAi` | AI 分析面板 | 点击 AI 按钮打开分析面板。<br>可以对终端输出进行分析，获取命令建议、风险提示和恢复建议。 |
| 5 | `.workspace-dock` | 文件管理 | 连接 SSH 后，在这里浏览和管理远程服务器文件。<br>支持上传、下载、新建目录等操作。 |
| 6 | `.statusbar-shell` | 状态栏 | 显示连接状态、传输速率、AI 模型和终端尺寸。<br>按 F1 查看所有快捷键。 |

**按钮文本：**
| 按钮 | 文本 |
|------|------|
| 完成 | 开始使用 |
| 关闭 | 跳过 |
| 下一步 | 下一步 |
| 上一步 | 上一步 |

**行为：**
- 首次启动延迟 1 秒自动弹出
- 完成后写入 `localStorage: ai-ops-guide-seen = "true"`
- 可通过 `guide.reset()` 重置

---

## 9. 状态栏与辅助文本

### 9.1 状态栏文本（状态驱动）

| 连接状态 | `#statusbarText` | `#statusbarDot[data-state]` |
|---------|------------------|-----------------------------|
| `idle` | 未连接 | idle |
| `connecting` | 正在连接... | connecting |
| `connected` | 已连接 | connected |
| `error` | 错误信息 | error |
| `warning` | 警告信息 | warning |

### 9.2 侧边栏状态文本

| 元素 | 动态文本示例 |
|------|-------------|
| `#serverSavedCount` | `3 已保存` |
| `#serverActiveCount` | `1 活跃` |
| `#currentServerName` | `生产网关` / `未连接` |
| `#currentServerTarget` | `root@10.0.0.12` / `连接后显示实时状态` |

### 9.3 标题栏文本

| 元素 | 示例 |
|------|------|
| `#headerServerName` | `生产网关` / `未连接` / `正在连接` / `会话已结束` |
| `#headerServerTarget` | `10.0.0.12:22` / `等待连接 SSH 会话` |
| `#headerSessionTimer` | 连接计时（hidden 默认） |
| `#headerCpuValue` | CPU 百分比 |
| `#headerMemValue` | 内存使用 |

### 9.4 终端工作区标签

| 元素 | 文本 |
|------|------|
| `.terminal-label` | `AI 运维工作区` |
| `#terminalRoute` | `未连接 SSH 会话` / 连接目标 |

### 9.5 文件面板

| 元素 | 示例 |
|------|------|
| `#toolPanelTitle` | `文件管理` |
| `#toolPanelSubtitle` | `浏览当前 SSH 服务器文件目录` |
| `#sftpTool .empty-note` | `连接服务器后显示远程目录` |

### 9.6 输入分类逻辑（`commandPolicy.js`）

| 输入 | 分类 | 处理 |
|------|------|------|
| 空字符串 | `empty` | 忽略 |
| `是` `好` `嗯` `嗯嗯` `可以` `确认` `继续` `不要` `取消` `否` `不用` | `shell-command` | 直接 SSH 发送 |
| 含中文字符 `\u4e00-\u9fff` | `natural-language` | AI 命令建议流程 |
| 其他（纯英文/命令） | `shell-command` | 直接 SSH 发送 |

---

## 附录 A：提示词版本历史

| 版本 | 日期 | 变更 |
|------|------|------|
| 1.0 | 2026-06-16 | 初始版本：DeepSeek 命令建议 + 输出分析 + 操作计划 |
| 1.0 | 2026-06-22 | 本文档创建：全量 UI 提示词与交互规范汇总 |

---

## 附录 B：关键文件索引

| 文件 | 包含的提示词/UI文本 |
|------|-------------------|
| `crates/core/src/ai.rs` | AI System Prompts ×3，响应解析器 |
| `crates/core/src/models.rs` | 数据模型、安全分类规则 |
| `src-tauri/src/main.rs` | AI Tauri 命令、错误消息 |
| `src-tauri/src/deepseek_client.rs` | HTTP 错误消息 |
| `src/ai/aiClient.js` | 前端 AI 调用封装 |
| `src/terminal/terminalWorkspaceRuntime.js` | 自然语言处理流程、状态管理 |
| `src/terminal/commandPolicy.js` | 输入分类规则 |
| `src/terminal/terminalErrorCue.js` | 错误检测正则 |
| `src/js/aiPopup.js` | 灯泡弹出框 DOM + 样式 + 交互 |
| `src/js/aiTerminalOutput.js` | 终端内嵌 ANSI 分析输出 |
| `src/js/aiFloatingPanel.js` | 浮层面板 |  
| `src/ai/aiThinkingView.js` | 思考中指示器 |
| `src/ai/commandDialogView.js` | 命令确认弹窗 |
| `src/ai/aiConfigurationView.js` | AI 配置摘要 |
| `src/ai/aiContextPanelView.js` | AI 上下文状态 |
| `src/layout/terminalLayout.js` | 全 UI 布局 HTML（含所有弹窗 DOM） |
| `src/js/guide.js` | 新手引导 |
| `src/main.js` | Toast 事件、右键菜单、键盘快捷键 |
