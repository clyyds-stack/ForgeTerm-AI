# ai-operations-assistant-tauri 技术说明

## 最高优先级

后续开发先阅读 `PROJECT_MEMORY.md`。如果旧计划、旧代码、旧文档与 `PROJECT_MEMORY.md` 冲突，以 `PROJECT_MEMORY.md` 为准。

## 当前技术路线

- 不再使用 HTML + CSS + JavaScript 作为前端主路径。
- 当前 UI 是 Rust 原生桌面 UI，使用 `egui/eframe`。
- UI 只负责展示和收集输入，业务逻辑放在 Rust 后端模块。
- 终端使用内置 Rust `russh` SSH 客户端，不调用系统 `ssh.exe`。
- 终端显示使用 vt100 屏幕状态渲染，不能用演示文本模拟 SSH 输出。

## 当前文件管理实现

文件管理不是 HTML/JS 实现，也不是系统 ssh 实现。

当前文件管理使用真正的 SFTP 协议，在 Rust 后端中实现：

- UI 展示：`crates/desktop/src/main.rs`
- 后端状态和调度：`crates/desktop/src/backend.rs`
- 真实远程文件逻辑：`crates/desktop/src/remote_files.rs`

`remote_files.rs` 使用内置 `russh` 建立 SSH 连接，然后启动 `sftp` subsystem，并通过 `russh-sftp` 的 `SftpSession` 执行文件操作：

- 列目录：`SftpSession::read_dir`
- 路径规范化：`SftpSession::canonicalize`
- 新建目录：`SftpSession::create_dir`
- 删除文件/目录：`SftpSession::remove_file` / `SftpSession::remove_dir`
- 重命名：后端已预留 `SftpSession::rename` 能力，当前 UI 暂未暴露显眼入口
- 父目录计算：后端 `remote_files::parent_path`

当前文件管理已经显示真实远程目录和文件列表，左侧目录树也从真实 `file_manager.entries` 中提取子目录。没有真实数据时不能显示假目录、假文件或提示文案。

## 尚未实现的文件能力

当前已接入 SFTP 协议用于列目录、新建目录和右键删除。上传、下载、拖拽、进度队列、权限编辑等能力尚未接入。后续如果实现这些能力，应继续放在 Rust 后端模块中，继续使用 `russh`/`russh-sftp`，不要回退到 HTML/JS 前端、远程 shell `ls` 解析或系统 `ssh.exe`。

## 常用命令

```bash
npm start
npm run build
cargo check -p ai-operations-assistant-desktop
```

`npm start` 等价于运行 Rust 原生桌面程序；`npm run build` 等价于构建 `ai-operations-assistant-desktop`。

## 2026-06-22 文件管理默认目录

文件管理连接服务器后的默认目录必须是远程根目录 `/`，不能默认进入登录用户目录或 `/root`。空路径、连接后首次刷新、父路径兜底和相对路径拼接都要落到 `/`。
