# russh 完整迁移计划

## 当前架构

```
前端 xterm.js
    │
    ▼ Tauri invoke (async)
┌─────────────────────────────────┐
│  main.rs (Tauri commands)       │
│  ├─ terminal_connect ──┐        │
│  ├─ terminal_write     │        │
│  ├─ remote_directory* ─┤        │
│  └─ server_metrics* ───┤        │
└────────────────────────┬────────┘
                         ▼
┌─────────────────────────────────┐
│  terminal_session.rs            │
│  TerminalSessionManager         │
│  ├─ connect() → spawn ssh PTY   │  ← 系统 ssh 进程
│  ├─ write()   → PTY stdin       │
│  ├─ list_directory() → shell    │  ← PTY ssh + 脚本
│  └─ run_capture_command()       │  ← PTY ssh + 命令
└─────────────────────────────────┘
         │
         ▼ 系统 ssh 进程 (portable-pty)
```

## 目标架构

```
前端 xterm.js
    │
    ▼ Tauri invoke (async)
┌─────────────────────────────────┐
│  main.rs (Tauri commands)       │
└──────────────┬──────────────────┘
               ▼
┌─────────────────────────────────┐
│  terminal_session.rs            │
│  TerminalSessionManager         │
│  ├─ connect() → russh + PTY     │  ← 纯 Rust SSH
│  ├─ write()   → channel data    │
│  ├─ list_directory() → SFTP     │  ← russh-sftp
│  └─ run_capture_command()       │  ← russh exec
├─────────────────────────────────┤
│  russh_client.rs                │
│  RusshSession                    │
│  ├─ interactive channel         │
│  ├─ SFTP operations             │
│  └─ exec commands               │
└─────────────────────────────────┘
         │
         ▼ 纯 Rust SSH (russh + ring crypto)
```

---

## 关键风险

| # | 风险 | 严重度 | 缓解 |
|---|------|--------|------|
| R1 | `Handle` 不实现 `Send` | 🔴 阻塞 | 方案B：后台 Tokio 任务 + channel |
| R2 | PTY 行为差异 | 🟡 中 | 保留系统 SSH 作为 fallback |
| R3 | 认证兼容性 | 🟡 中 | 逐步支持 password/keyboard-interactive/key |
| R4 | Windows PTY 支持 | 🟡 中 | 测试 russh PTY on Windows |

---

## 阶段 1: 解决 `Handle: !Send` 阻塞（2-3 天）

### 方案 A: 等待 russh 上游修复
- 在 russh repo 提 issue/PR 添加 `Send` bound
- 时间不可控

### 方案 B: 后台 Tokio 任务 + mpsc channel（推荐）
```
Tauri Command (Send future)
    │
    ├─ spawn_blocking 或直接调用
    │
    ▼
TerminalSessionManager
    │
    ├─ sftp: Mutex<Option<mpsc::Sender<SftpRequest>>>
    │
    ▼
后台 Tokio 任务 (单线程, 不需要 Send)
    │
    ├─ 持有 russh::client::Handle
    ├─ 持有 russh_sftp::SftpSession
    ├─ 接收 mpsc::Receiver<SftpRequest>
    └─ 执行 SFTP 操作 → oneshot::Sender 返回结果
```

```rust
// 架构示意
enum SftpRequest {
    ListDir { path: String, reply: oneshot::Sender<Result<...>> },
    Download { path: String, reply: oneshot::Sender<Result<...>> },
    Upload { dir: String, name: String, data: Vec<u8>, reply: oneshot::Sender<Result<...>> },
    Delete { path: String, reply: oneshot::Sender<Result<...>> },
    CreateDir { parent: String, name: String, reply: oneshot::Sender<Result<...>> },
}

// 后台任务（在 tokio::spawn 中运行，不需要 Send）
async fn sftp_worker(mut rx: mpsc::Receiver<SftpRequest>, session: russh::client::Handle<NoopHandler>) {
    let sftp = open_sftp(&session).await.unwrap();
    while let Some(req) = rx.recv().await {
        match req { ... }
    }
}
```

### 方案 C: local_set 单线程运行时
```rust
// 使用 tokio::task::LocalSet 在单个线程上运行所有 russh 操作
let local = tokio::task::LocalSet::new();
local.spawn_local(async { /* russh ops */ });
```

**推荐方案 B**：最可控，已在同类项目验证。

---

## 阶段 2: SFTP 文件操作迁移（1-2 天）

### 2.1 实现 sftp_worker 后台任务
- 文件: `src-tauri/src/sftp_worker.rs`
- 使用 `mpsc::unbounded_channel` + `oneshot::channel` 模式
- 在 `TerminalSessionManager::connect()` 中启动

### 2.2 迁移文件操作命令
- `remote_directory_list` → SFTP `list_dir`
- `remote_file_download` → SFTP `read`
- `remote_file_upload` → SFTP `write`
- `remote_path_delete` → SFTP `remove_file/remove_dir`
- `remote_directory_create` → SFTP `create_dir`
- 保留 shell 命令作为 fallback

### 2.3 测试
- 连接测试服务器
- 逐项测试文件操作
- 对比 SFTP vs shell 输出一致性

---

## 阶段 3: exec 命令迁移（1 天）

### 3.1 实现 exec 通道
```rust
pub async fn exec_capture(&self, command: &str) -> Result<String, String> {
    // 通过 russh channel_open_session + exec 执行命令
}
```

### 3.2 迁移
- `server_metrics_current` → russh exec
- `server_process_list` → russh exec
- `server_service_list` → russh exec
- `server_service_action` → russh exec

---

## 阶段 4: 交互终端迁移（3-5 天）

### 4.1 核心实现
```rust
pub async fn start_interactive_shell(&self, term_tx: mpsc::UnboundedSender<TermEvent>) {
    let channel = self.session.channel_open_session().await?;
    channel.request_pty(false, "xterm-256color", cols, rows, 0, 0, &[]).await?;
    channel.request_shell(false).await?;

    // Spawn reader task
    tokio::spawn(async move {
        loop {
            match channel.wait().await {
                Some(ChannelMsg::Data { data, .. }) => {
                    let text = String::from_utf8_lossy(&data).to_string();
                    term_tx.send(TermEvent::Data(text)).ok();
                }
                Some(ChannelMsg::ExitStatus { .. }) | None => {
                    term_tx.send(TermEvent::Ended("会话结束".into())).ok();
                    break;
                }
                _ => {}
            }
        }
    });
}

pub async fn write(&self, data: &[u8]) {
    self.channel.lock().await.as_mut().unwrap().data(data).await;
}
```

### 4.2 TerminalSessionManager 重构
```
TerminalSessionManager
├─ session: Mutex<Option<RusshSession>>
│   ├─ handle:  russh::client::Handle (非 Send)
│   ├─ channel: russh::Channel<Msg>
│   └─ term_tx: mpsc::UnboundedSender<TermEvent>
├─ sftp_tx: Mutex<Option<mpsc::UnboundedSender<SftpRequest>>>
└─ 后台 Tokio 任务 (单线程, local_set)
```

### 4.3 终端事件转发
```
russh Channel Data → 后台任务 → mpsc channel → Tauri emit → xterm.js
```

### 4.4 兼容性
- 保留系统 SSH fallback（环境变量 `AI_OPS_USE_SYSTEM_SSH=1`）

---

## 阶段 5: 清理 & 文档（1 天）

### 5.1 移除旧代码
- 删除 `portable-pty` 依赖
- 删除 `ssh_helpers.rs`（不再需要 shell 命令构建）
- 删除 `run_ssh_capture` / `run_ssh_capture_pty` 等函数
- 删除 `parse_directory_entries` 等解析函数

### 5.2 更新
- `Cargo.toml` 移除 `portable-pty`
- 更新 `SESSION_TECH_NOTE.md`
- 添加迁移文档

---

## 时间估算

| 阶段 | 预估 | 风险 |
|------|------|------|
| 1: Handle Send 问题 | 2-3天 | 中 |
| 2: SFTP 文件操作 | 1-2天 | 低 |
| 3: exec 命令 | 1天 | 低 |
| 4: 交互终端 | 3-5天 | 高 |
| 5: 清理 | 1天 | 低 |
| **总计** | **8-12天** | |

---

## 回滚策略

每个阶段设置 feature flag：
```toml
[features]
use-russh-terminal = []  # 阶段4启用
use-russh-sftp = []      # 阶段2启用
```

未启用时回退到系统 SSH 实现。
