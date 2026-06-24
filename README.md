# ForgeTerm AI

ForgeTerm AI 是一个使用 Rust 构建的桌面运维助手，用于管理 SSH 服务器、操作远程文件、创建本地端口隧道，并通过自定义 AI Provider 辅助日常运维工作。

![ForgeTerm AI 主界面](docs/images/forgeterm-ai-main.png)

## 功能特性

- SSH 服务器配置管理
- 每台服务器独立的多终端会话
- 远程文件浏览、上传、下载、重命名、删除和文本编辑
- 基于 SSH `direct-tcpip` 的本地端口隧道
- 每台服务器独立的 AI 请求队列、忙碌状态、对话上下文和任务状态
- 全局共享的自定义 AI Provider 配置
- 每台服务器独立缓存服务器指标和文件管理状态

## 项目结构

```text
crates/
  ai-engine/   AI Provider、提示词、响应解析和本地 AI 配置存储
  desktop/     egui 桌面应用、SSH、远程文件、端口隧道和界面状态
```

主要桌面端模块：

- `backend.rs`：应用状态协调层
- `workspace.rs`：每台服务器的运行时状态
- `terminal/`：SSH 终端组件和会话管理
- `file_manager.rs`：远程文件管理状态机
- `remote_files.rs`：SFTP 文件操作
- `remote_status.rs`：服务器指标采集
- `tunnel.rs`：SSH 本地端口转发

## 环境要求

- Rust stable 工具链
- 支持 `eframe` 的 Windows、Linux 或 macOS 桌面环境
- Windows 下根据原生依赖构建情况，可能需要 CMake 和 NASM

## 运行

```bash
cargo run -p ai-operations-assistant-desktop
```

## 测试

```bash
cargo fmt
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build -p ai-operations-assistant-desktop
```

## AI 配置

项目使用自定义 OpenAI-Compatible Provider。AI Provider 配置全局共享，但每台服务器的 AI 忙碌状态、任务上下文、解释结果和请求状态相互隔离。

## 安全说明

- 不要提交 `.env`、本地缓存、日志或构建产物。
- 不要提交真实 SSH 密码或 API Key。
- `.gitignore` 已忽略 `target/`、`node_modules/`、`dist/`、`.scratch/` 和环境变量文件。

## 上传到 GitHub

在 GitHub 创建空仓库后，添加远程地址并推送：

```bash
git remote add origin https://github.com/YOUR_NAME/ai-operations-assistant.git
git push -u origin master
```

如果要使用 `main` 分支：

```bash
git branch -M main
git push -u origin main
```
