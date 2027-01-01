# 架构

本文回答五个问题:系统由哪些 crate 组成、依赖为什么只能向下、一次运行从启动到退出经过什么、一次按键到一帧渲染经过什么、以及**当前实现与目标架构之间还差多少**。协议的线格式见 [protocol.md](protocol.md),不在这里重复。

---

## 1. 定位与边界

`agere` 是**瘦客户端**(thin client)。它渲染、处理键盘鼠标、维护本地交互态,仅此而已。

| 归服务端(agent / app-server) | 归客户端(`agere`) |
| :--- | :--- |
| 会话生命周期、持久化、恢复 | 主题、配色、Vim 模式 |
| 模型调用、推理、流式文本 | 光标、选区、滚动位置 |
| 工具执行、沙箱、审批策略的**执行** | 审批**界面**与用户选择的上报 |
| 上下文压缩、文件 rewind | 输入法、按键映射、`HitMap` |
| 队列的**真值**(谁先跑、是否暂停) | 队列的**显示**与编辑手势 |
| 凭证存储、遥测、版本更新 | 剪贴板、终端能力探测 |
| 配置的**生效值** | 配置的编辑表单与写回请求 |
| 重放时钟的**事实来源** | 重放时钟的**读取方式** |

判定标准只有一句:**换一个客户端连上来,这个状态该不该跟着变?** 该变就是服务端的。

反例最能说明问题:

| 反例 | 为什么错 |
| :--- | :--- |
| 客户端自己算 token 用量 | 与服务端的计费口径不一致,用户看到两个数字 |
| 客户端自己判断目录是否可信 | 信任是安全边界,只能有一份真值 |
| 客户端直接请求模型 HTTP 接口 | 绕过了服务端的审计、限流与重试 |
| 客户端决定队列里下一条跑什么 | 多终端同时连接时会各跑各的 |

这条边界是硬性的。往客户端塞业务逻辑会造成同一份逻辑两处维护,以及第三方 agent 无法复现同样行为。

---

## 2. 系统上下文

```mermaid
flowchart LR
  user["终端用户"]
  tui["agere-tui<br/>Ratatui 渲染 + 本地交互态"]
  agent["外部 agent<br/>任意语言"]
  remote["远端共享服务"]

  user -- "按键 / 鼠标 / 粘贴" --> tui
  tui -- "JSON-RPC 请求" --> agent
  agent -- "事件流 + callback/call" --> tui
  tui -. "wss:// + atpHello" .-> remote
```

信任边界有三条,各有各的假设:

| 边界 | 假设 | 违反后果 |
| :--- | :--- | :--- |
| 进程(stdio) | 被拉起的进程可信 | 子进程能读写用户的全部环境 |
| 本机 socket / 回环 TCP | 有权限连上 socket 的进程可信 | 本机其他用户若能连上,即可驱动会话 |
| 远程 `wss://` | Bearer token 唯一持有者可信 | token 泄露等于会话泄露 |

本地端点**没有**应用层鉴权(见 [§8.1](#81-传输与帧)),安全完全依赖 socket 文件权限。

---

## 3. Crate 分层

五个 crate,依赖严格单向。实测规模(含测试文件,`python3 scripts/check_hygiene.py` 口径):

| Crate | 源文件 | 行数 | 职责 | Cargo features |
| :--- | ---: | ---: | :--- | :--- |
| `agere-protocol` | 42 | 5,337 | ATP 线协议类型:`proto_*.rs` 系列、`atp.rs`、纯文本与 JSON helper。零 `tokio`、零 `ratatui` | 无 feature,恒纯编译 |
| `agere-client` | 39 | 4,277 | 传输、请求复用、回调路由、`clock`、`work`、重放接缝 | `default = ["client"]`;`transport`、`client`、`remote` |
| `agere-tui-core` | 6 | 742 | 纯状态:`Store`、`reduce`、`geom`、`SharingState`、声明式原语状态 | 无 feature |
| `agere-tui-ui` | 6 | 404 | `Renderer`、`Theme::from_branding`、声明式 primitive 组件 | `default = ["voice"]`;`voice` |
| `agere-tui` | 803 | 124,926 | 两个二进制、CLI、`agents.toml`、`--mock-server`、历史 `App` 实现、voice / TTS / setup | `default = ["voice", "remote"]` |

```mermaid
flowchart TB
  tui["agere-tui (bin)"]
  ui["agere-tui-ui (lib)"]
  core["agere-tui-core (lib)"]
  client["agere-client (lib)"]
  proto["agere-protocol (lib)"]

  tui --> ui
  tui --> core
  tui --> client
  tui --> proto
  ui --> core
  ui --> proto
  core --> client
  core --> proto
  client --> proto
```

### 3.1 各 crate 的模块地图

**`agere-protocol`**(`src/`)

```
atp.rs                  白标 / 能力 / atpHello / 声明式原语
protocol/
├── types.rs            117 个方法名、28 个通知名、核心 Params 结构、HistoryEntry
├── proto_turn.rs       PublicTurn、PublicTurnQueue、QueuedTurn
├── proto_entry.rs      EntryParams / EntryHead / EntryDetail
├── proto_approval.rs   ApprovalCallback、GrantScope、ApprovalDecisionType
├── proto_questions.rs  UserQuestion、UserAnswer、UserQuestionResult
├── proto_runtime.rs    RuntimeSnapshot、ConfigView、ModelView
├── effect.rs           EffectEntry(detail / state 两半)
├── proto_*.rs          其余按领域拆分的强类型视图
└── types/tests.rs
utils/                  clean / graphemes / json(lenient 反序列化)/ text
```

**`agere-client`**(`src/`)

```
transport/
├── channel.rs          Transport trait、InProcTransport、LocalConnectTransport、Endpoint
├── remote.rs           wss:// 与 atpHello 握手
├── process/            子进程拉起、wire(读写泵)、replay 接缝
├── reader.rs           读泵:行解析、Pending 投递、积压上限
├── frames.rs / lines.rs  帧与行工具
├── callback.rs         反向请求的路由
├── child.rs            ChildHandle、优雅退出宽限
├── stderr.rs           子进程 stderr 采集
├── deadline.rs         请求超时
└── windows_job.rs      Windows Job Object
client/
├── connect.rs          Connect / Connection / ServerHandle
├── multiplex.rs        MuxClient、ChannelGuard
└── request_error.rs    RequestFailure 分类
clock.rs                UI 时钟与真实时钟
work.rs                 spawn / spawn_daemon / spawn_blocking
replay.rs               重放接缝(页脚 cwd 固定)
credentials/            dotenv 解析
```

**`agere-tui-core`**(`src/`):`geom.rs`(矩形、命中图)、`primitives.rs`(命令注册表、目录、表单、面板、通知队列)、`sharing.rs`(写持有权与序号水位)、`store.rs`(`Store` / `Action` / `Effect` / `reduce`)。

**`agere-tui-ui`**(`src/`):`geom.rs`(与 Ratatui 的坐标互转)、`primitives.rs`(目录、表单、面板、通知、只读横幅)、`renderer.rs`(`Store` → 一帧 → `HitMap`)、`theme.rs`(中性调色板 + `Branding` 覆盖)。

**`agere-tui`**(`src/`,节选)

```
main.rs / cli.rs            入口与参数
agent_registry.rs           agents.toml 解析与目标解析
startup/                    握手编排(mod / attach / reads / trust / launch / banners / failure)
event_loop.rs + event_loop/ 稳态循环(steady / deadlines / keys / notifications / suspend / handoff)
event_handler.rs            通知分发(唯一入口 apply_notification)
app.rs                      App 与 View(状态容器)
transcript.rs + transcript/ 文档模型(分组、折叠、patch、旧历史)
ui/                         约 90 个渲染模块
input.rs + input/           键盘路由、Ctrl+C 梯、优先键
commands/                   slash 命令表与各命令实现
selection/ mouse*           选区与鼠标
approval.rs question_app/   审批与提问界面
resync.rs                   connection/resync 状态机
shared_server/              本机共享服务器的选主与拉起
mock_server.rs              --mock-server
headless*.rs                -p 无头模式
bin/agere_tui_replay/       重放服务端替身
```

### 3.2 依赖红线由脚本强制

`make check_deps` 跑 `scripts/check_crate_deps.py`,用 `cargo tree -e normal` 检查**传递**依赖:

| Crate | 允许依赖的 workspace crate | 禁止被传递引入 |
| :--- | :--- | :--- |
| `agere-protocol` | 无 | `tokio`、`ratatui`、`crossterm`、`sentry`、`reqwest`、`tokio-tungstenite` |
| `agere-client --no-default-features` | `agere-protocol` | 同上全部 |
| `agere-client`(默认) | `agere-protocol` | `ratatui`、`crossterm`、`sentry`、`reqwest`、`tokio-tungstenite` |
| `agere-tui-core` | `agere-protocol`、`agere-client` | `ratatui`、`crossterm`、`sentry`、`reqwest`、`tokio-tungstenite` |
| `agere-tui-ui` | `agere-protocol`、`agere-tui-core` | `sentry`、`reqwest`、`tokio-tungstenite` |
| `agere-tui` | 全部下游 | `sentry` |

两条最容易踩的线:

- **`sentry` 全仓库禁止。** 崩溃上报属于服务端职责。
- **`agere-tui-core` 与 `agere-tui-ui` 不得引进 `reqwest` / `tokio-tungstenite`。** 网络与 OAuth 交换只能封装在 `agere-client` 的 `remote` feature 内。

`make check_hygiene` 跑 `scripts/check_hygiene.py`:硬性检查是 `agere-client` 内不得出现 Sentry token;软性输出是"896 个源文件中 25 个含 `AGERE_` / `Agere`",仅跟踪进度,不使构建失败。

### 3.3 重导出路径

`agere-tui` 用 `pub use` 把下层 crate 暴露回历史模块路径:

| 旧路径 | 实际来源 |
| :--- | :--- |
| `crate::server::*` | `agere-client/src/server.rs` 的 facade |
| `crate::clock` | `agere-client::clock` |
| `crate::utils::text` | `agere-protocol::utils::text` |
| `crate::credentials::dotenv` | `agere-client::credentials::dotenv` |

新增代码必须直接写 `agere_tui_core::` / `agere_tui_ui::` 这类真实 crate 名,**不得**通过 `agere-tui` 中转。

---

## 4. 运行时拓扑

### 4.1 后端目标如何解析

一次运行的连接形态由 `agent_registry::resolve_target` 决定,优先级从高到低:

| 优先级 | 触发条件 | 结果 |
| ---: | :--- | :--- |
| 1 | `--mock-server` | 进程内 `InProcTransport` 连内置 mock agent |
| 2 | `--connect <URI>` | 按 URI 解析端点 |
| 3 | `--server-cmd <CMD>`(env `AGERE_AGENT_CMD`) | 按命令行拉子进程 |
| 4 | 存在 `agents.toml` 且 `--agent`/`AGERE_AGENT` 能解析到条目 | 该条目的 `command` 或 `connect` |
| 5 | 都没有 | 内置默认 `Launch`(`uv run --quiet --python cpython>=3.12+gil agere-app-server --cli-plugins`) |

第 4 步前还有一道闸:若进程环境里 `AGERE_REPLAY_FIXTURE`、`AGERE_APP_SERVER_CMD`、`AGERE_APP_SERVER_BIN` 任一非空,`agents.toml` 会被整体跳过(台账 A5)。见 [usage.md §3.2](usage.md#32-解析优先级)。

### 4.2 URI 到传输的映射

| URI | `Endpoint` | 实现 | 鉴权 |
| :--- | :--- | :--- | :--- |
| `unix:///path.sock` | `Unix` | `LocalConnectTransport` | 无 |
| `tcp://127.0.0.1:PORT` | `TcpLoopback` | `LocalConnectTransport`;非回环直接拒绝 | 无 |
| `wss://host/path` | `WebSocket` | `WsTransport`(需 `remote`),连上后先 `atpHello` | `Bearer` |
| `ws://127.0.0.1:PORT` | `WebSocket` | 同上,仅回环允许明文 | `Bearer` |
| `tcp+tls://host:port` | `TcpTls` | **未实现**,报错要求改用 `wss://` | — |
| `inproc:` | `InProc` | `InProcTransport`,供 Rust 宿主嵌入 | 无 |

### 4.3 连接对象的存活语义

`Connect` 枚举承载"从哪来",`ServerHandle` 承载"退出时怎么办":

| `Connect` | `ServerHandle` | 退出时 |
| :--- | :--- | :--- |
| `Spawn(Launch)` | `Process(ChildHandle)` | 关 stdin → `session/stop` → 等待 `SHUTDOWN_GRACE`(2 s)→ `SIGKILL` |
| `Endpoint { .. }` | `Transport` | 只关闭自己的传输,服务端不受影响 |
| `Transport(Box<dyn Transport>)` | `Transport` | 同上 |
| `Channel(Box<Connected>)` | `Shared` | 离开共享服务器上的信道,服务器继续运行 |

---

## 5. 生命周期

### 5.1 启动握手

入口在 `main.rs`,握手编排在 `startup/mod.rs::handshake`。启动期间界面已经画出来但处于"未就绪"降级态,用户看到的是缓存的首帧。

```mermaid
sequenceDiagram
  participant M as main
  participant C as Client
  participant S as 服务端
  participant E as 事件循环

  M->>C: 解析目标,建立传输
  C->>S: initialize(clientInfo, capabilities)
  S-->>C: serverInfo, processId, shellCommandSyntax
  C->>S: initialized
  M->>S: workspace/trust/status
  alt 未信任
    M->>E: StartupEvent::Trust
    E-->>M: 用户决定
    M->>S: workspace/trust/decision
  end
  M->>S: session/start(或 resume)
  S-->>M: state(eventId, session, history, turnQueue)
  M->>E: StartupEvent::Attached(sessionId)
  M->>S: runtime/read
  alt runtime.ready == false
    M->>E: StartupEvent::Config(缓存值)
    M->>S: session/ready/wait
    M->>S: runtime/read
  end
  M->>S: config/read
  M->>E: StartupEvent::Ready(Ready { .. })
```

要点:

- **`initialize` 一条连接只能调一次。** 向导回合已经初始化过时,握手通过 `pre_initialized` 跳过。
- **恢复也先 `session/start`。** 先把引擎拉起来,再把保存的会话**重绑**上去:热重绑是几十毫秒,冷恢复要重付整个启动成本(`startup/attach.rs`)。
- **首帧不等 `runtime/read`。** `utils/startup_cache.rs` 把上次的模型、策略、技能缓存到 `ui_startup_config.json`(schema 10,最长 7 天,最大 1 MiB),启动时先用缓存画首帧,`runtime/read` 回来再校正。`Ready.is_cold_start` 标记这次是否付了全价。
- **`session/start` 失败分三类。** `StartError::Auth`(`unauthorized`)→ 退出循环去跑密钥向导;`StartError::Config`(`invalid_params` 且 `data.kind == "configuration"`)→ 配置错误提示;其余 → 启动失败。

`StartupEvent` 是握手交给事件循环的全部词汇:`Trust`、`Attached`、`Config`、`Ready`、`MissingApiKey`、`ConfigError`、`Failed`。

### 5.2 稳态事件循环

`event_loop/steady.rs` 是一个 `tokio::select!`,带 `biased;`,即**按书写顺序轮询**而非随机。优先级本身就是设计:

| 顺序 | 源 | 作用 |
| ---: | :--- | :--- |
| 1 | `shutdown.wait()` | 信号必须落地,即使其他源一直就绪 |
| 2 | 选区自动滚动 / 鼠标追踪翻页(50 ms,真实时钟) | 拖动时的连续反馈 |
| 3 | `redraw_tick`(16.667 ms)且 `redraw_pending` | 真正画帧;画完检查是否可以 ack 重放 fence |
| 4 | `work::finished()` | 最后一个后台任务结束可能不产生事件,需要重查 ack |
| 5 | 动画帧 | 欢迎横幅、脉冲加载、光标闪烁(500 ms)、语音波形、复制提示、旁白 |
| 6 | 语音、遥测、启动事件、通知、输入 | 见下 |

渲染是**惰性**的:所有源只置位 `redraw_pending`,由 16.667 ms 的 tick 统一画帧。慢绘制会 `reset` tick,把时间让给输入。

时钟使用有严格分工:动画走 `clock::interval`(UI 时钟,重放时冻结),滚动与重绘节流走 `clock::interval_real`(真实时钟)。守护进程永不自己驱动 UI 事件。动画不随终端焦点暂停:失焦但仍可见时(分屏、IDE 终端、tmux 窗格)界面保持活动,只有输入光标在失焦时隐藏。

重放 ack 的条件写在 `replay_fence::ack_if`:`work::idle()` 且所有通道已排空且没有延后输入且帧已稳定。这是 e2e 不靠 sleep 的全部秘密。

### 5.3 退出序列

`EventLoop::run` 的尾部按固定顺序执行,每一步都为下一步留出条件:

| 步骤 | 动作 | 为什么在这个位置 |
| ---: | :--- | :--- |
| 1 | 停止旁白,关闭输入流 | 让录音/播报与 TUI 一起结束 |
| 2 | 恢复终端(`terminal_guard.finish`) | 之后任何等待都不该占着终端 |
| 3 | 读取退出摘要 | 服务端还活着,才能读到会话信息 |
| 4 | 打印恢复块与退出信息 | 终端已恢复,用户能看到 |
| 5 | worktree 退出清理 | 需要服务端回答删除问题,必须在 `session/stop` 之前 |
| 6 | 发 `session/stop`,最多等 `SESSION_STOP_GRACE`(4 s) | 这是服务端的退出信号 |
| 7 | 关闭 stdin | EOF 是私有服务端的退出信号;不关会让子进程被强杀 |
| 8 | `server.finish()`:等待 `SHUTDOWN_GRACE`(2 s)后 `SIGKILL` | 兜底 |

---

## 6. 两轨并行:legacy `App` 与 `Store` + `Renderer`

仓库里同时存在两套客户端实现,这是理解本仓库现状的关键。

| 维度 | legacy(默认运行路径) | 目标(`agere-tui-core` + `agere-tui-ui`) |
| :--- | :--- | :--- |
| 状态容器 | `App` + `View`(`app.rs`,1,457 行) | `Store`(`store.rs`) |
| 状态变更 | `event_handler.rs`(1,158 行)的 match 分支直接改 `App` | `reduce(&mut Store, Action) -> Vec<Effect>` |
| 渲染 | `ui/*` 约 90 个模块直接读 `App` | `Renderer::render(frame, &Store) -> HitMap` |
| 协议类型 | 与 Agere app-server 完全绑定 | 只认 `atp::*` 的声明式原语 |
| 白标 | 无;`/logout`、`/whoami` 文案仍写 Agere | `Theme::from_branding(&store.branding)` |
| 消费方 | `agere-tui` 二进制 | 仅 `crates/agere-tui/examples/inproc_agent.rs` |

### 6.1 一次输入的完整路径

**legacy(今天跑的这条)**:

```
终端字节
 → terminal_read::read        归一化平台事件(原生 crossterm::event::read 被 clippy 禁止)
 → handle_input_batch         指针突发合并,一帧内最多处理 64 个(`MAX_POINTER_BATCH`)
 → dispatch_key               按 Focus 分发:Trust → 优先键 → rail → 各 surface → composer
 → 提交:client.request(..)    session/turn/enqueue
 → 服务端事件                  turn/started、history/entryAdded、entryUpdated
 → apply_notification         match 分支直接修改 App
 → ui::*                      widget 读 App,渲染一帧
```

**目标(已实现但未接线)**:

```
UiEvent / ServerEvent
 → Action                     描述性意图,无 I/O
 → reduce(&mut Store)         纯函数,返回 Vec<Effect>
 → 外壳执行 Effect            唯一允许 I/O 的地方
 → Renderer::render(frame, &Store) → HitMap
 → HitMap 回 Store            供下一次点击命中测试
```

两条路径的差别不是"新旧",而是**归属**:legacy 里渲染读 `App` 的任意字段,目标里渲染只读 `Store`,副作用只从 `Effect` 出。`Effect` 目前只有四个变体(`RequestResync`、`RequestTakeover`、`SubmitForm`、`NotifyBlockedReadOnly`)。

迁移原则按风险从低到高推进:

1. 新增能力优先落在 `agere-tui-core` 与 `agere-tui-ui`,在 example 里验证。
2. 接线进主循环时一次只搬一个子系统,搬完立即删旧代码,不留兼容层。
3. 协议类型只从 `agere-protocol` 取;`agere-tui` 内新增承载 wire 数据的 `struct` 即视为回归。

---

## 7. 状态所有权

比 §1 的二分法更细的一份清单,写代码时直接对照:

| 状态 | 所有者 | 客户端持有的形式 | 同步方式 |
| :--- | :--- | :--- | :--- |
| 会话 ID、标题、cwd | 服务端 | 只读副本 | `session/snapshot`、`session/updated` patch |
| 历史条目 | 服务端 | 原始 JSON + 类型化投影,按 id 索引 | `entryAdded` / `entryUpdated` |
| 回合状态 | 服务端 | `active_turn_id` | `turn/started` / `turn/completed` |
| 队列 | 服务端 | 显示副本 + 本地选中态 | `turn/queueUpdated` |
| 用量与成本 | 服务端 | `SessionStats` 副本 | `session/statsUpdated` |
| 模型、策略、主题的生效值 | 服务端 | `RuntimeSnapshot` / `ConfigView` 副本 | `runtime/read`、`runtime/updated` |
| 待审批项 | 服务端(等待者) | 展示队列,上限 64 | `callback/call` → `callback/result` |
| 写持有权 | 服务端 | `SharingState` 副本 | `atpHello`、租约通知(**未接线**) |
| 光标、选区、滚动目标 | 客户端 | 真值 | 无需同步 |
| 展开/折叠、`/raw`、工具折叠 | 客户端 | 真值 | 无需同步 |
| 输入草稿与编辑历史 | 客户端 | 真值 | 无需同步 |
| 每帧命中图 | 客户端 | 派生数据,每帧重建 | 无需同步 |
| 首帧缓存 | 客户端 | 磁盘文件,7 天过期 | 下次 `runtime/read` 校正 |

---

## 8. 关键子系统

### 8.1 传输与帧

`Transport` trait 是唯一的字节行抽象:`send_line` / `recv_line` / `into_split`。所有实现共用 `check_frame_len`。

| 常量 | 值 | 位置 |
| :--- | ---: | :--- |
| `MAX_FRAME_BYTES` | 8 MiB | `transport/channel.rs` |
| `BACKLOG_MAX_BYTES` | 8 MiB | `transport/reader.rs` |
| `MAX_PENDING_NOTIFICATIONS` | 512 | `transport/process.rs` |
| `REQUEST_TIMEOUT` | 30 s | `transport/deadline.rs` |
| `SHUTDOWN_GRACE` | 2 s | `transport/child.rs` |
| `SESSION_STOP_GRACE` | 4 s | `transport/child.rs` |

`Client` 不关心传输从哪来:`spawn(launch)`、`over_stream(stream)`、`from_transport(Box<dyn Transport>)`、`connect_with_atp_hello(transport, token)`。

`AGERE_CONNECT_TOKEN` 在 `channel.rs` 只定义未使用:本地端点**没有鉴权**。

### 8.2 请求复用与回调路由

`Client` 持有 `Pending`(请求 id → 等待方)、`notif_tx`(512 有界)、`crash_rx`(断开时翻转的 watch)、`active_session`、`shutdown_requested`。

读泵负责三件事,任何一件都不许在别处重做:

1. 按行解析,超过 8 MiB 积压直接判失败。
2. 响应投 `Pending`,通知投 `notif_tx`;通道满时**暂停读取**而不是丢事件。
3. 识别 `callback/call` 这类反向消息,交给回调路由。

`MuxClient`(`client/multiplex.rs`,162 行)把同一条连接上的多个逻辑信道分离,`ChannelGuard` / `ChannelCloser` 保证信道关闭时请求得到明确错误而不是悬挂。

### 8.3 背压与容量

客户端不无限吃内存,每一层都有上限和满了之后的策略:

| 层 | 上限 | 满了之后 |
| :--- | ---: | :--- |
| 读积压 | 8 MiB | 判连接失败 |
| 待处理通知 | 512 条 | 暂停读泵,等事件循环消费 |
| 待审批队列 | 64 个 | **不 ack**:`apply_notification` 返回 `false`,事件循环保留该通知,腾出容量后再应用 |
| 重同步暂存 | 4096 条 / 8 MiB | 标记 `lossy`,搁置本次读的答案,再读一次 |
| 面板 / 通知条 | 32 / 16 | 淘汰最旧 |

"不 ack、留着以后再应用"是一个重要模式:回调被保留在事件循环里而不是丢弃,所以服务端不会误以为客户端拒绝了它。

### 8.4 断线重同步(`connection/resync`)

共享服务器在客户端不读取期间(Ctrl-Z、终端冻结、网络抖动)会停止转发该连接的通知,恢复后发一条 `connection/resync`。实现在 `resync.rs`:

| 参数 | 值 | 含义 |
| :--- | ---: | :--- |
| `READ_TIMEOUT` | 10 s | 一次 `session/read` 超时即判失败 |
| `MAX_READS` | 2 | 失败重试上限 |
| `MAX_HELD` | 4096 | 等待读结果期间最多暂存的事件数 |
| `MAX_HELD_BYTES` | 8 MiB | 同一批事件的字节上限 |

`Gate` 状态机:`Idle → Deferred`(启动或 `/clear` 期间延后)→ `Reading{session_id, attempt, read, held, lossy, set_aside}` → `Caught{session_id, event_id}`。触顶时不丢事件,而是把这次读的答案搁置,再读一次——新读晚于事件发出,必然覆盖它们。

`eventId` 是所有有序性的锚点:`session/read` 的应答携带 `eventId`,覆盖它之前的所有事件。

### 8.5 共享会话与写持有权

`SharingState`(`agere-tui-core/src/sharing.rs`)是纯状态:`role: Holder | Observer`、`parked: bool`、`holder`、`last_seq`。

- `can_write()` = `role == Holder && !parked`,渲染层据此画顶部只读横幅。
- `apply_seq(seq) -> Apply | Duplicate | Resync`:跳号触发重同步。
- 接管是"请求-授予"两段式:`Action::RequestTakeover` → `Effect::RequestTakeover` → `Action::TakeoverGranted`。

**状态标记:未接线。** 只有单元测试;legacy 路径上的 `shared_server/` 走自己的选主逻辑,握手测试里仍出现 `agereHello`。

### 8.6 时钟双轨

| 时钟 | 函数 | 用途 |
| :--- | :--- | :--- |
| UI 时钟 | `clock::now()` / `since()` / `uptime()`,类型 `UiInstant` | 防抖、宽限期、双击、提示过期、动画、耗时显示 |
| 真实时钟 | `clock::real_now()` / `sleep_real()` / `interval_real()` | 超时、节流、重试退避、指标 |

重放时 UI 时钟冻结在 `AGERE_REPLAY_NOW_MS`,只有场景 `advance(ms)` 才前进。`UiInstant` 是独立类型,与 `Instant` 不能互转。

### 8.7 后台任务

| 入口 | 用于 | 是否计入 settled |
| :--- | :--- | :--- |
| `work::spawn` | 结果要交回事件循环的任务 | 是 |
| `work::spawn_daemon` | 长命泵与轮询循环 | 否 |
| `work::spawn_blocking` | 阻塞调用 | 是 |

### 8.8 剪贴板是 fail-closed 端口

`SystemClipboard` 只在 `main` / replay 二进制启动时安装;`tests/units.rs` 用 `ctor` 装 `NullClipboard`。**未安装 sink 时 `copy_to_clipboard` 直接 panic**。

### 8.9 渲染与性能模型

长会话里最贵的是重排整个 transcript。客户端用三层手段避免它:

| 手段 | 位置 | 效果 |
| :--- | :--- | :--- |
| 条目修订号 | `StoredEntry.rev`,每次内容变化自增 | 下游缓存按修订号判断是否失效 |
| 每条目高度缓存 | `View.transcript_cache` | 滚动与流式追加不重新折行整个文档 |
| 有界 Markdown 缓存 | `View.markdown_cache` | 稳定的助手消息不重复解析 |
| 滚动锚定 | `View.last_total` | 流式增长时视口不动:增长量加到滚动偏移上 |
| 每帧命中图 | `entry_hitmap`、`link_hitmap`、`chrome_hitmap`、`outline_hitmap`、`raw_hitmap`、`table_hitmap` | 点击命中在绘制时记录,不做事后布局计算 |
| 宽字符复绘 | `wide_cells` | 记住上一帧的宽字形,下一帧补画它留下的空列 |
| 惰性重绘 | `redraw_pending` + 16.667 ms tick | 没有变化就不画 |

设计约束:启动、输入、滚动、选择器在长会话里必须保持响应。新增渲染路径时,先问"它会不会让整个 transcript 重新折行"。

### 8.10 重放

`agere-tui-replay` 是 stdio JSON-RPC 服务端替身:

1. 对请求回放预录响应(`session/resume` 复用 `session/start`)。
2. 每次释放事件后写 `replay/fence`;请求用完后写 `replay/drained`。
3. `AGERE_REPLAY_JITTER=<seed>` 在每帧前睡眠 0–20 ms 的种子化抖动。

客户端应答 `OSC 5379;agere-idle;<n>`,只在帧真正稳定后发出。详见 [development.md §4](development.md#4-e2e-与-golden)。

---

## 9. 白标与能力协商:设计在这,实现在那

`agere-protocol/src/atp.rs` 定义了完整的供应商中立扩展:

| 类型 | 作用 | 状态 |
| :--- | :--- | :--- |
| `AtpHelloRequest` / `AtpHelloResponse` | `wss://` 连接级握手 | 已接线 |
| `SharingRole` / `SharingMode` | 写持有权与拓扑 | 类型已定义,状态机未接线 |
| `Branding` | 白标 token | 未接线 |
| `Capabilities` | 能力协商位 | 未接线(无消费方) |
| `CommandDescriptor` | 动态 slash 命令 | 未接线 |
| `CatalogDescriptor` / `CatalogItem` | 通用列表覆盖层 | 未接线 |
| `FormSchema` / `FormField` | 声明式表单 | 未接线 |
| `PanelUpdate` / `PanelSlot` | 服务端推的面板槽位 | 未接线 |
| `NoticePayload` | 瞬时提示条 | 未接线 |
| `CallbackRequest` | 统一交互回调 | 未接线;在用的是 `callback/call` 两分法 |

接入方若只实现 `protocol::*`,能得到完整体验;实现 `atp::*` 的声明式部分当前**不产生**任何效果。

---

## 10. 缺口台账

按"是否阻塞接入"排序。

| 编号 | 缺口 | 证据 | 影响 |
| :--- | :--- | :--- | :--- |
| A1 | 真正的 TUI 仍走 legacy `App` | `grep -rn agere_tui_core crates/agere-tui/src` 无输出 | 白标、能力协商、声明式 UI 全不可用 |
| A2 | `Branding` / `Capabilities` 无消费方 | 同上;`--mock-server` 的 `initialize` 结果也不含 | 服务端无法隐藏未实现功能 |
| A3 | 本地端点无鉴权 | `CONNECT_TOKEN_ENV` 仅定义 | 安全性等于文件权限 |
| A4 | `tcp+tls://` 未实现 | `connect_any_endpoint` 显式 `bail!` | 加密远程必须 `wss://` |
| A5 | `agents.toml` 被 legacy 启动变量压过 | `resolve_target` 的 `has_legacy_launch_env()`:`AGERE_REPLAY_FIXTURE` / `AGERE_APP_SERVER_CMD` / `AGERE_APP_SERVER_BIN` 任一非空即跳过 registry | 配置写了不生效;修复前须让所有测试进程隔离 `AGERE_CONFIG_DIR`,本机 `~/.config/agere/agents.toml` 会抢先生效,isolated 测试实测失败或超时 |
| A6 | `shared_server` 仍用自有握手 | `shared_server/elect/tests.rs:91` 残留 `agereHello` | 与 `SharingState` 未统一 |
| A7 | 25 个源文件仍含 `Agere`;`AGERE_*` 环境变量已全部改为 `AGERE_*` | `scripts/check_hygiene.py` | `/logout`、`/whoami` 文案提到 Agere |
| A8 | 默认 `Launch` 指向 `uv run ... agere-app-server` | `transport/process.rs:148` | 无后端时报错指向 uv 而非配置 |
| A9 | 4 个文件直接 `reqwest` | `tts.rs`、`setup/auth/sign_in_gateway.rs`、`utils/tls.rs`、`utils/system_proxy.rs` | 违反瘦客户端边界 |
| A12 | `agere-tui -- <cmd>` 未实现:`--` 已是提示词分隔符 | `tests/units/shared_server_commands.rs:432`、`tests/units/logout.rs:20` 把 `-- status` 当提示词 | REFACTOR_PLAN Phase 1 的写法需另选语法(如 `--exec`);现用 `--server-cmd` 或 `agents.toml` |
| A13 | `--mock-server` 只回显,无流式、中断、审批 | `mock_server.rs` 的 `handle_request` 只处理 `TURN_START` / `TURN_ENQUEUE` | REFACTOR_PLAN Phase 1 验收未完成 |
| A14 | e2e 金标与当前客户端不一致:18 个场景已用 `skip` 跳过 | 9 个依赖 `/whatsnew`、`/release-notes` 与弹窗;2 个金标菜单列着这两个命令;3 个依赖 `Update now` 更新流程;2 个依赖 VS Code 推广链接(以上功能在 `crates/` 源码中均无实现,`git grep` 原始提交);`slash_command_menu`、`slash_command_wheel` 原因未查明。跳过原因写在各场景文件的 `skip` 里;实际渲染见 `e2e/goldens/_live/`(已 gitignore),修复后取消 `skip` |

已修复、不应再写进文档的项:`--mock-server` 的 `eventId` / `turnQueue` 补全、`tcp+tls://` 的明确报错、`connect_remote` 自动 `atpHello`、`agere-bridge` 上行翻译接通、`agents.toml` 的 `env` / `auth_*` 解析、无头模式 Keychain 预检收敛到 spawn 分支、设计稿归入 `docs/archive/`、e2e 路径修正。
