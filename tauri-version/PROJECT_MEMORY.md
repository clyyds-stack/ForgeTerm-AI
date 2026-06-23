# 项目记忆文档

更新时间：2026-06-22

本文件是后续开发的最高优先级项目记忆。若旧计划、旧代码、旧文档与本文件冲突，以本文件为准。

## 当前方向

本项目是本地桌面端 AI 运维终端，核心体验是 SSH 终端、AI 命令建议、命令确认执行、终端输出分析、远程文件管理。

产品英文名：ForgeTerm AI。标题栏和窗口标题使用 `ForgeTerm AI`，左侧可保留低调 `>_` 终端符号；不要再显示 `AI 运维终端`、乱码方块或工程占位式品牌文案。应用数据目录暂时继续沿用旧目录名以兼容已有配置。

中文字体规则：不要在中文 UI 文案上强制 `.monospace()`，否则 Cascadia/Consolas 可能显示方块。微软雅黑必须同时加入 Proportional 和 Monospace fallback；命令确认弹窗的标题、说明、风险正文使用比例字体，命令输入框才保留深色输入样式。

当前前端方向已经改变：不要继续使用 HTML + CSS + JavaScript 作为新前端主路径。后续 UI 使用 Rust 原生优秀 UI 库实现，目前采用 `egui/eframe`。

旧的 Web/Tauri 前端文件已经深度清理，不再作为参考或运行入口；不要恢复 `src/`、`src-tauri/`、`index.html`、`vite.config.js`、`package-lock.json` 等旧前端文件。

## 运行入口

主项目目录：

`C:\Users\CHENLEI\Desktop\ai-operations-assistant-tauri\tauri-version`

当前默认运行方式：

```bash
npm start
```

等价于：

```bash
cargo run -p ai-operations-assistant-desktop
```

当前默认构建方式：

```bash
npm run build
```

## 2026-06-22 删除服务器规则

删除当前选中的服务器时，必须断开真实 SSH 会话、停止隧道，并清空终端屏幕、输出缓冲、输入缓冲和待提交输入；删除非当前服务器时不得影响当前 SSH 连接。不要为了这个行为恢复标题栏“清屏”按钮。

## 2026-06-22 侧栏操作按钮规则

左侧底部 `隧道` 和 `AI 设置` 必须是整行真实可点击区域，点击后分别打开隧道配置窗口和 AI 设置窗口；不要只用 Frame/Label 画出看起来像按钮但没有 `Sense::click()` 的假交互。保持无背景无边框风格，hover 只通过文字/图标颜色变化反馈。

左侧底部 `隧道` 和 `AI 设置` 悬浮时不要弹出 egui tooltip 气泡；hover 反馈只保留文字/图标颜色变化。

## 2026-06-22 文件管理实现规则

文件管理不再显示假目录/假文件。当前第一版后端使用内置 `russh` 打开独立 SSH exec channel 执行远程文件命令来获取真实目录列表和新建目录，不调用系统 `ssh.exe`，也不把文件业务逻辑写进 UI。UI 只展示 `DesktopBackend.file_manager` 状态：当前路径、真实条目、刷新状态和新建目录输入。刷新、进入目录、返回上级、新建目录都必须通过 backend 方法触发。

文件管理目录树在未连接或尚未获取真实 `current_path` 时必须保持空白结构，只显示“目录”表头和分隔线；不要显示 `..`、`/`、占位节点或假导航项。只有获取到真实远程路径后才显示返回上级和路径层级。

## 2026-06-22 隧道窗口样式规则

`隧道` 配置必须显示在窗口中间，但不能使用 egui 默认标题栏或大面积空白。保持统一深色紧凑浮层样式：无系统标题栏、深色面板、4px 圆角、低对比细边框、紧凑标题行、右侧关闭按钮、紧凑表单和底部操作。按钮文字若遇到编码问题，优先使用 Rust Unicode 转义，避免界面出现 `????`。

`AI 设置` 也必须使用同样的居中紧凑深色浮层样式：无系统标题栏、无说明长句、无大标题层级、字段宽度收敛、右上角关闭、底部保存/清除/取消。不要回退到 egui 默认带标题栏的大弹窗。

AI 设置需要支持获取模型列表：UI 只提供模型下拉框和位于模型下拉框右侧的“获取模型列表”按钮；真实请求逻辑放在 `ai-engine`/backend，调用 OpenAI 兼容 `/models` 接口，使用当前 Base URL 和填写中或已保存的 API Key。获取到的模型列表只用于选择当前主模型，不要显示“快速模型”字段，也不要写死假模型列表。
AI 设置弹窗里的模型下拉框在成功返回真实模型列表之前，不允许显示默认模型名；只能显示 `请先获取模型` 这类提示，也不能展开包含默认模型的假列表。Base URL 的“填完”标准是输入框失去焦点，只有 Base URL 输入框失去焦点且内容发生变化后才自动获取模型列表，不要一边输入一边请求；保留“获取模型”按钮作为手动重试入口。保存 AI 设置时不要因为尚未获取模型列表而报错或阻止保存；获取成功后如果当前模型不在返回列表中，自动选择第一个真实模型。

AI 设置的模型下拉框必须使用深色自绘控件，和 `dark_text_input`/深色按钮统一；不能使用 egui 默认浅色 `ComboBox` 外观，避免白底下拉框破坏风格。

模型下拉列表也不能使用 egui 默认 `popup_below_widget` 的白色外框；使用自绘 `Area + Frame::NONE` 深色列表，边框只保留低对比细线。

服务器工作区规则：右侧会话标签、终端和文件管理是一个“服务器页面”整体。切换左侧服务器只切换当前页面，不能断开其他服务器页面的 SSH；每台服务器必须保留自己的终端连接、终端输出、输入缓冲和 vt100 屏幕状态，方便随时切回。删除服务器时才断开并清理对应页面。

底部状态栏和侧栏底部模型信息必须实时显示当前实际使用的模型 ID，不要加 `正在使用的模型：` 前缀。当前桌面 UI 只暴露一个模型选择，中文 AI 命令建议也必须使用这个主模型，不再显示或使用“快速模型”入口。未配置 AI/API Key 时不得显示默认模型名，必须显示 `AI 未配置`，避免误导用户以为模型已经可用。

弹窗规则：同一时间只能打开一个弹窗/浮层。打开添加服务器、编辑服务器、隧道、AI 设置、命令确认时，必须先关闭其他弹窗。所有无系统标题栏浮层都必须支持拖动，拖动应移动浮层自身位置，不要触发主窗口拖动。

左侧底部操作区不能在模型行下方留空隙，也不能把模型行压进底部状态栏。`actions_height` 必须刚好容纳 `操作` 标题、隧道、AI 设置和 20px 当前模型行；模型行用固定高度绘制，完整显示后贴近底部边界。

左侧 `当前服务器` 状态卡必须是紧凑高度，未连接时只容纳标题、刷新按钮和连接状态；不要固定成 200px 以上导致卡片内部出现大块空白。剩余高度应该给服务器列表。

等价于：

```bash
cargo build -p ai-operations-assistant-desktop
```

## 架构原则

UI 只负责展示和收集用户输入，不承载业务逻辑。

所有业务逻辑写入后端或专门逻辑模块：

- SSH 连接、断开、命令发送、终端 I/O：放在终端后端模块。
- 中文输入识别、AI 命令建议、AI 配置、命令确认执行：放在桌面后端或 AI Engine。
- 服务器列表、状态消息、文件选择等状态：放在桌面后端状态。
- 文件管理/SFTP 行为：放在后端，不在 UI 中硬编码真实业务逻辑。
- UI 层可以保留少量布局状态，例如窗口是否打开、当前选中的视觉项，但不要直接调用 AI Provider、读写配置文件、判断命令安全等级、实现 SSH/SFTP 业务流程。

当前核心文件：

- `crates/desktop/src/main.rs`：Rust 原生 UI 展示层。
- `crates/desktop/src/backend.rs`：桌面后端状态和业务编排。
- `crates/desktop/src/terminal/widget.rs`：终端显示和输入组件。
- `crates/desktop/src/terminal/ssh.rs`：SSH/PTY 后端。
- `crates/ai-engine/src/`：AI 配置、Provider、命令建议、安全判断、存储等逻辑。

## UI 记忆

UI 视觉规范以 `docs/UI_VISUAL_STYLE_GUIDE.md` 为准。后续改原生 `egui/eframe` UI 时，也要把该规范中的颜色 token、字号、间距、圆角、标题栏/状态栏/侧栏/文件管理尺寸映射到 Rust UI，不要只参考旧截图凭感觉改。

UI 必须贴近用户最新参考图：

`D:\Program Files\xwechat_files\wxid_lb8kjet2x21j22_d2cc\temp\RWTemp\2026-06\8e48050eb449bbeb40040cec1c2b76ac.jpg`

2026-06-22 UI 修正记忆：

- 当前 UI 仍需继续贴近原参考图，不要做成另一套“现代卡片式仪表盘”。
- 主色要使用低饱和蓝灰/蓝紫，减少过亮、过饱和的大块高亮。
- 左侧栏的 `隧道`、`AI 设置` 要像原 UI 的侧边栏菜单项，不要做成突兀的系统按钮。
- 底部文件区要像 FinalShell 的分段停靠面板，保留 `服务器状态` 和 `SFTP` 分段标题，其中 `SFTP` 默认展开。
- 终端下方文件管理继续保留路径栏、远程目录树、文件表格，显式操作只保留 `刷新` 和 `新建`。
- 终端下方文件管理靠近 FinalShell 文件管理：左侧目录树、右侧表格，表格列为 `文件名`、`大小`、`类型`、`用户/用户组`、`权限`、`修改时间`。文件管理必须使用与主应用统一的深色工具面板风格，不要使用突兀浅色 Windows 风格，也不要在顶部放突兀的浅色路径工具横条。
- 后续继续向“深色工具面板 + 细边框 + 树形列表 + 停靠面板”靠拢，避免大圆角、大色块、大卡片和营销式空状态。
- 空终端文案不能再出现“添加服务器”，应表达为选择服务器或填写 SSH 连接后进入会话。
- 2026-06-22 已将原生 UI 进一步按 `UI_VISUAL_STYLE_GUIDE.md` 重构：GitHub Dark 色值、36px 标题栏、24px 状态栏、260px 侧栏、侧栏当前服务器状态面板、文件管理 dock/resizer/路径行结构。
- 2026-06-22 继续补齐规范：空终端改为紧凑终端工作区空态，文件 dock 采用 300px 初始高度语义，AI 设置弹窗使用 560px/8px 圆角/标题层级，命令确认弹窗使用 620px/说明块/风险块/右对齐动作。
- 2026-06-22 修复原生 UI 启动闪退：`egui 0.31` 在第一帧使用多个自动布局/顶层 panel 时可能触发 `available_rect()` 或负尺寸断言。根布局改为单个 `CentralPanel`，内部用显式 `Rect` 划分 260px 侧栏和右侧工作区，避免负尺寸和 panel 顺序问题。
- 2026-06-22 终端区修正：主工作区必须始终渲染真正的 `TerminalPanel` 终端组件，未连接时也显示 vt100 终端屏幕和输入框；不要再用单独的“AI 运维工作区/root@server”假占位 UI。
- 2026-06-22 真终端修正：终端后端必须使用 Rust 内置 SSH 客户端实现，目前采用 `russh`，不要再启动系统 `ssh.exe`/OpenSSH，也不要通过 `portable-pty` 包装外部 ssh 进程。SSH 输出继续送入 vt100，命令/控制字符通过 channel 写入远程 shell；不要用 UI 文本模拟 SSH 输出、登录提示或命令执行结果；未连接时终端区保持空黑屏，不显示提示文案。
- 2026-06-22 演示 UI 清理：界面不得出现硬编码演示服务器、演示集群、假最近连接、假会话标签、假远程目录或假文件列表，例如 `边缘节点-01`、`接口沙箱`、`示例服务器`、`root@121...`、`nginx.conf`、`README` 等。没有真实数据时只显示克制空状态；连接后再展示真实 SSH/SFTP 数据。
- 2026-06-22 标题栏清理：标题栏右侧不要出现演示/占位入口 `☰`、`AI`、`翻译`、`状态`；连接状态后面也不要放 `等待连接 SSH 会话` 这类占位说明；不要显示 `CPU --%`、`MEM --` 这类占位指标。标题栏只保留产品标识、状态灯、`SSH`、`已连接/未连接`、真实终端控制，以及无背景无边框但清晰可见的最小化/最大化/关闭窗口控制。
- 2026-06-22 文件管理 UI 修正：终端下方文件管理改为深色文件管理器结构：左侧目录树，右侧文件表格，窄分隔条，表头列包含文件名、大小、类型、用户/用户组、权限、修改时间；继续禁止填充假文件/假目录数据。
- 2026-06-22 当前服务器状态面板优化：左侧 `当前服务器` 卡片保持深色工具面板风格，指标条必须是低对比细轨道，不能出现刺眼的满宽白色进度条；未连接时只显示 `--` 指标和克制的蓝色起点。
- 2026-06-22 工作区布局修正：右侧工作区必须显式分割为会话标签、终端、底部文件管理三块，终端不能用自动 `set_min_height` 把文件管理挤出屏幕；文件管理默认可见。
- 2026-06-22 侧栏图标风格修正：左侧服务器/分组标题图标必须低调统一，避免突兀的占位方块、大号加号、杂乱 Unicode 图标；优先使用细线描边、小圆点、低饱和颜色。
- 2026-06-22 文件管理布局修正：底部文件管理内部必须使用显式内容区分割，不能用 `available_height().max(...)` 把浅色面板撑成大块空白；左目录树、右表格都必须限制在 dock 可见高度内。删除顶部浅色路径工具横条。
- 2026-06-22 侧栏连接表单清理：删除左侧大块 `SSH 连接` 表单卡片（主机/端口/用户/密码/连接按钮）。后续连接入口需要按最终 UI 重新设计，不能把这个表单卡片原样放回。
- 2026-06-22 会话标签样式修正：顶部会话标签不能像亮蓝色按钮；未连接状态用暗色标签、细描边状态点和低对比文字，连接后才用克制高亮。
- 2026-06-22 文件管理空状态修正：文件管理未连接/无数据时，不要把提示渲染成表格中的假文件行或假目录节点，也不要显示 `连接 SSH 后显示远程目录/远程文件`、`等待刷新远程文件列表` 之类提示文案；目录树和文件表格保持空白结构，表头保持克制，分隔条要细。
- 2026-06-22 终端默认背景修正：vt100 默认背景色不能映射成浅色或白色；默认背景应不绘制，沿用深色终端底色。前景默认色和背景默认色必须分开处理，避免终端空白行出现白条。
- 2026-06-22 侧栏底部操作区修正：`操作`、`隧道`、`AI 设置`、模型信息必须固定在左侧栏最底部，不随服务器列表/状态卡片高度流动；底部区域高度要贴合内容，不能在下方留空隙，侧栏底部 margin 应为 0。
- 2026-06-22 当前服务器卡位置修正：左侧 `当前服务器` 状态卡固定放在底部 `操作` 区域正上方，不放在服务器列表/最近连接之后的流式内容里。
- 2026-06-22 整体风格收敛：右侧会话标签栏、终端边框、文件管理 dock 需要低对比深色工具风格。会话栏高度约 34px，文件管理 dock 高度约 240px；避免亮蓝粗边框、过高文件区、终端空态长句贴边。
- 2026-06-22 终端空态清理：终端区域未连接时不要显示任何提示文案，包括 `未连接 SSH`、连接引导、断开提示；终端区保持空黑屏，状态信息只放在标题栏/状态栏等非终端区域。
- 2026-06-22 文件表格列宽修正：文件管理右侧表格列宽必须根据可用宽度动态分配，不能让 `修改时间` 等最后列被窗口右边裁切；不要添加无意义空列。
- 2026-06-22 多服务器侧栏方向：左侧顶部使用 `服务器管理`，为后续多台服务器管理预留单一服务器列表区域；不要再拆成独立的空 `服务器`、`最近连接` 两块。右上角 `＋` 是添加服务器入口，列表为空时只显示紧凑空状态，不放回大块 SSH 连接表单或演示服务器。
- 2026-06-22 egui 滚动区规则：同一界面存在多个 `ScrollArea` 时必须显式设置唯一稳定的 `id_salt`，例如服务器列表和终端输出，避免出现 `Second use of ScrollArea ID ...` 调试红字。
- 2026-06-22 整体 UI 收敛：空服务器列表只显示低对比 `暂无服务器`，不要显示添加引导长句；左侧 `当前服务器` 卡片和 `操作` 分隔线必须低对比，不能出现亮蓝/亮灰粗边框；底部状态栏不要放 `F1 帮助` 这类占位胶囊。
- 2026-06-22 侧栏标题清理：左侧 `服务器管理` 标题前不要显示空心小方块/占位图标；添加服务器入口保留在右侧 `＋`。
- 2026-06-22 文件表头排版修正：右侧文件表格表头必须预留安全边距，优先保证 `修改时间`、`用户/用户组`、`权限` 等右侧列宽，`文件名` 使用剩余宽度；不能用单列 `max()` 导致总列宽超过容器；`修改时间` 必须完整显示在右侧边界内，表头边框保持低对比细线。
- 2026-06-22 添加服务器入口落地：左侧 `服务器管理` 右上角 `＋` 必须打开侧边弹窗/抽屉，不使用居中大弹窗，也不把表单塞进服务器列表内部。UI 只收集名称、主机、端口、用户、密码；校验和写入 `servers` 列表放在 backend。不要再显示 `添加服务器入口将在原生版本后续接入` 这类占位状态消息。
- 2026-06-22 按钮逻辑落地：标题栏最大化按钮必须在最大化/还原之间切换；左侧 `隧道` 按钮必须打开原生端口转发弹窗，但在接入 `russh` direct-tcpip 前，启动按钮不能临时调用系统 `ssh -L`。
- 2026-06-22 Windows 启动体验：桌面程序必须使用 Windows GUI subsystem，不能显示额外 cmd/console 窗口。终端连接不要启动外部 `ssh.exe`，因此不应出现系统 ssh 控制台或系统 ssh 错误框。
- 2026-06-22 弹窗风格统一：添加服务器等原生侧边弹窗不能使用 egui 默认浅色输入框、默认大标题栏或浅色按钮；必须使用深色输入框、低对比边框、左对齐紧凑标题、统一主/次按钮样式，保持与主界面工具面板一致。
- 2026-06-22 弹窗控件统一：AI 设置、隧道、命令确认、添加服务器等所有弹窗/侧边弹窗都必须使用 `dark_text_input`、`primary_button`、`secondary_button` 这套深色控件，不能回退到 egui 默认浅色按钮或浅色输入框。
- 2026-06-22 添加服务器入口可见性：左侧 `服务器管理` 右上角添加入口只显示 `＋`，不要显示 `添加` 两个字；样式与窗口控制一致，保持无背景无边框，但字号和颜色必须足够明显。
- 2026-06-22 无背景按钮交互：标题栏窗口控制和侧栏 `＋` 必须有鼠标悬浮变色反馈；不通过背景或边框体现 hover，改用文字颜色变化。关闭按钮 hover 用红色，其他窗口控制 hover 变亮，`＋` hover 变蓝。
- 2026-06-22 侧栏底部行高：`操作` 区域高度必须贴合内容，`隧道` 和 `AI 设置` 行使用统一固定高度并垂直居中，不能出现两行高度不一致、内容贴底或挤到底部状态栏的问题。
- 2026-06-22 深度清理旧前端：项目已移除旧 HTML/CSS/JS/Vite/Tauri web 前端入口，`package.json` 仅保留 Rust 原生桌面运行/构建脚本，workspace 仅保留 `crates/core`、`crates/desktop`、`crates/ai-engine`。后续不要恢复 `src/`、`src-tauri/`、`index.html`、`vite.config.js`、`package-lock.json` 等旧前端文件。
- 2026-06-22 当前服务器刷新按钮：`当前服务器` 卡片右上角 `↻` 必须是可点击按钮；未连接时只更新状态消息，连接后发送轻量状态采集命令到真实终端，不填充假指标。
- 2026-06-22 状态栏去重：底部状态栏左侧终端状态和后端状态消息相同（例如都是 `未连接`）时，只显示一次，避免 `未连接 | 未连接...` 的重复观感。
- 2026-06-22 依赖清理：`crates/desktop` 只保留实际使用的原生桌面依赖；不要重新加入未使用的 `portable-pty`、`encoding_rs`、`reqwest` 到 desktop crate。`russh` 当前用于内置 SSH 终端，`serde_json` 当前用于服务器列表持久化，属于实际依赖。
- 2026-06-22 服务器管理逻辑：服务器列表必须持久化到本机应用数据目录的 `servers.json`，密码必须使用现有 `AiStore::protect_secret` 加密后保存，启动时解密回内存供真实 SSH 连接使用。服务器行的连接、编辑、删除都是真实按钮逻辑；编辑复用添加服务器侧边弹窗，删除要同步持久化并断开当前会话/隧道。
- 2026-06-22 当前服务器卡片：不再显示 `CPU --%`、`内存 --`、`磁盘 --`、`上行 -- KB/s`、`下行 -- KB/s` 这类假指标。未连接时只显示连接状态；选中服务器后只显示真实保存的名称和 `user@host:port`。
- 2026-06-22 标题栏按钮清理：标题栏不要显示 `⎚ 清屏` 入口；保留窗口最小化、最大化/还原、关闭，以及连接后可见的断开 SSH。
- 2026-06-22 Windows SSH 启动错误处理：点击连接时不能弹出 `ssh.exe - 应用程序错误` 这类系统错误框。终端连接已经改为内置 `russh`，禁止回退到系统 OpenSSH。隧道功能在接入 `russh` direct-tcpip 前也不能临时调用系统 `ssh -L`。
- 2026-06-22 连接后 UI 密度修正：服务器列表项必须把主机信息和操作图标分区布局，编辑/删除/连接图标不能压到 `user@host` 文本上；终端字体保持工具型紧凑密度，底部文件管理默认必须有完整可见高度，不能只露一条表头边。
- 2026-06-22 服务器列表行高修正：服务器列表项必须使用固定紧凑行高，不能用 `ui.max_rect()` 作为单行内容区，否则单个服务器会被撑满整个列表卡片，操作图标掉到底部。
- 2026-06-22 终端字体修正：终端必须使用真正等宽字体，Windows 优先 `Cascadia Mono`，备选 `Consolas`；不要把微软雅黑插入 `FontFamily::Monospace`。vt100 终端输出不要作为普通可换行段落渲染，否则会破坏终端字符网格观感。
- 2026-06-22 终端专业化渲染：终端不能用 `Label/LayoutJob` 当普通文本块显示；必须按 vt100 行列网格用 painter 绘制固定 cell，动态根据面板宽高计算 rows/cols，并保留终端深色内边距、背景色、前景色、反色和光标。
- 2026-06-22 服务器列表选中态：服务器行选中不能是大块亮蓝卡片；应使用低对比暗底 + 细左侧蓝色选中线。连接/编辑/删除图标保持克制，只在 hover 或选中时出现，避免左侧列表显得像粗重按钮。
- 2026-06-22 终端输入方式：不要在终端下方放独立输入框。终端画布本身必须可聚焦并直接接收键盘输入，正在输入的内容绘制在 vt100 光标位置；回车后仍交给 backend 判断中文 AI 流程或普通 SSH 命令。
- 2026-06-22 终端光标样式：终端输入光标不要用粗糙空心方框，使用细竖线 caret，跟随当前输入文本末尾，保持专业终端观感。
- 2026-06-22 服务器行按钮可见性：服务器列表操作按钮区域必须始终占位且按钮始终低对比可见；hover 只改变颜色，不能通过创建/删除按钮改变布局，否则鼠标悬浮会闪烁，也不能隐藏到用户找不到。
- 2026-06-22 终端光标闪烁：终端获得焦点时 caret 必须按约 500ms 周期闪烁，并持续请求轻量重绘，模拟真实终端输入体验。

左侧栏保留：

- 服务器管理标题、已保存/活跃统计、右上角添加服务器入口。
- 单一服务器列表，后续用于多台 SSH 主机管理。
- SSH 连接入口使用右上角 `＋` 弹窗；当前左侧栏不要显示大块 `SSH 连接` 表单卡片。
- 底部只保留 `隧道` 和 `AI 设置`。

左侧栏不要出现：

- 底部 `添加服务器`。
- `快速命令`。
- `文件传输`。
- `命令片段`。
- 大块 `SSH 连接` 表单卡片。

文件管理面板默认展开，位于终端下方。可见操作保持克制，当前只需要 `刷新` 和 `新建`。上传、下载、同步等按钮不要作为当前主界面显式入口，除非用户后续重新要求。

## 交互逻辑记忆

终端输入规则必须保持：

- 中文运维描述输入：走 AI 命令建议。
- AI 返回命令建议后：必须弹出确认窗口。
- 用户确认后：才把命令发送到 SSH。
- 用户取消：不执行命令。
- 非中文输入：直接作为 SSH 命令发送。
- 短确认词不要走 AI，例如：`是`、`好`、`嗯`、`可以`、`确认`、`继续`、`取消`、`否`、`不用`。

终端输入虽然显示在 UI 组件里，但发送决策必须留在后端：非中文命令直接发送到真实 SSH PTY，中文运维描述先走 AI 建议和确认窗口。不要为了“像终端”把所有输入逐字符无条件直通 SSH，否则会破坏中文 AI 工作流。

AI 设置入口保留在侧边栏底部。没有 API Key 时，中文请求应该提示先配置 AI，而不是静默失败。

中文执行命令规则：中文运维请求必须走 AI 生成命令，不要做本地中文命令映射或兜底。没有配置 AI/API Key 时，必须直接弹出居中错误弹窗提示“请先配置 AI”，不要自动打开 AI 设置，也不要静默失败。

终端下方文件管理默认展开，后续真实文件列表、目录树、刷新、新建等行为应接入后端 SFTP/文件管理逻辑。

## 旧计划修正

`.hermes/plans/2026-06-22_ai-rust-refactor-plan.md` 中关于“前端保留 Vanilla JS + Tauri event system”的部分已经过期。

仍然保留的方向：

- AI 核心逻辑迁移到 Rust。
- AI Provider、配置存储、输入分类、命令安全判断、终端输出分析应归 Rust 后端。

已经被新决定覆盖的方向：

- 不再以 HTML/CSS/JS 作为新前端主路径。
- 不再把新 UI 逻辑写回旧 Web 前端。
- 原生桌面 UI 只展示，业务逻辑进入 Rust 后端。

## 开发守则

后续修改 UI 时，先检查本文件，确认没有破坏以下底线：

- 不能回到 HTML/CSS/JS 新前端。
- 不能把业务逻辑写进 UI 展示层。
- 不能改变中文输入到 AI 建议再确认执行的流程。
- 不能把被用户明确删掉的模块重新放回侧边栏。
- 不能让界面风格偏离FinalShell 类布局、终端加底部文件管理的方向。
- 不能放回任何演示用 UI 数据、假服务器、假标签页、假文件列表或假最近连接。
- 不能放回标题栏右侧的 `☰ / AI / 翻译 / 状态` 这组占位入口，也不能放回连接状态后面的占位说明文案或 `CPU --%`、`MEM --` 占位指标；窗口控制可以存在，但必须无背景无边框且清楚可见。
- 不能放回服务器空态添加引导、底部 `F1 帮助` 占位胶囊、左侧亮分隔线或亮描边状态卡。
- 文件管理区域不能回退成大块深色卡片式空状态；应保持左目录树 + 右文件表格的 FinalShell 类布局。
- 当前服务器状态面板不能回退到白色高亮进度条或大块亮色条。
- 右侧工作区不能回退到自动纵向布局导致文件管理不可见；必须保留显式终端/文件管理分区。
- 左侧栏不能回退到突兀的 `▣`、大号 `+`、杂乱方块图标；图标风格要统一克制。
- 文件管理内部不能回退到巨大浅色空白区域或浅色 Windows 风格；必须保持统一深色、紧凑的表格/树内容区。
- 不能放回文件管理顶部突兀的浅色路径工具横条。
- 会话标签不能回退到亮蓝色按钮式样式或杂乱前缀符号。
- 文件管理空状态不能回退为假文件行、假目录节点、提示文案或粗重表格。
- 终端 vt100 默认背景不能回退为浅色/白色块。
- 侧栏 `操作 / 隧道 / AI 设置 / 模型` 区域不能回退到中部流式位置，必须贴底且不留大块底部空白。
- `当前服务器` 状态卡不能回退到侧栏中部，必须紧贴在底部操作区上方。
- 右侧工作区不能回退到高亮粗边框、过高文件管理区或长句终端空态。
- 终端未连接空态不能回退到显示提示文案。
- 文件管理表头不能回退到固定总宽导致右侧列显示不全。
- 不能放回左侧大块 `SSH 连接` 表单卡片。

每次完成任何代码、UI、架构、运行方式、交互逻辑或项目约定变更后，都必须同步更新本文件。不要只改代码不改记忆文档。若变更影响技术说明，也同步更新 `SESSION_TECH_NOTE.md`。

## 2026-06-24 AI 设置 API Key 显示与清除

AI 设置弹窗打开时必须把已保存的 API Key 解密后填回 `API Key` 输入框，方便用户确认是否已有配置并清除。API Key 输入框必须使用密码掩码，不允许明文显示；保存 AI 设置后不要自动清空输入框，并且保存成功后要立即回填当前已保存 key。只有点击“清空”按钮时才删除已保存的 API Key、清空输入框并将 AI 状态改为未配置。模型列表获取逻辑也应优先使用输入框当前内容，其次才使用已保存的 key。

## 2026-06-24 错误弹窗样式

错误/失败提示弹窗必须和 AI 设置、隧道弹窗保持同一套紧凑深色浮层风格：无系统标题栏、4px 圆角、14px 内边距、低对比细边框、小号标题、标题右侧关闭按钮、底部右对齐确认按钮。不要使用大面积高亮卡片、过宽弹窗或系统 MessageBox 风格。

## 2026-06-24 ServerWorkspace 架构方向

已确认后续最值得优先优化的架构问题是把“每台服务器的一整页状态”加深为 `ServerWorkspace` 模块。服务器页面状态包括该服务器的终端会话列表、当前会话、连接状态、服务器指标、文件管理状态、SFTP worker/cache 和传输进度。文件管理状态跟随服务器 workspace，而不是跟随单个终端 session。后续重构按 `SERVER_WORKSPACE_REFACTOR_PLAN.md` 拆小提交执行；不要继续让 `App.terminal_pages`、`App.selected_terminal_sessions`、`DesktopBackend.file_manager`、`DesktopBackend.file_cache`、`DesktopBackend.sftp_worker`、`DesktopBackend.server_metrics` 长期分散维护同一个服务器页面概念。
2026-06-24 已完成第一步：新增 `crates/desktop/src/workspace.rs`，定义 `ServerWorkspace` 和 `FileWorkspace`。当前只是建立模块形状，尚未迁移 `App`/`DesktopBackend` 中的真实状态；后续继续按计划逐步搬迁，避免一次性大改。
2026-06-24 已完成第二步：终端会话列表和当前会话索引已迁移到 `DesktopBackend.workspaces[*].sessions` / `selected_session`，`App` 不再持有 `terminal_pages` 和 `selected_terminal_sessions`。后续不要把终端会话状态重新放回 `App`。
2026-06-24 已完成第三步：服务器指标已迁移到 `ServerWorkspace.metrics`，`DesktopBackend.server_metrics` 已移除。后续服务器状态显示和刷新都应通过对应 workspace 的 metrics 字段，不要恢复并行 metrics 数组。

每次完成较大改动后，至少运行：

```bash
cargo check -p ai-operations-assistant-desktop
npm run build
```

## 2026-06-22 服务器真实状态指标

左侧 `当前服务器` 状态卡需要显示 CPU、内存、磁盘和负载，但只能显示真实 SSH 采集结果，不能回退到 `CPU --%`、`内存 --` 这类假占位指标。状态采集逻辑放在后端模块：`remote_status.rs` 使用内置 `russh` 打开独立 SSH exec channel 读取 `/proc/stat`、`/proc/meminfo`、`df -P /` 和 `/proc/loadavg`，`backend.rs` 按服务器索引保存 `server_metrics`。UI 只读取 `DesktopBackend.server_metrics` 并绘制低对比度细指标条；未连接或采集失败时不显示假数值。刷新当前服务器不能再向终端发送 `uptime/df` 这类状态命令，避免污染真实终端输出。

## 2026-06-22 多服务器状态切换

切换左侧服务器列表时，`当前服务器` 状态卡必须跟随选中的服务器页面切换，连接状态和 CPU/内存/磁盘/负载都按同一个服务器索引读取。若切换到已连接服务器且还没有真实指标，后端应立即为该服务器触发一次 `remote_status` 采集；若切换到未连接服务器，状态卡显示未连接且不得沿用上一台服务器的状态消息或指标。

## 2026-06-22 文件管理目录树

连接后文件管理左侧 `目录` 树不能只显示当前路径层级；当后端已经拿到 `file_manager.entries` 后，必须把当前目录下真实的子目录追加到树里，点击子目录进入对应远程目录。目录树仍然不能显示假目录、假文件或提示文案；所有目录项必须来自真实 SSH 文件列表。

## 2026-06-22 当前服务器状态卡高度

左侧 `当前服务器` 状态卡连接后会显示真实 CPU/内存/磁盘/负载，因此高度必须按是否有真实指标动态调整；连接后不能继续使用未连接状态的 92px 固定高度。状态卡底部与 `操作` 区之间至少保留 8px 间隔，不能覆盖或挤压 `操作`、`隧道`、`AI 设置`、当前模型行。

## 2026-06-22 技术说明同步

`SESSION_TECH_NOTE.md` 必须和当前实现一致：文件管理当前是 Rust 原生 UI + Rust 后端 `remote_files.rs`，通过内置 `russh` SSH exec channel 获取真实目录列表和新建目录；不是 HTML/JS，也不是系统 `ssh.exe`，也还不是完整 SFTP 上传下载实现。后续回答或文档不能再写成旧 Web 前端或已完成完整 SFTP。

## 2026-06-22 文件管理改为 SFTP 协议

文件管理后端必须使用真正的 SFTP 协议实现，不能再通过 SSH exec 执行 `ls`/`mkdir` 并解析 shell 输出。当前 `crates/desktop/src/remote_files.rs` 使用内置 `russh` 建立 SSH 连接、请求 `sftp` subsystem，并使用 `russh-sftp` 的 `SftpSession::read_dir`、`canonicalize`、`create_dir` 完成列目录、路径规范化和新建目录。后续上传、下载、删除、重命名、权限编辑等文件能力也必须继续走 Rust 后端 `russh-sftp`，不要回退到 HTML/JS、系统 `ssh.exe` 或远程 shell 命令解析。

## 2026-06-22 SFTP 文件操作扩展

文件管理右侧文件表的右键 `删除` 必须走后端 `DesktopBackend.delete_remote_entry`，再通过 `remote_files::delete_path` 使用 `russh-sftp` 的 `remove_file`/`remove_dir` 执行真实 SFTP 删除，完成后刷新当前目录。重命名能力已在后端预留为 `rename_remote_entry`/`rename_path`，但当前主界面不增加显眼按钮；如果后续暴露入口，应使用统一深色弹窗/右键菜单，不要把额外操作按钮塞满文件管理顶部工具栏。

## 2026-06-22 文件目录树层级显示

文件管理左侧 `目录` 树不能把当前路径层级和当前目录子目录分成上下两块，也不能在中间加分割线造成“分层”观感。当前路径节点和真实子目录必须显示为一棵连续树：子目录用缩进表达层级关系，不能用额外分段、分割线或重复区域。

## 2026-06-22 文件管理默认根目录

文件管理连接服务器后默认必须显示远程根目录 `/`，不要默认进入 root 用户家目录 `/root`。后端刷新空路径、新建/删除/重命名的空 parent path、以及连接后首次 `refresh_files` 都应使用 `/` 作为默认路径。用户点击进入 `/root` 时才显示 `/root`。

## 2026-06-22 文件管理视觉规范

文件管理区域应按 FinalShell/传统双栏文件管理器视觉实现：左侧浅色根目录树，右侧浅色文件表格，上方显示当前路径和紧凑工具栏；右侧表头固定为 `文件名 / 大小 / 类型 / 用户/用户组 / 权限 / 修改时间`，列表行使用浅色斑马纹和悬浮高亮。左侧目录树显示远程根目录 `/` 下的真实子目录，切换到 `/bin` 等目录时左侧根目录树仍保留，右侧切换当前目录内容。图标应使用统一的绘制文件夹/文件图标或简洁字符，不要混用花哨 emoji 或乱码符号。

## 2026-06-22 文件管理样式保持

文件管理可以参考 FinalShell 的左树右表布局，但不能把项目整体 UI 改成浅色。文件管理区域必须继续使用现有 TokyoNight 深色风格、深色按钮、深色输入框和统一低饱和图标；只调整结构和交互，不破坏原来的颜色、边框、排版气质。所有 `ScrollArea` 必须设置唯一 `id_salt`，避免 egui 在界面中显示重复 ID 调试警告。

## 2026-06-22 文件管理刷新与空白修正

文件管理区切换到已连接服务器页面时必须刷新该服务器的 SFTP 根目录 `/`，不能沿用上一台服务器或空状态。左侧目录树的根目录子项优先使用 `root_entries`，如果当前路径就是 `/` 且 `root_entries` 尚未返回，则用当前 `/` 列表兜底显示真实子目录。文件表格列宽必须按可见宽度压缩，不能因为最小列宽过大导致 `权限/修改时间` 等列被裁掉。

## 2026-06-22 文件管理工具栏视觉

文件管理工具栏不能使用 `U/D/H/R/^` 这类临时字母按钮，也不要放突兀的大黑输入框。工具栏必须保持深色低对比，路径在左，右侧只放必要的小型线条图标按钮：新建目录、刷新、返回上级。图标应使用 egui painter 绘制统一线条，不要用文字凑图标。

## 2026-06-22 文件管理目录树图标

文件管理左侧目录树不要显示文件夹图标，只保留展开符号和目录名；文字向左收齐，保持简洁克制。右侧文件表格仍可显示文件/目录图标。

## 2026-06-22 文件管理工具栏细化

文件管理右上工具栏必须避免像独立按钮堆叠：不要显示字母按钮，不要大圆刷新图标，不要突兀输入框。按钮尺寸约 22x22，使用低对比线条图标；新建目录输入框应短小、弱化、融入工具栏。

## 2026-06-22 文件管理图标资源

文件管理工具栏图标风格参考 Tabler Icons：24x24 网格、约 2px 线性描边、圆角线帽、低对比颜色。当前 `folder-plus`、`refresh`、`arrow-up` 由 egui painter 按 Tabler 风格绘制，不要再用临时字母按钮或随手画的大圆/粗箭头。

## 2026-06-22 文件管理上传下载删除

文件管理工具栏必须包含上传、下载、删除、新建目录、刷新、返回上级。删除操作基于当前选中文件表格条目，调用后端 SFTP 删除；上传使用本地文件选择器选择文件后通过 Rust 后端 `remote_files::upload_file` 上传到当前远程目录；下载基于选中的远程文件，通过保存对话框选择本地路径后调用 `remote_files::download_file`。上传/下载/删除都必须走 Rust 后端 SFTP，不要做演示提示或前端假逻辑。

## 2026-06-23 文件下载交互顺序

文件管理下载按钮必须先检查是否已选中远程文件。未选中或选中目录时只能更新状态提示，不能打开本地保存对话框；只有选中真实远程文件后才弹保存对话框并执行 SFTP 下载。

## 2026-06-23 新建目录输入框交互

文件管理工具栏的新建目录输入框不能常驻显示。默认只显示新建目录图标；点击新建后才展开短输入框，并显示确认和取消线条图标。确认后调用 SFTP 新建目录，成功刷新后自动收起输入框；取消直接清空并收起。

## 2026-06-23 文件表格上级目录行

右侧文件表格在当前路径不是 `/` 时，第一行必须显示 `..` 返回上级目录项。点击或双击该行都进入父目录；根目录 `/` 下不显示该行。该行应使用与文件表格一致的深色行样式。

## 2026-06-23 新建目录输入行位置

文件管理点击新建目录后，输入框必须出现在右侧文件列表内容区的文件行下面，而不是顶部工具栏。新建行使用表格行样式，左侧显示目录图标和目录名输入框，右侧显示确认图标；按 Enter 或点击确认执行 SFTP 新建目录，Esc 取消。

## 2026-06-23 返回上级目录图标

右侧文件表格的 `..` 返回上级目录行必须使用文件夹图标，不能使用上箭头图标；它应看起来像一个普通目录项，只是名称为 `..`。

## 2026-06-23 终端中文输入渲染

终端输入必须支持中文/IME 文本。egui 的 `Event::Text` 中的 Unicode 文本应进入终端输入缓冲区；终端渲染字体要使用包含中文 fallback 的字体族，输入缓冲区光标位置按 CJK/emoji 宽字符 2 列计算，不能只按 `chars().count()` 计算。

## 2026-06-23 终端输入闪烁规则

终端输入缓冲区里的命令文本必须始终显示，不能跟随光标闪烁。只有光标 caret 可以按 blink 周期显示/隐藏；绘制输入文本和绘制光标必须分离。

## 2026-06-23 文件管理进入目录性能

进入目录不能每次都做多余刷新。后端维护 `file_cache: HashMap<String, RemoteDirectoryListing>`：普通目录点击优先命中缓存，刷新按钮走 uncached 强制刷新；上传/下载/新建/删除/重命名后清空缓存。SFTP 列目录不再额外执行 `canonicalize`，直接读取规范化后的请求路径，减少一次远程往返。长期优化方向是复用 SFTP 连接/worker，避免每次目录打开都重新 SSH 握手认证。

## 2026-06-23 SFTP 长连接 worker

文件管理进入目录必须尽量做到每次都快。列目录不再每次新建 SSH/SFTP 连接；后端为当前选中服务器启动 `remote-sftp-worker`，保持一条 SFTP 长连接，普通目录切换通过 `SftpWorkerRequest::List` 复用该连接执行 `read_dir`。切换服务器或清空文件管理时必须发送 `Shutdown` 停止旧 worker。上传/下载/新建/删除当前仍可用独立 SFTP 操作，但目录浏览路径必须走 worker。

## 2026-06-23 文件管理高度拖拽

终端和文件管理之间必须有可拖动分隔条，文件管理高度由 `App.file_panel_height` 保存。向上拖动分隔条增大文件管理区域，向下拖动减小；高度需限制在合理 min/max，避免挤没终端或文件区。

## 2026-06-23 文件大小显示

文件管理右侧表格的大小列不能显示裸字节数。普通文件大小必须格式化为 `B / KB / MB / GB / TB`，例如 `19 KB`、`3 KB`、`1.5 MB`；目录大小保持空白。

## 2026-06-23 Terminal resize propagation

When the terminal/file-manager splitter changes the terminal rectangle, the terminal must update both the local `vt100::Parser` size and the remote SSH PTY size. `TerminalPanel` sends `SshInput::Resize { cols, rows }` after recalculating rows/cols, and `terminal::ssh` forwards it with `channel.window_change(cols, rows, 0, 0)`. Do not regress to only resizing the local parser; remote shells and full-screen terminal programs must receive the PTY resize so the terminal content moves/reflows when the file manager is dragged taller.

## 2026-06-23 Terminal splitter uses allocated bounds

The terminal renderer must calculate width/height from `ui.max_rect()` inside its allocated terminal area, not from `ui.available_width()` / `ui.available_height()`. The splitter must work both directions: dragging up shrinks the terminal and moves it up, dragging down expands the terminal and moves it down. Keep remote PTY resize propagation enabled for every rows/cols change.

## 2026-06-23 Terminal bottom anchoring on resize

Terminal content is not cleared when the file manager is dragged down. If increasing terminal height adds empty rows below the active output/cursor, the renderer must visually offset the terminal screen downward so the active content remains bottom-aligned. Keep the `vt100` buffer intact; this is a paint-origin adjustment only.

## 2026-06-23 Terminal resize must preserve visible history

Do not bottom-anchor terminal painting with artificial vertical offsets; that makes the top of the terminal look cleared after dragging the file manager up and down. On terminal rows/cols changes, rebuild the local `vt100::Parser` at the new size and replay `TerminalPanel.output_buffer`, then send `SshInput::Resize` to the remote PTY. This keeps visible login/history text available after resizing while still notifying the remote shell.

## 2026-06-23 Splitter double-click reset

The terminal/file-manager splitter supports double-click reset. The default file manager height is `DEFAULT_FILE_PANEL_HEIGHT` (`230.0`), and double-clicking the splitter restores `App.file_panel_height` to that value clamped to the current min/max bounds.

## 2026-06-23 SFTP transfer progress in title bar

Upload/download must show a compact progress bar in the top title-bar area beside the window controls, not inside the file table. SFTP upload/download now emits `FileTransferEvent::Progress` from chunked copy loops; `DesktopBackend.transfer_progress` tracks direction, file name, transferred bytes, total bytes, completion/failure, and hides shortly after finish. Keep file transfer logic in backend/SFTP modules; UI only paints the current progress state.

## 2026-06-23 Source encoding cleanup

`backend.rs`, `remote_files.rs`, and touched `main.rs` must remain valid UTF-8. Several old mojibake Chinese strings had invalid quote boundaries after edits; replace broken display/status text with short ASCII labels instead of preserving corrupted strings. Do not reintroduce invalid encoded literals.

## 2026-06-23 Sidebar status/action spacing

The current-server status card must not overlap the bottom action area. When real metrics are visible, reserve at least 184px for the status card and keep a 12px gap before the action area. Do not let CPU/memory/disk/load rows draw into the `Actions`/`Tunnel` section.

## 2026-06-23 UI 中文文案和编码规则

可见 UI 文案必须保持中文，包括标题栏、侧边栏、文件管理、状态栏、AI 设置、服务器表单、隧道弹窗、命令确认弹窗和后端 `status_message`。Rust 标识符继续使用英文，中文只放在字符串字面量里。以后修复乱码时禁止做大范围全局替换，必须按函数块或明确字符串逐处修复，避免把 `connected`、`close_popup`、`ViewportCommand` 等标识符替换坏。

本次已将 `crates/desktop/src/main.rs` 中被破坏的标题栏、侧边栏、文件管理、状态栏、弹窗文案恢复为中文，并补回 `App::new`。`crates/desktop/src/backend.rs` 的常见用户可见状态消息也改为中文。继续保持源码为有效 UTF-8，发现 mojibake 时优先替换为明确中文短句。

## 2026-06-23 窗口控制按钮样式

标题栏最小化、最大化、关闭按钮必须使用 egui painter 自绘细线图标，不能直接显示 '-'、'[]'、'x' 这类文本字符作为最终视觉。最大化按钮画 10x10 方框，最小化画水平线，关闭画交叉线；这样避免字体/编码导致按钮变形，保持原生深色细线风格。

## 2026-06-23 标题栏按钮低对比规则

窗口控制按钮不能太突兀。默认状态使用低对比灰色细线，小图标尺寸：最小化约 9.6px、最大化约 8.8px、关闭约 9.2px，按钮点击区域保持约 36x30。关闭按钮默认也不要红色，只有鼠标悬浮时才变为柔和红色。

## 2026-06-23 侧边栏字母占位图标

侧边栏服务器列表不能显示无语义的字母占位图标，例如服务器列表标题和服务器行前面的 `S`、当前服务器右侧的 `R`。标题直接显示中文文字；服务器行直接显示服务器名和账号地址；刷新必须使用自绘细线刷新图标，不能显示字母。

## 2026-06-23 侧边栏字母占位图标

侧边栏服务器列表不能显示无语义的字母占位图标，例如服务器列表标题和服务器行前面的 S、当前服务器右侧的 R。标题直接显示中文文字；服务器行直接显示服务器名和账号地址；刷新必须使用自绘细线刷新图标，不能显示字母。

## 2026-06-23 服务器行操作图标

服务器列表行右侧的编辑、删除、连接操作不能显示 e、x、> 这类字母/字符占位。必须用 egui painter 自绘低对比细线图标：编辑为铅笔，删除为叉号，连接为右向箭头；保持无背景无边框，只在鼠标悬浮时提亮。

## 2026-06-23 侧边栏操作区状态样式

侧边栏操作区不能显示 T、A、on、off 这类工程占位文案。隧道和 AI 设置行左侧使用低对比状态小圆点，标题直接显示中文；右侧状态显示 已启用 或 未启用。保持无背景无边框，悬浮时只轻微提亮。

## 2026-06-23 终端会话加号

终端上方会话标签栏需要有低对比 `+` 按钮用于新建会话。点击后必须为当前选中的服务器创建一个新的真实 `TerminalPanel` 会话并切换过去，而不是只画一个占位按钮。每台服务器维护自己的会话列表和当前会话索引，切换服务器时保留各自会话状态。新建会话默认未连接，用户可用服务器行连接按钮连接当前会话。

补充：点击 `+` 新建会话后要自动使用当前选中服务器的 SSH 配置发起连接，并刷新服务器状态与根目录文件管理；不要让用户再点一次连接。

补充：每个终端会话标签都要能删除。删除会话时必须先断开并清空该会话的 SSH/终端状态，再移除标签；如果删除的是当前会话，切到相邻会话；最后一个会话被删时保留一个空的未连接会话。

连接性能规则：点击连接或新建会话时，不能同时立即启动终端 SSH、服务器状态 SSH、SFTP 根目录三条握手。必须先启动终端 SSH，让终端连接成功事件优先返回；收到连接成功事件后，再异步刷新服务器状态和文件管理。

新建会话规则：只有当前选中服务器的当前会话已经连接成功后，`+` 才能新建并自动连接下一会话。当前会话未连接或正在连接时，点击 `+` 不创建新会话，只提示先连接当前会话。

终端复制规则：终端是自绘界面，但必须支持鼠标拖拽选择文本并高亮选区。`Ctrl+Shift+C` 复制选中文本；没有选区时复制当前可见终端内容。普通 `Ctrl+C` 仍发送远程中断，不用于复制。

补充：终端复制快捷键不要只依赖 `consume_key(CTRL+SHIFT, C)`，需要直接识别 `egui::Event::Key { key: C, modifiers.ctrl && modifiers.shift }` 和 `egui::Event::Copy`。复制触发后必须跳过普通输入处理，避免落入 `Ctrl+C` 远程中断逻辑。

终端输入规则：按 Enter 提交命令后必须立刻结束本帧输入处理，不能继续处理同一帧的其它输入事件，避免远程收到额外空回车导致命令执行后多出现一行提示符。

终端中文输入规则：终端是自绘输入控件，获得焦点时必须设置 `PlatformOutput.ime`，把 IME 候选框定位到终端光标位置，并处理 `egui::Event::Ime(ImeEvent::Commit(text))` 写入输入缓冲；只处理 Commit，不把 Preedit 当作正式输入，避免候选文字重复。

服务器列表交互规则：左侧服务器行必须单击就切换页面，不能需要双击。服务器行的信息区域负责切换，右侧连接/删除/编辑按钮只处理各自动作，避免整行点击响应和按钮响应叠在一起导致第一次点击被焦点或子控件吃掉。

补充：服务器行除右侧连接/删除/编辑按钮区以外，整块背景都必须可单击切换，包括服务器名、地址和空白区域；不能只让文字区域可点。

补充：左侧下方“当前服务器”信息卡也要整块可点击，用于回到/聚焦当前服务器页面；右上角刷新按钮仍只执行刷新，不能和卡片点击互相抢事件。

## 2026-06-24 ServerWorkspace 文件管理归属

每台服务器页面的文件管理状态必须归属 `ServerWorkspace.files`，不要再把 `file_manager`、目录缓存、SFTP worker、目录请求 receiver、传输 receiver 或传输进度放回 `DesktopBackend` 全局字段。`DesktopBackend` 可以保留 `refresh_files`、`open_remote_directory`、`upload_local_file`、`download_selected_remote_file` 等编排方法，但这些方法必须委托到当前选中服务器的 `FileWorkspace`。切换服务器只切换当前页面，不能清理其它服务器的文件管理路径、缓存、SFTP worker 或传输进度；删除服务器时才关闭并清理对应工作区。

会话生命周期也必须通过 `DesktopBackend` 动作方法编排。UI 可以渲染当前终端组件，但连接服务器、新建并自动连接会话、关闭会话、选择会话、轮询终端连接事件都应调用后端方法，不要在 `main.rs` 中直接 `workspaces.get_mut(...).sessions` 后修改业务状态。

`ServerWorkspace` 的核心不变量已有单元测试覆盖：删除最后一个会话必须留下一个空的未连接会话，删除选中会话后选中索引必须仍有效，非法会话选择必须被忽略，清理文件工作区不能影响终端会话。后续修改会话或文件工作区时至少运行 `cargo test -p ai-operations-assistant-desktop workspace::tests`。

终端发送命令给远端交互式 PTY 时只能使用单个回车 `\r`，不要发送 `\r\n`。远端 shell 会把 `\r\n` 当成两次 Enter，导致执行命令后多出现一个空命令提示符，例如两个 `root@...#`。该行为由 `terminal::widget::tests::send_command_sends_single_pty_enter` 覆盖。

终端选中文本后，右键菜单必须提供 `解释` 操作。点击后使用已配置的 AI 对当前选中文本做中文解释，并在居中深色弹窗中展示结果；不生成命令、不执行命令。未配置 AI/API Key 时直接弹窗报错，不能显示假解释或把选中文本当本地命令执行。
AI 解释弹窗只显示解释正文，不要显示 `建议`/`recovery` 区块；后续操作建议由用户用中文在终端输入请求触发命令生成，不在解释弹窗里展示。
AI 解释必须简短克制：正常终端信息只用 1-2 句说明含义，不要输出 Markdown、表格、标题、长报告或命令块。只有选中文本明确包含错误、失败、异常、风险时，才允许额外显示一行 `建议：...`；没有错误时不要建议。

AI Provider 解析 OpenAI 兼容响应时不能只读取 `choices[0].message.content` 字符串。必须兼容字符串 content、数组 content、`reasoning_content`，以及流式 delta 中的同类字段，避免兼容服务返回合法内容时误报 `Parse error: No content in response`。

AI 中文命令建议仍必须最终得到 JSON 对象 `{ "command": "...", "explanation": "..." }` 才能进入命令确认弹窗。解析器需要兼容模型把 JSON 包在 Markdown 代码块里，或在前后加少量说明文字的情况；但如果完全没有 JSON，只能弹中文错误提示并要求重试，不能从自然语言里猜命令执行。
命令建议首次返回非 JSON 时，`ai-engine` 应自动用低温度重试一次，并把上次无效响应作为上下文要求模型修正为纯 JSON；两次都失败才提示用户换个更明确的中文描述。

命令确认弹窗必须保持紧凑，不要做成大面积空白卡片。当前目标尺寸约 `500x330`，内容宽约 `468px`，标题字号约 `16px`，说明/风险/命令输入之间使用短间距；除非用户明确要求，不要回退到 `620x430` 的大弹窗。

文件管理表格右键菜单必须使用深色低对比风格，不能出现默认白色菜单。右键菜单至少包含 `重命名` 和 `删除`；重命名使用表格行内输入框，Enter 或确认图标提交，Esc 取消，最终调用后端 SFTP rename，不要只做 UI 假改名。
