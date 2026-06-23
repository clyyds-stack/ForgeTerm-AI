# 文件结构优化实施计划

## 目标
重构 `ai-operations-assistant-tauri` 项目的文件结构，解决超大单文件问题，提升可维护性。

## 当前痛点
| 文件 | 行数 | 问题 |
|------|------|------|
| `crates/core/src/lib.rs` | 1567 | 一个文件包含所有类型/AI/执行/系统逻辑 |
| `src-tauri/src/terminal_session.rs` | 801 | 会话管理+文件操作+工具函数混在一起 |
| `src-tauri/src/main.rs` | 439 | 16个命令处理器+类型定义全部内联 |

## 优化方案

### 1. 拆分 `crates/core/src/lib.rs` → 5个模块
```
crates/core/src/
├── lib.rs          ← barrel re-exports only (~40行)
├── types.rs        ← 所有数据结构 (AiProviderSettings, LocalOperationsMemory, ServerMetrics等)
├── ai.rs           ← AI请求构建+响应解析 (build_*, parse_*)
├── execution.rs    ← ControlledExecutionChannel, 护栏, 命令分类
├── system.rs       ← 服务器指标, systemd, 进程解析器
└── diagnostics.rs  ← explain_terminal_output, suggest_terminal_followup_commands
```

### 2. 拆分 `src-tauri/src/main.rs` → 命令模块
```
src-tauri/src/
├── main.rs            ← 仅应用入口+setup (~30行)
├── commands/
│   ├── mod.rs
│   ├── terminal.rs    ← terminal_connect/write/resize/disconnect
│   ├── files.rs       ← remote_directory_list/upload/download/delete/create
│   ├── ai.rs          ← terminal_explain/command_suggestion/settings
│   └── memory.rs      ← server_profile_save/delete, ai_suggestion_history
├── terminal_session.rs  ← 保持不变(已拆分helper)
├── deepseek_client.rs
└── ai_settings_store.rs
```

### 3. 拆分 `terminal_session.rs` → 提取 helpers
```
src-tauri/src/
├── terminal_session.rs    ← session manager + file ops (~500行)
└── ssh_helpers.rs         ← normalize_path, shell_quote, scp_args, temp_path等(~300行)
```
