# `agere` 独立通用 TUI 组件重构方案

> 本文档为 `agere` 仓库的完整重构蓝图，结合当前代码库实测耦合数据与已确认的产品/架构决策制定。

---

## 1. 重构目标与已确认决策

### 1.1 已确认的 4 项核心决策

| 决策项 | 结论 | 架构含义 |
|---|---|---|
| **1. Crate 粒度** | **5-Crate 精简分层** | 收敛为 `agere-protocol`、`agere-client`、`agere-tui-core`、`agere-tui-ui`、`agere-tui`（bin），在可嵌入复用与开发复杂度之间取最优平衡 |
| **2. 远程多用户共享** | **纳入支持** | 同时支持 `private`（stdio）、`local`（Unix socket / named pipe）与 `remote`（`wss://` / `tcp+tls://`），涵盖 `atpHello` v1 认证、Bearer/OAuth 2.1、单持有者写入权、只读观察、`/takeover` 接管、断线停泊与 ACL |
| **3. 与 `agere` 兼容策略** | **主仓不保留；另建独立适配项目** | `agere` 主仓彻底走纯净通用 ATP 协议，不留任何 `agere-compat` 兼容层；另建独立项目 `agere-bridge`，后续用于桥接真实 `agere` `agere-app-server` 进行端到端测试 |
| **4. 外围特性去留** | **保留 `voice`（可选 feature）与 `headless`** | `voice`（vendored `miniaudio`）作为 `agere-tui-ui` / `agere-tui` 的可选 Cargo feature；`headless`（`-p` / `--output`）保留在 `agere-tui` 二进制中 |

### 1.2 核心架构原则
1. **单向纯函数数据流**：`UiEvent / ServerEvent -> Action -> reduce(&mut Store) -> Vec<Effect>`，Reducer 无 I/O、无终端库依赖、不直接解析原始 JSON。
2. **瘦客户端边界（Thin Client）**：会话持久化、模型推理、工具执行、凭证存储、遥测上报、版本更新均归 Agent 服务端；TUI 仅持有表现层状态与本地交互态（主题、快捷键、Vim、光标、选区）。
3. **核心强类型 + 长尾声明式原语**：对话/回合/审批/队列/历史走强类型核心协议；MCP、Skills、Plugins、Hooks、Loops、配置表单等长尾能力统一收敛为 `Command` / `Catalog` / `Form` / `Panel` / `Notice`。
4. **能力协商，渐进点亮**：服务端在 `initialize` 声明支持的能力表，未声明的能力自动隐藏对应入口与命令。
5. **白标与零厂商硬编码**：TUI 不包含任何 `AGERE_*`、特定厂商 URL/配色、`sentry` 或直连业务 HTTP（`reqwest`）。

---

## 2. 现状基线与实测耦合数据

基于当前仓库源码统计（`agere-client` + `agere-tui` 共 898 个 `.rs` 文件、137,349 行代码）：

| 维度 | 实测数据 | 关键问题与位置 |
|---|---|---|
| **Crate 规模失衡** | `agere-client`：75 文件 / 8,610 行<br>`agere-tui`：823 文件 / 128,739 行 | `agere-tui` 承担了状态机、Ratatui 渲染、终端平台层、语音、业务向导、CLI 全部职责，无法作为 Rust 库复用 |
| **超大文件集中** | 共 **58 个**文件超过 300 行（违背单文件 <= 300 行规范） | `app.rs`（1,460 行）、`event_handler.rs`（1,196 行）、`protocol/types.rs`（1,041 行）、`transcript.rs`（1,028 行）、`input.rs`（881 行）、`cli.rs`（718 行） |
| **核心状态绑定 UI** | `agere-tui` 中 240 个文件引用 `ratatui`、104 个引用 `crossterm`；`agere-client` 中也有 1 个文件引用 `ratatui` | [app.rs](crates/agere-tui/src/app.rs) 直接持有 `ratatui::layout::{Position, Rect}`、`Frame`、`ui::banner::Banner`、`ui::loading::LoadingAnim` |
| **新传输层是孤岛** | [channel.rs](crates/agere-client/src/transport/channel.rs) 定义了 `Transport`、`InProcTransport`、`LocalConnectTransport` | 目前仅自身单测调用，尚未接入 `Client` / `MuxClient` / CLI 主链路，运行时仍走 `process.rs` 的 `agere-app-server` 子进程逻辑 |
| **厂商代码与直连残留** | 115 个 `agere-tui` 文件 + 11 个 `agere-client` 文件含 `AGERE_` / Agere 引用；60+ 份 `whats_new/*.md` | 环境变量 `AGERE_*`、默认启动 `uv` / `agere-app-server`、`setup/` 登录向导、`update_notifier/` HTTP 检查均硬编码在客户端 |
| **非 TUI 依赖残留** | 9 个文件依赖 `sentry`；5 个文件直接调用 `reqwest` | `sentry`：`event_handler.rs`、`main.rs`、`update_flow.rs`、`setup/exit.rs`、`observability/{logging,mod,sentry}.rs`、`shared_server/spawn.rs`、`startup/failure.rs`<br>`reqwest`：`tts.rs`、`update_notifier/gateway.rs`、`utils/system_proxy.rs`、`utils/tls.rs`、`setup/auth/sign_in_gateway.rs` |
| **边界与构建缺陷** | 2 处即时可确认缺陷 | [child_env.rs](crates/agere-client/src/child_env.rs) 混入了 `CLI_SENTRY_DSN` / `AGERE_CRASH_REPORT_DSN`；[build.rs](crates/agere-tui/build.rs) 第 58 行 `rerun-if-changed=vendor/miniaudio/miniaudio.h` 缺少 `../../` 前缀且静态库名为 `agere_miniaudio` |

---

## 3. 5-Crate 目标架构与依赖红线

### 3.1 依赖拓扑

```mermaid
flowchart TB
  bin["agere-tui (bin): CLI / agents.toml / headless / replay / mock-server"]
  ui["agere-tui-ui (lib): Widgets / Theme / Term Platform / Optional Voice"]
  core["agere-tui-core (lib): Store / Action / Reducer / Effect / Transcript / Composer"]
  client["agere-client (lib): Transport / MuxClient / Callback / Resync / Shared / Remote Auth"]
  proto["agere-protocol (lib): ATP Wire Types / Capabilities / Branding / Declarative UI"]

  bin --> ui
  bin --> core
  bin --> client
  ui --> core
  core --> client
  client --> proto
```

### 3.2 各 Crate 职责、Features 与 CI 依赖门禁

所有层级约束由 [scripts/check_crate_deps.py](scripts/check_crate_deps.py) 通过 `cargo tree -e normal` 在每次构建与测试前强制检查：

| Crate | 核心职责 | Cargo Features | 严格禁止的传递依赖 |
|---|---|---|---|
| **`agere-protocol`** | 纯 serde 线协议类型、能力协商结构（`Capabilities`）、白标品牌（`Branding`）、声明式原语（`Command`/`Catalog`/`Form`/`Panel`/`Notice`）、错误码、`atpHello` v1 握手类型 | `default = []`<br>`schema = ["dep:schemars"]` | `tokio`、`ratatui`、`crossterm`、`reqwest`、`sentry`、`tokio-tungstenite` |
| **`agere-client`** | `Transport` trait 与实现（`stdio`、`unix`/`pipe`、`tcp` loopback、`inproc`、`replay`、`tcp+tls`、`wss`）、JSON-RPC 多路复用（`MuxClient`）、回调路由、断线 `resync`、本机共享会合/选主、远程 OAuth 2.1 / Bearer 认证与 token 存储接口 | `default = ["local"]`<br>`local = ["dep:tokio", ...]`<br>`remote-tls`（rustls）<br>`remote-ws`（tokio-tungstenite）<br>`remote-auth`（OAuth 2.1 仅在此启用 `reqwest`） | `ratatui`、`crossterm`、`sentry`（默认与 `local` 模式下也禁止 `reqwest` / `tokio-tungstenite`） |
| **`agere-tui-core`** | 纯应用状态机：`Store`、`Action -> reduce -> Vec<Effect>`、`geom` 布局几何、虚拟 Transcript 文档模型、Composer/Vim/历史/补全、选区状态与坐标计算、命令注册表、焦点管理、时钟抽象（`clock`） | `default = []` | `ratatui`、`crossterm`、`reqwest`、`sentry`、`tokio-tungstenite` |
| **`agere-tui-ui`** | Ratatui 组件与 `Renderer`（Transcript/Composer/Diff/Markdown/Approval/Catalog/Form/Panel/Notice）、白标主题系统、终端平台层（raw mode、tmux、剪贴板、OSC8 超链接、内联图片、外部编辑器、作业控制）、语音模块 | `default = ["voice"]`<br>`voice`（编译 vendored `miniaudio`） | `sentry`、`reqwest`、`tokio-tungstenite` |
| **`agere-tui`** | `agere-tui` 与 `agere-tui-replay` 二进制入口、CLI 解析、`~/.config/agere/agents.toml` 注册表、`Effect` 执行器（连接 `agere-client` 与 `agere-tui-ui`）、无头模式（`-p` / `--output`）、内置 `--mock-server` | `default = ["voice", "remote"]`<br>`voice = ["agere-tui-ui/voice"]`<br>`remote = ["agere-client/remote-tls", "agere-client/remote-ws", "agere-client/remote-auth"]` | `sentry`、业务直连 `reqwest` |

> [!IMPORTANT]
> 即使支持远程多用户共享，也**严禁**让 `reqwest` 或 `tokio-tungstenite` 渗入 `agere-protocol`、`agere-tui-core` 或 `agere-tui-ui`。网络传输与 OAuth 协议交换完全封装在 `agere-client` 的 `remote-*` feature 边界之内。

---

## 4. 核心子系统重构设计

### 4.1 统一传输层（`agere-client`）
1. **将 `Transport` 接通主链路**：
   - 以 [channel.rs](crates/agere-client/src/transport/channel.rs) 的 `Transport` trait 为唯一字节行/帧抽象，收拢所有传输实现：
     - `StdioTransport`：封装子进程生命周期（`ChildHandle`、优雅停机、Windows Job Object、stderr 收集进 `/debug`）。
     - `LocalConnectTransport`：连接 `unix:///...sock`、Windows named pipe `pipe://./name` 或 `tcp://127.0.0.1:PORT`（明文 TCP 强制仅允许 loopback + `AGERE_CONNECT_TOKEN`）。
     - `InProcTransport`：内存双工通道，供 Rust Agent 宿主直接嵌入。
     - `ReplayTransport`：读取 `.atp.jsonl` 录制文件并冻结 `clock`，统一服务回放与 E2E。
     - `TlsTransport` / `WsTransport`：远程加密通道（`tcp+tls://` 与 `wss://` 子协议 `atp.v1`）。
2. **解耦 `Client` 与进程管理**：
   - `Client::from_transport(Box<dyn Transport>)` 只负责 JSON-RPC 请求关联、ID 分配、帧上限检查（默认 8 MiB `MAX_FRAME_BYTES`）、通知派发与 `$/cancelRequest` / `$/ping`。
3. **Agent 注册表与环境变量**：
   - 新增 `~/.config/agere/agents.toml` 定义默认 Agent 与多 Agent 配置（`command` / `connect` / `shared` / `auth`）。
   - 全局环境变量统一使用 `AGERE_*`（`AGERE_CONFIG_DIR`、`AGERE_AGENT`、`AGERE_CONNECT_TOKEN`、`AGERE_CWD`、`AGERE_LOG`），彻底移除 `UV_PYTHON_REQUEST`、`DEFAULT_APP_SERVER_ARGS` 与 Python 探测。

### 4.2 协议设计（`agere-protocol`）
将原 `crates/agere-client/src/protocol/` 下 30 余个 Agere 专属 `proto_*.rs` 收敛为清晰的两层 ATP 协议：

1. **核心强类型能力（Core Protocol）**
   - **连接与握手**：`initialize`（下发 `serverInfo`、`branding`、`capabilities`、`sharing`、`limits`）、`initialized`、`$/cancelRequest`、`$/progress`、`$/ping` / `$/pong`。
   - **会话与回合**：`session/{start,list,read,resume,fork,rename,archive,delete,stop}`、`turn/{start,enqueue,interrupt,steer}`、`queue/{edit/start,edit/save,edit/cancel,remove,resume}`、`history/{clear,compact,rewind}`。
   - **服务端回调（Server -> Client）**：统一 `callback/request`（负载类型：`approval`、`question`、`confirm`、`input`、`form`、`open_url`），取代分散的审批/提问专有方法。
   - **工作区与辅助**：`shell/execute`（`!` 命令）、`workspace/{trust,worktree}`、`models/list`、`agents/list`、`completion/query`、`diagnostics/logs/read`、`resource/read`（大对象分块读取）。
2. **声明式通用 UI 原语（Declarative UI Primitives）**
   - **`Command`**：服务端动态注册斜杠命令与参数补全，通过 `command/execute` 执行；客户端仅保留内置界面命令（`/help`、`/theme`、`/vim`、`/copy`、`/keybindings`、`/debug`、`/quit`、`/clear`、`/resume`、`/model`、`/sessions`、`/takeover`、`/share`）。
   - **`Catalog`**：统一的可搜索条目浏览器（分组、状态 badge、Markdown/KV 详情、确认弹窗与动作按钮），替代 9 个 Agere 专用业务模块。
   - **`Form`**：基于 JSON Schema 子集 + `uiSchema`（`secret`、`multiline`、`help`、`order`）的通用表单渲染器，统一覆盖设置编辑、代理设置、Onboarding 与回调表单。
   - **`Panel` & `Notice`**：状态栏/侧栏/输入框上方槽位（文本、Markdown、Gauge、列表）与带 TTL/动作的通知条。

### 4.3 远程多用户共享设计（Local + Remote Sharing）
本机共享与远程多用户共享复用同一套状态模型与权限语义：

1. **三种拓扑模式**
   - **`private`**：单 TUI 对应单子进程（`stdio`），默认用于本地独立运行、无头模式与回放。
   - **`local`**：同用户多终端共享本机服务（`unix://` / `pipe://`），使用跨平台会合键（`agentId + uid/sid + realpath(home) + build + machineId + bootId`）发现并选主，校验对端进程 UID/SID。
   - **`remote`**：多用户 / 跨机器共享远程 Agent，强制使用 `wss://`（推荐，穿透代理）或 `tcp+tls://`（mTLS / Bearer）；严禁明文非本机连接。
2. **连接握手与认证（`atpHello` v1 + OAuth 2.1）**
   - 除 `stdio` 和 `inproc` 外，连接建立后先交换 `atpHello` v1（`intent: connect | status | stop`、`agentId`、`auth`、`resume.holdToken`）。
   - 远程认证封装在 `agere-client`（`remote-auth` feature）：支持 Bearer Token、OAuth 2.1 Device Code 与 PKCE + 回环回调；Token 优先写入系统 keyring，客户端本地配置不存明文业务密钥。
3. **会话写入权、观察与 ACL**
   - **单写入者模型**：同一会话同一时刻只允许一个通道作为持有者（`holder`）发送写操作（`turn/*`、`queue/*`、`history/*`、审批响应）。
   - **只读观察与接管**：其他终端以 `observe` 身份实时订阅同一会话事件流（基于有序 `seq` + 去重 + 跳号 `session/read` 重同步）；输入区提示只读状态，可通过 `/takeover` 发起接管，原持有者自动降级为观察者。
   - **断线停泊（Park）与恢复**：持有者意外断线后会话进入停泊态（`session_parked`）继续执行后台任务，支持凭 `holdToken` 恢复持有权或由有权限用户接管。
   - **错误码与客户端行为**：精确处理 `forbidden {reason: not_holder | acl, holder?}`（切只读并提示 `/takeover`）、`auth_required`（触发认证回调）、`rate_limited {retryAfterMs}`（倒计时）。
4. **安全边界**
   - 远程连接默认限制 `clientTools`（本地读写、终端、剪贴板、浏览器），仅在显式配置/授权时开启；所有写操作与接管事件由服务端记录主体标识（`principal`）。

### 4.4 状态与渲染解耦（`agere-tui-core` vs `agere-tui-ui`）
彻底打破当前 `app.rs` 与 `ui/` 的双向引用：

1. **纯几何与布局类型**：在 `agere-tui-core::geom` 定义 `Size`、`Point`、`Rect`、`Margin`，消除核心状态机和 `selection/` 对 `ratatui::layout::{Rect, Position}` 的依赖（在 `agere-tui-ui` 中实现 `From` 转换）。
2. **拆解巨石 `App`（1,460 行）为模块化 `Store`**：
   - `RuntimeState`（连接状态、能力表、Branding、共享角色 `Holder/Observer`、焦点栈）
   - `SessionState`（会话元信息、Turn 状态、Queue、Subagents）
   - `TranscriptStore`（虚拟文档条目、滚动偏移、搜索、展开/折叠状态）
   - `ComposerStore`（输入缓冲、Vim 状态、历史、折叠粘贴、补全状态）
   - `OverlayStack`（回调弹窗、Catalog、Form、Picker 栈）
   - `SelectionStore`（纯逻辑坐标、选区粒度、缓存选区文本，不接触 Ratatui `Buffer`/`Frame`）
   - `NoticeQueue`（有界通知队列）
3. **拆解 `event_handler.rs`（1,196 行）**：按领域拆分为 `reducer/{session,composer,overlay,callback,mouse,navigation,system}.rs`，严格保证每个文件不超过 300 行。
4. **渲染状态下沉至 `agere-tui-ui::Renderer`**：
   - `TranscriptCache`、高亮行缓存、`Banner`、`LoadingAnim` 全部迁入 `agere-tui-ui::Renderer`。
   - 每帧调用 `let hit_map = renderer.render(frame, &store)`，将可点击/可滚动区域的 `HitMap` 回传给 `Store` 供鼠标与选区事件消费。

### 4.5 垂直业务瘦身与可选特性
1. **合并与删除 Agere 专属模块**（统一迁入 `Catalog` / `Form` / `Panel` / `Notice`）：
   - 删除：`skills_browser/`（3.2k 行）、`storage_panel/`（2.4k 行）、`update_notifier/`（2.3k 行）、`mcp/` & `mcp_command` & `mcp_oauth`（1.7k+ 行）、`hooks/`（1.2k 行）、`loops/`、`plugins/`、`trust_folders/`、`artifacts_modal/`、`connector_auth/`、`setup/wizard/`（7.0k 行中的厂商向导）、`oidc_migration.rs`、`provider_key.rs`、`whats_new/`（60+ 份文件）、`observability/sentry.rs`。
2. **`voice` 可选 feature**：
   - 保留在 `agere-tui-ui` 的 `#[cfg(feature = "voice")]` 下（修复 `build.rs` 第 58 行 `../../vendor/miniaudio/miniaudio.h` 路径，并将编译出的静态库改名为 `agere_miniaudio`）。
   - 移除 `tts.rs` 中直接调用 `reqwest` 的厂商 TTS 请求，改为通过协议 `voice/transcribe`、`voice/speak` 由服务端提供语音识别与合成能力，或由本地音频设备模块采集/播放 PCM 帧。
3. **`headless` 与 `replay`**：
   - 保留 `-p` / `--prompt-file` / `--output text|json|jsonl` 无头模式与 `agere-tui-replay` 回放工具；录制格式升级为脱敏后的 `.atp.jsonl`。

---

## 5. 独立适配项目设计：`agere-bridge`

为了保证 `agere` 主仓的纯洁性（零兼容包袱），同时能够随时连接 `~/workspace/agere` 的真实 `agere-app-server` 验证 TUI 渲染、长会话性能与交互体验，单独建立一个独立的适配仓库/项目 **`agere-bridge`**。

### 5.1 架构拓扑

```mermaid
flowchart LR
  tui["agere-tui (纯净 ATP 客户端)"] -- "ATP (stdio / unix socket)" --> bridge["agere-bridge (独立适配进程)"]
  bridge -- "Agere JSON-RPC (stdio)" --> agere["agere-app-server (agere)"]
```

### 5.2 核心适配职责
1. **协议启动与能力翻译**：
   - 响应 `agere-tui` 的 `initialize`，注入 Agere 的 `Branding`（名称、Banner、主题 accent 色）和 `Capabilities` 声明。
   - 向上游 `agere-app-server` 执行原有的 `initialize` 与 `workspace/trust/status` 初始化流程。
2. **核心流程双向映射**：
   - 将 ATP 的 `session/*`、`turn/*`、`queue/*`、`history/*` 翻译为 `agere-app-server` 对应的 JSON-RPC 方法与事件流。
   - 将 `agere-app-server` 的工具审批、提问、OAuth 登录回调转换为 ATP 标准的 `callback/request`（`approval` / `question` / `open_url` / `form`）。
3. **长尾能力声明式映射**：
   - 把 `agere-app-server` 的 `mcp_catalog/*`、`connector_catalog/*`、`hooks/*`、`loops/*`、`config/fields/read` 实时翻译为 ATP 的通用 `Catalog` 和 `Form` 数据结构，使纯净版 `agere-tui` 无需任何 Agere 专属代码即可完整操作这些面板，同时充当 ATP 声明式原语的真实测试桩。

---

## 6. 7 阶段实施路线图与验收门禁

每个阶段都是独立可合并、可编译、可验证的增量：

| 阶段 | 核心交付 | 验收门禁 |
|---|---|---|
| **Phase 0：基线与卫生清理** | 1. 修复 `build.rs` `miniaudio.h` 相对路径与库名<br>2. 将 `CLI_SENTRY_DSN` / `AGERE_CRASH_REPORT_DSN` 移出 `agere-client/src/child_env.rs`<br>3. 同步更新 `AGENTS.md` 中的 crate 描述与本方案对齐<br>4. 在 CI 脚本补齐文件行数（<= 300 行）与禁词扫描基础检查 | `make check_deps`、`make lint`、`make test QUIET=1` 全绿 |
| **Phase 1：打通通用传输与接入** | 1. 将 `channel::Transport` 接入 `Client` / `MuxClient` 主链路，剥离 `process.rs` 对子进程的强绑定<br>2. 实现 `agents.toml` 注册表、`agere-tui -- <cmd>`、`--connect unix://...`<br>3. 内置极简 `--mock-server`（支持对话、流式、中断、审批） | 用 `--mock-server` 与最小外部脚本跑通完整交互；原有 120 组 Golden 全绿 |
| **Phase 2：彻底去厂商化（Zero Agere）** | 1. 清除全部 126 处 `AGERE_*`/Agere 引用，统一改为 `AGERE_*` 与中性白标默认主题<br>2. 移除 `sentry` 依赖、`whats_new/`、TUI 内 `reqwest` 直连、Agere `setup/` 与 `update_notifier/`<br>3. 集中更新中性品牌后的 Golden 快照 | `rg` 扫描 `AGERE_` / `Agere` 为 0；`cargo tree` 不含 `sentry`、业务 `reqwest`；全量测试绿 |
| **Phase 3：抽离 `agere-protocol` 与协议泛化** | 1. 拆出零 `tokio` 的 `agere-protocol` crate<br>2. 引入 `Capabilities` 能力协商与统一 `callback/request`<br>3. 将本机 `shared_server` 泛化为 `agentId` 参数化实现并收拢进 `agere-client` | `agere-protocol` 零异步运行时依赖；`shared_server` 与 `isolated` 测试全绿 |
| **Phase 4：声明式原语与业务瘦身** | 1. 在协议与 UI 层实现通用 `Command`、`Catalog`、`Form`、`Panel`、`Notice`<br>2. 将 9 个 Agere 专用业务模块迁出并删除专用实现 | 代码量净减 >15,000 行；原语单元测试 + 新 E2E 场景通过 |
| **Phase 5：拆离 `agere-tui-core` 与 `agere-tui-ui`** | 1. 引入 `geom`，拆分 `app.rs` 与 `event_handler.rs`（全部 <= 300 行）<br>2. 渲染缓存下沉至 `agere-tui-ui::Renderer`，完成 5-Crate 物理拆分<br>3. 保留 `--no-default-features` 无 `voice` 编译路径，新增 `InProcTransport` 嵌入式示例 | 5-Crate `check_crate_deps.py` 门禁通过；`agere-tui-core` 零 `ratatui`/`crossterm`；首帧 <= 50ms，10w entry 滚动 p99 <= 16ms |
| **Phase 6：远程多用户共享与 `agere-bridge` 联调** | 1. 在 `agere-client` 实现 `tcp+tls://`、`wss://`（`atp.v1`）、`atpHello` v1 与 OAuth 2.1 / Bearer 认证<br>2. 打通服务端驱动的 `observe` / `/takeover` / `park` / ACL / `seq` 重同步与客户端只读提示<br>3. 在独立项目中完成 `agere-bridge` 并连接 `agere` 实测回归 | 远程共享 E2E 与重同步测试全绿；`agere-tui` 通过 `agere-bridge` 成功驱动真实 `agere-app-server` 完成对话、审批、Diff 与 Catalog 操作 |

---

## 7. 风险控制与门禁规范

1. **Golden 快照分阶段演进**：
   - Phase 0~1 不改可见文本与布局，现有 120 组 Golden 直接作为行为回归防线。
   - Phase 2 品牌中性化后做一次集中 Golden 审查更新。
   - Phase 4 撤除 Agere 专用面板时，先建立对应通用 `Catalog`/`Form` E2E 场景再删除旧场景。
2. **严格增量验证**：
   - 每个 Phase 合并前必须通过：`python3 scripts/check_crate_deps.py`、`make fmt`、`make lint`、`make test QUIET=1`。
3. **远程多用户共享安全清单**：
   - 强制校验非 loopback 地址必须走 TLS/WSS；认证 Token 不进调试日志与 `.atp.jsonl` 录制文件（录制器自动脱敏）；远程会话默认关闭未声明的客户端本地工具权限。
4. **许可证合规核验**：
   - 发布前确认 [NOTICE](NOTICE) 所述 Apache-2.0 -> MIT 书面授权文档已归档留存，并与 `cargo deny` 许可检查保持一致。
