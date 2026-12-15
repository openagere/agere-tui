# agere-tui 与 ATP 协议设计（v4 最终版）

> 归档:早期设计稿。现行蓝图见 [REFACTOR_PLAN.md](../../REFACTOR_PLAN.md),现行文档见 [docs/](../README.md);本文与现行代码不一致之处以代码为准。

> **agere-tui**：通用、不绑定厂商的 Agent 终端 UI 组件，**MIT** 许可。
> **ATP（Agere Terminal Protocol）**：agere-tui 与任意 Agent 之间的开放协议。
> 任何语言写的 Agent，只要实现 ATP 的一个子集，就能获得完整的终端体验：对话、工具审批、Diff、会话管理、本机和远程多终端共享、认证、Onboarding、遥测。

**已确定的决策**

| 项 | 决定 |
|---|---|
| 名称 | 项目 `agere-tui`，协议 ATP（Agere Terminal Protocol），crate 和包统一用 `agere-` 前缀 |
| 许可 | MIT（迁入代码的许可问题见 §2.4） |
| 仓库 | 独立仓库，Cargo workspace，拆成多个 crate |
| 共享服务 | 本机共享和**远程多用户共享都进 v1** |
| 代码来源 | **把现有 Rust TUI 全部迁过来，再清理和解耦**（§19～§20） |

---

## 0. 目标与非目标

**目标**
- G1：30 分钟内接入 Tier 0，之后渐进点亮更多能力。
- G2：传输无关：本机进程、本机共享、远程、进程内、JSONL 回放，消息格式一致。
- G3：周边能力也标准化：认证、Onboarding、遥测、配置、扩展浏览都有通用协议。
- G4：多终端 / 多用户共享同一个 Agent 服务，会话写入权有明确规则。
- G5：首帧快，长会话中打字和滚动不卡，资源有上限。

**非目标**：不负责 Agent 的推理、工具执行、会话存储；不做 GUI / Web UI（不过协议可以复用）；不规定模型提供商的 API。

---

## 1. 设计原则

| # | 原则 |
|---|---|
| P1 | TUI 只做渲染：会话、配置、凭证、工具、网络归 Agent；TUI 只持有表现层状态 |
| P2 | 同一套协议模型，多种传输；进程内嵌入也要走序列化 |
| P3 | 能力协商，渐进接入；未声明的能力 UI 自动隐藏 |
| P4 | 核心能力强类型，长尾能力用声明式 UI（Catalog / Form / Panel / Command / Notice） |
| P5 | 快照 + 水位线 + 有序事件；attach 原子完成，去重，跳号后 resync |
| P6 | 请求参数严格校验；响应和通知忽略未知字段与未知枚举值；只加不删 |
| P7 | 处处有界，并规定溢出行为 |
| P8 | 认证、Onboarding、遥测由服务端驱动 |
| P9 | 会话写入权唯一：一个会话同一时刻只有一个持有者通道可以写 |
| P10 | 白标：产品名、配色、Banner、文案全部由 Agent 提供 |

---

## 2. 仓库与 crate

### 2.1 仓库结构

```text
agere-tui/                          （MIT，Cargo workspace）
├── LICENSE                         # MIT
├── NOTICE                          # 迁入代码和 vendored 依赖的来源与许可（§2.4）
├── spec/                           # 协议规范（单一事实来源）
│   ├── 00-overview.md … 90-security.md
│   ├── adr/                        # 项目架构决策（§18）
│   └── rfcs/
├── schema/atp.v1.json              # 由 agere-protocol 生成，CI 检查是否漂移
├── crates/
│   ├── agere-protocol/             # serde 类型 + schemars；只依赖 serde
│   ├── agere-transport/            # MessageStream + stdio/uds/pipe/tcp+tls/ws/inproc/replay
│   ├── agere-shared/               # 共享服务：会合键、发现、选主、hello、对端校验（客户端和服务端两侧）
│   ├── agere-auth/                 # OAuth 2.1（Device Code / PKCE + 回环回调）、token 存储接口、keyring 后端
│   ├── agere-client/               # 请求关联、seq/去重/resync、能力表、重连、回调路由
│   ├── agere-server/               # Rust 服务端 SDK（分发、能力、通道、持有者、ACL、共享服务端）
│   ├── agere-tui-core/             # Action → reduce → Effect（纯函数，不依赖终端库）
│   ├── agere-tui-term/             # 终端平台层：raw mode、能力探测、tmux、剪贴板、外部编辑器、作业控制
│   ├── agere-tui-widgets/          # Ratatui 组件：Transcript/Composer/Approval/Diff/Markdown/Catalog/Form/Panel
│   ├── agere-tui-voice/            # 可选 feature：音频设备、录音、播放（vendored miniaudio）
│   ├── agere-tui/                  # 通用二进制
│   └── agere-tui-replay/           # 录制 / 回放二进制
├── vendor/crossterm/               # 迁入的打补丁版 crossterm（附 PATCHES.md）
├── sdk/
│   ├── python/agere-server/        # Pydantic v2（由 schema 生成）+ asyncio
│   ├── typescript/agere-server/    # 类型 + zod + Node
│   └── go/agere-server/
├── conformance/                    # .atp.jsonl 场景 + 期望值 + 运行器
├── e2e/                            # 迁入的终端场景 harness（123 个场景）+ golden
├── examples/                       # echo / openai / anthropic / remote-ws / shared
└── docs/
```

### 2.2 依赖方向（CI 强制检查）

```mermaid
flowchart TB
  bin["agere-tui"] --> widgets["agere-tui-widgets"]
  bin --> term["agere-tui-term"]
  bin --> voice["agere-tui-voice（可选）"]
  widgets --> core["agere-tui-core"]
  term --> core
  bin --> core
  core --> client["agere-client"]
  client --> transport["agere-transport"]
  client --> shared["agere-shared"]
  client --> auth["agere-auth"]
  shared --> transport
  transport --> proto["agere-protocol"]
  auth --> proto
  srv["agere-server"] --> transport
  srv --> shared
  replay["agere-tui-replay"] --> widgets
```

- `agere-tui-core` 不能依赖 `ratatui` / `crossterm`；`agere-protocol` 不能依赖 `tokio`。
- 三种用法：① 直接用二进制 `agere-tui -- my-agent`；② Rust Agent 把 core、widgets、`inproc` 当库嵌入；③ 在 `agere-tui` 基础上加品牌包和默认 Agent 配置，打成自己的发行版。

### 2.3 版本与发布

| 对象 | 策略 |
|---|---|
| 协议 | `protocolVersion` 是整数（v1）；每个能力族带独立 `version`；只加不删；破坏性变更走 RFC 并升主版本 |
| crate | 各自 semver；`agere-protocol` 1.x 对应 ATP v1 |
| 二进制 | GitHub Releases（macOS / Linux / Windows × x86_64 / arm64，cargo-dist）、Homebrew、`cargo install agere-tui`、npm / pip 二进制包装 |
| SDK | PyPI `agere-server`、npm `@agere/server`、Go module；版本与 `agere-protocol` 的 minor 对齐 |
| MSRV | 固定，每年最多上调两次 |

### 2.4 许可证处理

> [!WARNING]
> 要迁入的 Rust TUI 源码目前是 **Apache-2.0**（源仓库的 `LICENSE`，以及 `Cargo.toml` 中的 `license = "Apache-2.0"`）。把它改成 MIT 再发布，需要**版权方书面同意改许可**。否则这部分文件只能继续按 Apache-2.0 分发：保留版权声明、在 NOTICE 中写明来源、标注修改过的文件。整个项目就成了 "MIT + Apache-2.0 部分文件"。

建议：M0 阶段就拿到版权方的书面授权，同意以 MIT 重新许可；拿到之前，迁入的文件保留原许可头。
`vendor/crossterm` 本身是 MIT，保持原样。其他依赖由 `cargo deny` 检查许可兼容性；vendored 的 miniaudio 是 public domain 或 MIT-0，写进 NOTICE。

---

## 3. 协议分层

```mermaid
flowchart TB
  subgraph Client["agere-tui"]
    UI["widgets / term"] --> APP["core：Action → reduce → Effect"] --> C["agere-client"]
    C --> SH["agere-shared"]
    C --> AU["agere-auth"]
    C --> TR["agere-transport"]
  end
  subgraph Server["任意 Agent"]
    S["agere-server SDK（rs / py / ts / go）"] --> AG["Agent 业务"]
  end
  TR <-- "ATP：JSON-RPC 2.0 + NDJSON" --> S
```

| 层 | 内容 | 章节 |
|---|---|---|
| L0 传输 | 字节流 / 消息流 | §4 |
| L1 分帧 | NDJSON、帧大小上限、资源引用、取消、进度 | §5 |
| L2 连接 | hello、传输认证、initialize、能力协商、心跳 | §6 |
| L2.5 共享 | 会合、发现、选主、访问检查、通道、写入权、ACL | §7 |
| L3 状态 | 快照、水位线、事件序、resync | §8 |
| L4 能力 | 核心能力 / 回调 / 认证 / Onboarding / 遥测 / 原语 | §9～§14 |

---

## 4. 传输层

| 传输 | URI | 场景 | 认证 | v1 |
|---|---|---|---|---|
| stdio 子进程 | `agere-tui -- <cmd…>` | 私有服务 | 父子进程隐式信任 | 必须 |
| Unix socket / 命名管道 | `unix:///…sock`、`pipe://./name` | 本机共享 | 对端 UID/SID 校验 + 进程校验 | 必须 |
| TCP + TLS | `tcp+tls://host:port` | 远程 / 容器 | mTLS / Bearer | 必须 |
| WebSocket | `wss://host/atp`，子协议 `atp.v1` | 远程共享、需要穿过代理 | Bearer / OAuth | 必须（远程默认） |
| 进程内 | `inproc:` | Rust 嵌入 | 无 | 必须 |
| 回放 | `replay://file.atp.jsonl` | 调试 / e2e / 一致性测试 | 无 | 必须 |
| 自动 | `auto:<agentId>` | 先连本机共享，连不上就拉起，再失败退回私有 | 按实际选中的传输 | 必须 |

规则：明文 TCP 只能监听 `127.0.0.1`，并且要带 token；远程一律 TLS。WebSocket 一个 text frame 就是一条消息。stdio 的 stdout 只输出协议内容，日志走 stderr，由 TUI 收进 `/debug`。

Agent 注册表 `~/.config/agere-tui/agents.toml`：

```toml
default = "my-agent"

[agents.my-agent]
command  = ["my-agent", "serve", "--atp"]
shared   = { mode = "local", home = "~/.my-agent", build = "cmd:my-agent --build-id" }
branding = "auto"

[agents.team]
connect = "wss://agent.example.com/atp"
auth    = { type = "oauth_device", issuer = "https://id.example.com", client_id = "agere-tui" }
shared  = { mode = "remote" }
```

环境变量统一用 `AGERE_` 前缀，例如 `AGERE_CONFIG_DIR`、`AGERE_AGENT`、`AGERE_LOG`。

---

## 5. 分帧层

- JSON-RPC 2.0，UTF-8，一行一条消息；`id` 为字符串或整数；不支持 batch。
- `maxFrameBytes` 默认 8 MiB，双方协商；超限的帧丢弃，回 `frame_too_large`。
- 大对象传 `ResourceRef { uri, mimeType, size, sha256 }`，用 `resource/read {uri, offset, length}` 分块读取；超过 256 KiB 的内容建议走引用。
- `$/cancelRequest {id}` 取消；`$/progress {token, value}` 回报进度；`$/ping` 和 `$/pong` 做心跳（15s 一次，连续 3 次没回应判定断线；stdio 不需要）。
- 客户端读取线程到消费者之间的交接不设上限，避免请求和响应互相等待而死锁；其他队列都有上限。

---

## 6. 连接层

### 6.1 hello v1（除 stdio 和 inproc 外都使用；唯一要求跨构建兼容的部分）

```json
→ {"atpHello":1,"agentId":"my-agent","build":"1.4.0+r.3fa9c1d2","intent":"connect","clientPid":4242,
   "client":{"name":"agere-tui","version":"1.0.0"},"auth":{"scheme":"peer"},"resume":{"holdToken":"…"}}
← {"atpHello":1,"ok":true,"build":"1.4.0+r.3fa9c1d2","pid":5151,"channel":"c-7f2","protocolVersions":[1]}
```

| intent | 成功时的回答 | 计入客户端数 |
|---|---|---|
| `connect` | `ok:true`，之后进入 JSON-RPC | 是 |
| `status` | `{ok, build, pid, startedAt, clients, sessions:[{id,title,cwd,state,held,principal?}]}` | 否 |
| `stop` | `{ok, stopping:true, sessions}`；有会话正在执行回合且没带 `force` 时返回 `{ok:false,error:"busy",sessions}` | 否 |

错误：`bad_hello`、`build_mismatch`、`not_allowed {reason}`、`overloaded`、`auth_denied {login: AuthChallenge}`。
`auth.scheme`：`none`、`peer`、`token`、`bearer`、`mtls`。远程模式下 `build_mismatch` 不适用，改用 `protocolVersions` 协商。

### 6.2 initialize

```json
→ initialize {
  "protocolVersion": 1,
  "clientInfo": {"name":"agere-tui","version":"1.0.0"},
  "terminal": {"cols":160,"rows":48,"colorDepth":"truecolor","theme":"dark","images":"kitty","hyperlinks":true,"locale":"zh-CN","platform":"macos"},
  "environment": {"cwd":"/repo","env":{…}},
  "capabilities": {
    "callbacks": ["approval","question","input","confirm","form","open_url"],
    "clientTools": {"fs":{"read":true,"write":true},"terminal":true,"browser":true,"clipboard":true,"secrets":false},
    "ui": {"forms":1,"catalogs":1,"panels":1,"markdown":"gfm","diff":"unified+split","images":true},
    "sharing": {"observe":true,"takeover":true,"onDisconnect":"park"},
    "voice": {"input":true,"output":true}
  },
  "limits": {"maxFrameBytes": 8388608}
}
← { "protocolVersion":1, "serverInfo":{"name","version"}, "branding":{…}, "capabilities":{…},
    "sharing":{"mode":"private"|"local"|"remote","channel":"c-7f2","holdToken":"…","principal":{…}},
    "auth":{…}, "onboarding":{"required":false}, "telemetry":{…}, "limits":{…} }
→ initialized {}
```

### 6.3 服务端能力声明

```json
"capabilities": {
  "session":{"version":1,"list":true,"resume":true,"fork":true,"rename":true,"archive":true,"delete":true},
  "turn":{"version":1,"steer":true,"retry":true,"images":true,"mentions":true},
  "queue":{"version":1,"edit":true,"steer":true},
  "history":{"version":1,"rewind":{"restoreFiles":true},"compact":true,"clear":true},
  "agents":{"version":1}, "models":{"version":1,"reasoningEffort":true},
  "approvals":{"version":1,"policies":true,"remembered":true},
  "subagents":{"version":1}, "tasks":{"version":1,"todo":true,"background":true,"goal":true},
  "shell":{"version":1,"syntax":"posix"|"cmd"},
  "workspace":{"version":1,"trust":true,"worktrees":true,"fileIndex":"server"|"client"},
  "config":{"version":1}, "commands":{"version":1}, "completion":{"version":1,"triggers":["@","#"]},
  "catalogs":{"version":1}, "panels":{"version":1}, "artifacts":{"version":1},
  "auth":{"version":1,"clientSecrets":false},
  "onboarding":{"version":1}, "telemetry":{"version":1}, "feedback":{"version":1},
  "diagnostics":{"version":1}, "voice":{"version":1}, "updates":{"version":1},
  "sharing":{"version":1,"observe":true,"takeover":true,"background":true,"acl":true}
}
```

### 6.4 品牌

`productName`、`shortName`、`banner {ascii, gradient}`、`accent`、`promptGlyph`、`links`、`welcomeText`。TUI 只在 `theme` 中把它们映射成主题 token，自带中性的默认主题。

---

## 7. 共享服务（ATP Shared Server）

### 7.1 三种模式（v1 全部支持）

| 模式 | 拓扑 | 端点 | 场景 |
|---|---|---|---|
| `private` | 一个 TUI 对应一个 Agent 子进程 | stdio | 默认；无头、CI、回放、Onboarding |
| `local` | 同一用户的多个终端共享一个 Agent 进程 | uds / pipe | 新终端秒开、终端关闭后任务继续、多窗口查看同一会话 |
| `remote` | 多个用户 / 机器共享一个远程 Agent | wss / tcp+tls | 团队共享、云沙箱、长期任务 |

```mermaid
flowchart LR
  subgraph Host["本机"]
    T1["agere-tui #1"] -- "uds：c1 持有 s1" --> L["本机共享服务"]
    T2["agere-tui #2"] -- "uds：c2 观察 s1，持有 s2" --> L
    T3["agere-tui -p"] -- "stdio" --> P["私有服务"]
  end
  T4["远程 agere-tui（用户 A）"] -- "wss + Bearer" --> R["远程共享服务"]
  T5["远程 agere-tui（用户 B）"] -- "wss + Bearer" --> R
```

### 7.2 会合键（本机）

```text
key = hex16( SHA-256( agentId ‖ NUL ‖ user(uid|SID) ‖ NUL ‖ realpath(agentHome) ‖ NUL ‖ build
                      ‖ NUL ‖ machineId ‖ NUL ‖ bootId ‖ NUL ‖ mountNs|logonSession ‖ NUL ) )
```

| 字段 | macOS | Linux | Windows |
|---|---|---|---|
| user | 有效 uid | 有效 uid | 用户 SID |
| agentHome | 配置中的 `home`，取 realpath，保留大小写 | 同 | 同 |
| build | Agent 启动器提供的构建 ID | 同 | 同 |
| machineId | `IOPlatformUUID` | `/etc/machine-id`，没有则用 `/var/lib/dbus/machine-id` | `MachineGuid` |
| bootId | `kern.bootsessionuuid` | `/proc/sys/kernel/random/boot_id` | 空 |
| mountNs | 空 | `/proc/self/ns/mnt` 的 inode | 登录会话的 `AuthenticationId`（16 位十六进制） |

- 规范附三个平台的测试向量。
- 构建 ID 由 Agent 定义（推荐 `<version>+<安装指纹>`）；服务端启动时重算一遍，不一致就以退出码 78 退出。不同构建之间只要求 hello 兼容。
- 不共享的情况：手动覆盖了启动命令、开发模式（除非明确打开）、没有终端、设置了 `CI`。

### 7.3 端点与发现（本机）

| 平台 | 运行目录 | 端点 | 锁 |
|---|---|---|---|
| macOS / Linux | `<agentHome>/run`（本地文件系统，且 socket 路径不超过 100 字节），否则 `/tmp/agere-<uid>/<agentId>`；必须是真实目录、属主为本人、权限 0700 | `<run>/<key>.sock`（0600） | `<key>.lock`（服务端整个生命周期持有）、`<key>.spawn.lock`（客户端拉起时用） |
| Windows | `<agentHome>\run`，DACL 只允许本人 | `\\.\pipe\agere-<agentId>-<SID>-<key>-<rand128>`：拒绝 NETWORK，`PIPE_REJECT_REMOTE_CLIENTS`，`FIRST_PIPE_INSTANCE` | 同上；管道名发布在 `<agentHome>\active\shared\<key>.json`（`{pipe, pid}`，先写临时文件再原子改名） |

- 只有锁的持有者可以创建、绑定或删除端点。
- 注册表 `<agentHome>/active/servers/<pid>.json`：`{role, agentId, build, endpoint, startedAt, machineId, bootId}`；machine id 或 boot id 不一致的条目忽略。
- 端点、运行目录、注册表路径绝不能出现在 Agent 运行的工具、hook、插件进程的环境变量里。

### 7.4 启动与选主（本机）

```mermaid
sequenceDiagram
  participant C as agere-tui
  participant S as 共享服务
  C->>C: connect(<key>.sock)
  alt 连接成功
    C->>S: hello connect
  else 连不上
    C->>C: 不等待地尝试获取 spawn.lock
    alt 拿到
      C->>S: 以分离方式拉起（POSIX：setsid；Windows：CREATE_BREAKAWAY_FROM_JOB）
      S->>S: 获取 <key>.lock（最多等 10s）。失败→退出码 75；不能服务这个 key→退出码 78，并把原因写进 stderr 日志
      S->>S: 清理残留 socket，然后绑定
    end
    C->>C: 最多轮询 30s
    C-->>C: 失败→退回私有 stdio，并用一行显示原因
  end
```

- 服务端不能成为 OS 服务，也不能和拉起它的终端绑定生命周期。
- 服务端没有控制终端，stdin/stdout 为 null，stderr 写到 `<agentHome>/logs/server/<build>-<pid>.stderr.log`，工作目录是一个只读的空目录；忽略 SIGINT 和 SIGHUP，收到 SIGTERM 时排空后退出。
- 每 30s 自检：socket 被删了而自己仍持有锁，就重新绑定；锁文件或 socket 被替换了，就停止接受新连接，空闲后退出；同时刷新时间戳，防止被 `/tmp` 清理。

### 7.5 访问检查（本机）

| # | 检查 | 失败时 |
|---|---|---|
| 0 | 客户端确认服务端以本人身份运行；Windows 上还要核对管道服务进程的 pid 是否与发布的一致 | 不发送 hello，直接退回私有 |
| 1 | 服务端确认对端是同一用户 | 不回应，直接关闭 |
| 2 | 对端不是服务端的后代进程（POSIX 检查 session，Windows 检查 Job） | `not_allowed: started_by_a_session` |
| 3 | 对端可执行文件在白名单内（`connect` 时由 Agent 配置给出，默认为 agere-tui；`status` 和 `stop` 不限） | `not_allowed: client_not_allowed` |

每项检查最长 5s；最多 4 个并发，排队最多 64 个、每个最多等 4s；超出回 `overloaded`。这些检查**不是**针对同一用户下其他进程的安全边界，真正的保护靠 §7.7 的写入权。

### 7.6 通道与连接环境

- 一个连接就是一个通道，每个通道有独立的状态：能力表、订阅、回调路由、遥测上下文。
- 客户端发送自己的环境；Agent 为会话启动的所有子进程都使用该会话的环境和目录，不使用服务端自身的进程环境或 cwd。
- 凭证解析顺序：Agent 持久化的认证机制优先，然后依次是会话环境、进程内暂存值、Agent 自己的密钥存储；不读取服务端进程环境（服务端启动时清除其中的密钥变量）。

### 7.7 会话写入权

| 角色 | 获得方式 | 可以做什么 |
|---|---|---|
| 持有者 | 通过 `session/start`、`resume`、`continue`、`fork` 打开会话的通道 | 所有读写，以及回答回调 |
| 观察者 | `session/attach {mode:"observe"}` | 只读 |
| 无持有者（parked） | 持有者断开或主动 `session/background` | 接管前拒绝所有写入 |

- schema 中每个方法都标注 `access: "read" | "write" | "meta"`，没标注的按 `write` 处理；服务端 SDK 统一检查，非持有者写入时返回 `forbidden {reason:"not_holder", holder}`。
- 接管流程：

```mermaid
sequenceDiagram
  participant B as 通道 B
  participant S as 共享服务
  participant A as 通道 A（持有者）
  B->>S: session/takeover { sessionId, userGesture: true }
  alt A 在线
    S->>A: callback/call kind=confirm（"另一个终端请求接管会话"）
    A-->>S: 同意 / 拒绝（超时视为拒绝）
  else 会话处于 parked 状态
    S->>S: 只要求 B 带 userGesture（远程模式下还要 ACL 允许）
  end
  S--)A: session/holderChanged { holder: B }（A 降为观察者）
  S-->>B: { snapshot, seq, role:"holder" }
  Note over S: 待回答的回调改投给新持有者
```

- 重连：凭 `hello.resume.holdToken`，在宽限期（默认 60s）内无需确认即可收回会话。

### 7.8 生命周期

- 没有客户端连接、也没有会话在执行回合时，经过宽限期（默认 10s）后退出；退出决定做出之前已连上的客户端不会丢。远程服务可以配置成常驻。
- 断线策略由每个连接声明：`park`（默认）、`interrupt`、`continue_queue`。
- 本机升级时不停服、不等待：新构建 ID 拉起新服务；旧服务发现安装发生变化后，停止接受新连接，空闲后退出。
- 后台会话：`session/background` 主动交出持有权；`agere-tui sessions` 列出会话并可接管。

### 7.9 远程共享（v1 必须）

| 项 | 规则 |
|---|---|
| 身份 | hello 中的 `bearer`（OAuth 2.1 / OIDC access token）或 `mtls` 确定 `principal {id, displayName, org?}` |
| 授权 | 会话 ACL：`owner`、`editors`、`viewers`；`session/share {sessionId, principal, role}`、`session/unshare`；组织级默认策略由服务端配置 |
| 可见范围 | `session/list` 只返回有权限的会话；hello 的 `status` 也只返回调用者有权限的会话 |
| 隔离（必须） | 不同 principal 的凭证、环境、工作目录、工具沙箱相互隔离；工具进程不能访问其他 principal 的会话数据 |
| 写入 | 只有持有者能写；`editor` 可以接管，`viewer` 只能观察 |
| 客户端工具 | `client/*` 只能路由到持有者通道，并且每次都需要本机用户授权；远程 Agent 不能对观察者发起客户端工具请求 |
| 传输 | 只允许 TLS 1.2+；可选证书固定（pinning）；WebSocket 必须校验 Origin；token 过期后在 hello 层重新认证，不断开会话持有权（宽限期内可用 holdToken 收回） |
| 限流 | 按 principal 限制连接数、请求速率和并发回合数；超出返回 `rate_limited` |
| 审计 | `audit/list`：连接、接管、共享、审批决定、客户端工具调用（**v1 必须**） |
| 安全评审 | v1 发布的前置条件（§21） |

### 7.10 客户端行为

`auto:<agentId>` 的顺序：本机共享 → 连不上就拉起 → 再失败退回私有 stdio，状态栏显示原因。以下情况强制私有：`-p`、`--setup`、回放、没有终端、设置了 `CI`。
命令：`agere-tui status`、`agere-tui stop [--force]`、`agere-tui sessions`、`agere-tui share <session> <principal> [--role]`。

---

## 8. 状态层

- 每条会话级通知都带 `sessionId`、单调递增的 `seq` 和唯一的 `eventId`；客户端按 `eventId` 去重。
- `session/start`、`resume`、`attach` 一次性原子地返回 `{snapshot, seq}` 并建立实时订阅。
- 跳号时调用 `events/read {sessionId, afterSeq}`；返回 `stale_cursor` 就用 `session/read` 整体替换；服务端可以主动发 `connection/resync`。
- 变更请求返回权威值；响应先于它引起的通知（例外：队列编辑、steer、compact 检查点，规范中逐条列出）。
- 接管或切换会话时，身份、快照、水位线一起替换。

---

## 9. 核心能力

### 9.1 Tier 0（6 个方法 + 4 种通知）

| 方向 | 方法 |
|---|---|
| C→S | `initialize`、`initialized`、`session/start`、`turn/start`、`turn/interrupt`、`callback/result` |
| S→C 请求 | `callback/call` |
| S→C 通知 | `turn/started`、`turn/completed`、`entry/added`、`entry/updated` |

### 9.2 数据模型

```ts
type Entry = { id: string; turnId?: string; createdAt: string;
  kind: "user"|"assistant"|"reasoning"|"tool_call"|"tool_result"|"system"|"notice"|"compaction"|"subagent"|"shell";
  content: ContentBlock[];
  tool?: { name: string; title?: string; status: "pending"|"running"|"succeeded"|"failed"|"denied"; input?: unknown; display?: ToolDisplay };
  annotations?: { collapsedByDefault?: boolean; tokens?: number; durationMs?: number } };
type ContentBlock =
  | { type: "text"; text: string; format?: "markdown"|"plain" }
  | { type: "image"; resource: ResourceRef }
  | { type: "resource"; resource: ResourceRef; title?: string }
  | { type: "mention"; kind: string; ref: string };
type ToolDisplay =
  | { type: "diff"; path: string; hunks: Hunk[]; language?: string }
  | { type: "terminal"; command: string; output: string; exitCode?: number; truncated?: boolean }
  | { type: "file"; path: string; range?: [number, number]; language?: string }
  | { type: "search"; query: string; matches: Match[] }
  | { type: "table"; columns: string[]; rows: string[][] }
  | { type: "markdown"; text: string } | { type: "json"; value: unknown };
type Turn = { id: string; status: "running"|"completed"|"interrupted"|"failed"; error?: PublicError; retryable: boolean };
```

`entry/updated` 携带 `{entryId, appendText}`（文本流快速路径）或 `{entryId, patch: JsonPatch[]}`。

### 9.3 Tier 1 / Tier 2

| 族 | 方法 / 通知 |
|---|---|
| 会话 | `session/{list,read,resume,continue,attach,fork,rename,archive,delete,stop,background,takeover,share,unshare}`；通知 `session/updated`、`session/holderChanged` |
| 历史 | `history/list`、`history/rewind/preview`、`history/rewind`、`history/compact`、`history/clear`；通知 `history/compacted`、`history/cleared` |
| 回合 | `turn/steer`、`turn/retry`；通知 `turn/retrying` |
| 队列 | `queue/{enqueue,remove,replace,steer,resume}`、`queue/edit/{start,save,cancel}`；通知 `queue/updated` |
| 智能体 / 模型 / 审批 | `agents/list`、`session/agent/set`、`models/list`、`session/model/set`、`approvals/policy/set`、`approvals/remembered/{list,revoke}` |
| 统计 | 通知 `session/stats` |
| Shell 与补全 | `shell/run`、`shell/interrupt`、`completion/query` |
| 工作区 | `workspace/trust/{status,decide}`、`workspace/worktrees/{list,remove}` |
| 子智能体 | 通知 `subagent/updated`、`subagents/{read,wait,interrupt}` |
| 任务 | 通知 `tasks/todo`、`goal/{set,clear}`、`background/{list,output,stop}` |
| 产物 | `artifacts/{list,refresh,markViewed}`；通知 `artifacts/updated` |
| 配置 | `config/schema`、`config/read`、`config/write`（JSON Patch） |
| 资源 | `resource/read` |
| 客户端工具（S→C） | `client/fs/{read,write}`、`client/terminal/{create,output,wait,kill}`、`client/browser/open`、`client/clipboard/write`、`client/secrets/{get,set,delete}` |
| 语音 | `voice/transcribe`、`voice/narrate`；通知 `voice/audio` |
| 更新 | `updates/check` |
| 审计 | `audit/list` |

---

## 10. 回调

先回送达确认，再单独提交语义结果：

```json
← {"id":"cb-1","method":"callback/call","params":{"sessionId":"s1","callbackId":"k9","kind":"approval","approval":{
     "tool":"bash","title":"Run `rm -rf build`","display":{"type":"terminal","command":"rm -rf build"},
     "options":[{"id":"allow_once","label":"Allow"},{"id":"allow_session","label":"Always this session","scope":"session"},{"id":"deny","label":"Deny"}]}}}
→ {"id":"cb-1","result":{"delivered":true}}
→ {"id":7,"method":"callback/result","params":{"sessionId":"s1","callbackId":"k9","choice":"allow_session"}}
```

kind：`approval`、`question`、`input`、`confirm`、`form`、`open_url`。只发送客户端声明过的 kind。共享模式下只投递给持有者；接管后改投新持有者；没有持有者时保持挂起。

---

## 11. 认证

### 11.1 两个面

```mermaid
flowchart LR
  T["agere-tui"] -- "① 传输认证（hello.auth）" --> A["Agent 服务"]
  A -- "② 上游认证（auth/*）" --> P["模型提供商 / SaaS / 插件服务"]
```

### 11.2 传输认证（agere-auth）

| 传输 | 方式 |
|---|---|
| stdio / inproc | 无 |
| uds / pipe | `peer`（§7.5） |
| 本机 TCP | `token` 文件（权限 0600） |
| tcp+tls / wss | `bearer` 或 `mtls`；收到 `auth_denied.login` 后走 OAuth 2.1 Device Code 或 PKCE + 回环回调；token 按 Agent 配置存放在 OS keyring（macOS Keychain / Secret Service / Windows Credential Manager），自动刷新 |

### 11.3 上游认证（服务端驱动）

```ts
type AuthState = { state: "authenticated"|"required"|"expired"|"none";
  account?: { id: string; displayName: string; organization?: string; plan?: string };
  providers?: ProviderAuth[] };
type ProviderAuth = { id: string; label: string; state: "ok"|"missing"|"invalid"|"expired"; methods: AuthMethod[] };
type AuthMethod =
  | { type: "api_key"; envVar?: string; helpUrl?: string; validate?: boolean; placeholder?: string }
  | { type: "oauth_device" } | { type: "oauth_browser"; loopback?: boolean }
  | { type: "external"; command?: string; description: string }
  | { type: "form"; schema: JSONSchema };
```

| 方法 | 说明 |
|---|---|
| `auth/status`、通知 `auth/updated` | 读取或推送认证状态 |
| `auth/login {providerId, method, input?}` → `{flowId}` | 发起登录 |
| 通知 `auth/flow {flowId, step: show_code\|open_url\|waiting\|need_input\|done\|failed, …}` | 登录进度 |
| `auth/flow/submit`、`auth/flow/cancel`、`auth/logout` | 提交 / 取消 / 登出 |
| 错误 `auth_required {ProviderAuth}` | 任何请求都可能触发，TUI 收到后直接进入登录流程 |

凭证默认由 Agent 持有。`client/secrets` 只有在 Agent 声明 `clientSecrets` 并且用户授权时才启用，每次读取都要确认，默认关闭。远程模式下上游凭证按 principal 隔离。

---

## 12. Onboarding

| 方法 | 说明 |
|---|---|
| `onboarding/start {reason: first_run\|auth_required\|setup}` | 返回 `{flowId, step}` |
| `onboarding/submit {flowId, stepId, value}` | 返回下一步 `step`，或 `{done, summary, warnings}` |
| `onboarding/back`、`onboarding/cancel` | 上一步 / 取消 |

```ts
type OnboardingStep = { id: string; title?: string; body?: string; progress?: [number, number]; skippable?: boolean;
  view:
    | { type: "welcome"; animateText?: string }
    | { type: "choice"; options: { id: string; label: string; description?: string; recommended?: boolean }[]; multi?: boolean }
    | { type: "input"; secret?: boolean; placeholder?: string; validate?: "server"|"none"; pattern?: string }
    | { type: "form"; schema: JSONSchema; uiSchema?: object }
    | { type: "auth"; providerId: string; method: AuthMethod }
    | { type: "client"; builtin: "theme"|"keybindings"|"terminal_setup" }
    | { type: "info"; level: "info"|"warning"|"success" } };
```

- `client` 类步骤由 TUI 自己完成，结果存在本地配置中，然后回 `{ok:true}`。
- 先渲染首帧，再调用 `onboarding/start`；完成后服务端推送 `auth/updated`，TUI 在同一连接上直接进入主界面。
- 本机模式下 Onboarding 走私有服务；远程模式下在远程连接上直接进行（凭证按 principal 隔离）。
- `agere-tui --setup` 等价于 `onboarding/start {reason:"setup"}`。

---

## 13. 遥测、诊断与反馈

```json
"telemetry": { "consent":"granted"|"denied"|"unknown", "consentPrompt":{"title","body","learnMoreUrl"},
  "events":["tui.*","-tui.keystroke.*"], "sampling":{"tui.render.slow_frame":0.1},
  "crashReports":{"mode":"server"|"otlp"|"off","otlpEndpoint":"…"} }
```

| 方法 | 说明 |
|---|---|
| `telemetry/record`、`telemetry/recordBatch` | 发送事件（通知）；客户端队列上限 64 条，满了就丢；退出时批量冲刷 |
| `telemetry/consent {value}` | 用户修改是否同意，由服务端持久化 |
| `diagnostics/crash {report}` | panic 时先写到本地文件，下次启动再上报 |
| `diagnostics/logs/read {cursor}` | `/debug` 控制台 |
| `feedback/{shouldShow,record,submit}` | 反馈 |

标准事件（`tui.*`）：`session.started/ended`、`command.used`、`approval.decided`、`turn.interrupted`、`picker.opened`、`render.slow_frame`、`startup`（`firstDrawMs`、`transport`、`sharingMode`、`fallbackReason`）、`takeover.requested/decided`、`error.shown`。
**隐私规则**：属性里只允许出现枚举值、计数和耗时。**TUI 不内置任何埋点或崩溃上报 SDK**。

---

## 14. 通用扩展原语

### 14.1 Command：动态斜杠命令

```json
{"commands":[{"name":"deploy","aliases":["ship"],"description":"Deploy current branch","arguments":"<env>",
  "sideChannel":false,"waitsForJobs":false,"dropsQueue":false,"category":"ops","argSchema":{…},
  "completion":"server","access":"write","hint":"Tip: /deploy staging"}]}
→ command/execute {sessionId, name, args}
← {type:"message", markdown} | {type:"open", target:{catalog}} | {type:"prompt", input} | {type:"none"}
```

命令列表变化时通知 `commands/updated`。TUI 内置的命令：`/help /theme /vim /copy /keybindings /debug /quit /clear /resume /model /config /sessions /takeover /share`。

### 14.2 Form

JSON Schema 2020-12 子集，加上 `uiSchema`（`secret`、`multiline`、`help`、`order`）。Onboarding、`/config`、回调里的 `form`、Catalog 动作参数、Command 参数都用同一个渲染器。

### 14.3 Catalog

```ts
type CatalogDescriptor = { id: string; title: string; command?: string; searchable: boolean; groups?: string[]; emptyText?: string };
type CatalogItem = { id: string; title: string; subtitle?: string; group?: string;
  status?: { label: string; tone: "ok"|"warn"|"error"|"muted"|"accent" }; badges?: string[];
  detail?: { markdown?: string; fields?: [string, string][] }; actions: CatalogAction[] };
type CatalogAction = { id: string; label: string; key?: string; kind?: "toggle"|"primary"|"danger";
  confirm?: string; form?: JSONSchema; opensAuth?: string; access?: "read"|"write" };
// catalogs/list、catalogs/read、catalogs/action、通知 catalogs/updated
```

### 14.4 Panel

`slot: status_left | status_right | sidebar | above_input | tab`，内容可以是 `text`、`markdown`、`gauge`、`items`，`onActivate` 指定激活后的动作；通知 `panels/updated`；每个槽位的数量和刷新频率都有上限。

### 14.5 Notice

通知 `notice {id, level, message, markdown?, actions?, ttlMs?}`。

---

## 15. 错误码

| code | TUI 行为 |
|---|---|
| `invalid_params` / -32602 | 记日志，显示通用错误 |
| `not_found` | 刷新对应列表 |
| `conflict` | 重新读状态 |
| `stale_turn {activeTurnId}` | 更新目标回合 |
| `stale_cursor` | `session/read` 整体替换 |
| `auth_required {ProviderAuth}` | 进入登录流程 |
| `forbidden {reason: not_holder\|acl, holder?}` | 切到只读，并提示可以 `/takeover` |
| `session_parked` | 提示接管 |
| `unsupported` | 隐藏入口 |
| `rate_limited {retryAfterMs}` | 倒计时 |
| `frame_too_large` | 改用 ResourceRef |
| `callback_closed` | 关闭对话框 |
| `internal` | 显示，并提供 `/debug` 入口 |

---

## 16. JSONL

1. **线协议**：NDJSON。
2. **录制 / 回放 `*.atp.jsonl`**：第一行是文件头 `{"atpRecord":1, agent, client, startedAt, terminal, sharing}`，之后每行 `{"t":ms,"dir":"c2s"|"s2c"|"input","msg"|"key":…}`；录制时自动脱敏；回放时冻结时钟；同一格式也是 e2e 和一致性测试的夹具。
3. **无头输出**：`agere-tui -p "…" --output jsonl`。

---

## 17. TUI 侧的约定

**本地配置** `~/.config/agere-tui/config.toml`：主题、快捷键、vim、鼠标、通知、图片协议、品牌覆盖。不保存会话、凭证或 Agent 业务配置（例外：传输 token 存放在 keyring）。

**架构规则**（写进 `spec/adr`，clippy 和 CI 检查；沿用迁入代码中已经被验证过的规则）
- `Action → reduce(&mut Store) → Vec<Effect>`：reducer 是纯函数，没有 I/O，不依赖终端库，不碰原始 JSON。
- 所有输入走一个有界事件通道；不使用 `Arc<Mutex<App>>`；用 `work::spawn` / `spawn_daemon` / `spawn_blocking` 统一启动异步任务（clippy 禁止直接调用 tokio 的 spawn）。
- 先绘首帧，再连接或拉起 Agent；用 RAII 保证所有退出路径都会恢复终端。
- Transcript 用虚拟窗口渲染；每个队列、缓存、日志都声明上限。
- 颜色只能在 `theme` 模块中定义；时间只能通过 `clock` 读取（回放时可冻结，e2e 中可推进）。
- 单个文件不超过 300 行代码；单元测试放在 `tests/units`，需要进程级隔离的放在 `tests/isolated`（nextest），渲染变化用 e2e 场景和 golden 覆盖。

---

## 18. 配套工具与治理

| 工具 | 说明 |
|---|---|
| Server SDK（rs / py / ts / go） | 实现 `on_turn(input, ctx)` 即可，约 50 行；`serve_shared(...)` 开箱获得本机共享；`serve_remote(...)` 开箱获得 wss、OIDC 校验、ACL、审计和限流的骨架 |
| `agere-tui doctor` | 检查握手、流式输出、中断、审批、resync、超大帧、未知字段、共享模式下的选主、持有者权限、接管、ACL，输出 Tier 0/1/2 + Sharing + Remote 一致性报告 |
| `conformance/` | 与语言无关的场景，SDK 和第三方 Agent 都可接入 CI |
| `agere-tui --mock-server` | 内置假 Agent，演示所有能力 |
| `agere-acp-bridge` | 把 ACP Agent 桥接到 ATP（Tier 0/1） |

**项目 ADR**（`spec/adr/`）：0001 架构原则；0002 thin client 边界；0003 传输与分帧；0004 状态模型；0005 能力协商与版本；0006 本机共享服务；0007 远程多用户安全模型；0008 认证的两个面；0009 Onboarding；0010 遥测与隐私；0011 声明式 UI 原语；0012 TUI 单向数据流与资源上限；0013 迁入代码的许可与来源。

**治理**：协议变更走 RFC，需要两位维护者批准，并补齐一致性测试用例；每次发布前必须通过 `conformance/` 和 `e2e/`。

---

## 19. 迁移：从现有 Rust TUI 全部迁入

### 19.1 迁入范围（源仓库盘点）

| 来源 | 规模 | 去向 |
|---|---|---|
| Rust TUI 源码（`src/`，216 个模块和目录） | 约 13.7 万行 Rust | 拆分到 `crates/*`（§19.3） |
| `src/bin/replay.rs` + `replay/` | 回放二进制 | `agere-tui-replay` |
| `tests/`（`units`、`isolated`、集成测试） | — | 跟着模块一起迁到各 crate 的 `tests/` |
| `vendor/crossterm` + 补丁说明 | crossterm 0.29.0 + modifyOtherKeys 补丁 | `vendor/crossterm`，补丁说明改名为 `PATCHES.md` |
| `build.rs`（编译 vendored miniaudio）、`clippy.toml`、`.config/nextest.toml` | — | `agere-tui-voice/build.rs`、仓库根目录 |
| e2e harness（Python + pyte/rich，123 个场景、120 组 golden、fixture） | — | `e2e/`；fixture 转换成 `.atp.jsonl` |

### 19.2 迁入方法

1. 用 `git filter-repo` 从源仓库**保留历史**抽出 Rust TUI 目录、e2e harness 和相关的 vendored 测试；路径重写到新仓库布局；提交信息里的内部工单号统一脱敏。
2. 第一个提交保持**原样可编译**（单一 crate），CI 跑原有测试，并以源仓库的 app server 作为测试后端，**建立行为基线**。
3. 后续每一步重构都必须保持 golden 不变（品牌相关的 golden 在 M2 统一重新生成一次）。

### 19.3 模块去向表

| 现有模块（源 `src/`） | 目标 crate | 处理方式 |
|---|---|---|
| `server/types`、`server/proto_*`、`server/effect*`、`server/images` | `agere-protocol` | 重命名为 ATP 方法和类型；补上 schemars；从中生成 schema |
| `server/{process,connect,frames,lines,reader,pending,child,stderr,signal,deadline,windows_job}` | `agere-transport` | 抽出 `MessageStream`；stdio 和子进程管理变成通用实现；新增 tcp+tls、ws、inproc |
| `server/{multiplex,callback,request_error}`、`resync`、`resync_backend` | `agere-client` | 能力表、seq/去重/resync、回调路由 |
| `shared_server`、`server/proto_holder` | `agere-shared` | 加入 `agentId`；`agereHello` 改为 `atpHello`；运行目录 / 注册表 / 环境变量全部参数化 |
| `replay`、`replay_fence`、`bin/replay` | `agere-transport::replay` + `agere-tui-replay` | 文件格式改为 `.atp.jsonl` |
| `app`、`event_handler`、`event_loop`、`ui_event`、`focus`、`input`、`input_modes`、`keymap`、`key_burst`、`clock`、`work`、`background_work`、`channels`、`session_state`、`session_nav`、`quit_manager`、`message_queue` | `agere-tui-core` | 去掉其中的终端类型依赖（移到 term 层） |
| `chat_input`、`composer_*`、`edit_history`、`long_paste`、`collapsed_pastes`、`paste_*`、`typeahead`、`vim`、`reverse_search`、`search_field`、`list_nav`、`option_list` | `agere-tui-core`（状态）+ `widgets`（渲染） | 原样迁入 |
| `transcript`、`transcript_keys`、`transcript_search`、`display_content`、`code_preview`、`inline_images`、`image_placeholders`、`wide_cells`、`selection`、`mouse`、`pointer`、`hover`、`ui/*` | `agere-tui-widgets` | `ui/theme/fixed` 去掉品牌色，改为品牌 token |
| `terminal`、`terminal_*`、`tty_query`、`tmux`、`tmux_hint`、`theme_detection`、`clipboard`、`external_editor`、`external_url`、`job_control`、`platform`、`utils` | `agere-tui-term` | 原样迁入 |
| `approval`、`question_app`、`question_input` | widgets + core | 改为通用的回调渲染（§10） |
| `commands/*`、`completion_manager`、`mentions`、`dir_complete`、`dir_completion` | core + widgets | 命令表改为"内置命令 + 服务端下发"（§14.1）；补全改为 `completion/query` |
| `mcp`、`mcp_command`、`mcp_oauth`、`connector_auth`、`skills_browser`、`skill`、`plugins`、`plugin_mention`、`loops`、`hooks`、`trust_folders`、`trusted_folders`、`storage_panel`、`artifacts`、`artifacts_modal`、`tasks_panel`、`agents`、`subagents` | widgets（Catalog 组件） | **合并成通用 Catalog**：先把其中的交互抽成通用组件，再删除各专用模块；业务逻辑移到 Agent 侧 |
| `config_command`、`config_edit`、`config_fields`、`config_write`、`proxy_setup`、`log_level_picker` | widgets（Form 组件） | 合并成通用 Form + `config/*` |
| `model_picker`、`model_selection`、`thinking_picker`、`mode_picker`、`model_enforcement` | widgets | 改为 `models/list`、`agents/list` 驱动的通用选择器 |
| `theme_picker`、`trust_gate`、`worktree*`、`cwd`、`terminal_cwd` | core + widgets | 主题选择保留为客户端内置；其余改为 `workspace/*` 能力 |
| `context_app`、`usage_gauge`、`rail`、`tab_bar`、`goal`、`todo_tracker`、`turn_summary`、`notices`、`hints`、`user_hints` | widgets（Panel / Notice） | 改为通用 Panel 和 Notice；提示目录由服务端下发，外加客户端内置的提示 |
| `sessions_page`、`rewind`、`branch_app`、`older_history`、`program_resume`、`session_exit` | widgets | 改为 `session/*`、`history/*` 的通用页面 |
| `setup/*`（wizard、auth、boot、preloop、rounds）、`credentials`、`provider_key`、`oidc_migration`、`logout_command` | widgets（Onboarding 渲染）+ `agere-auth` | **重写成服务端驱动的流程**（§11～§12）；删除客户端直接写凭证和 provider 专属逻辑；keyring 只保留给传输 token |
| `telemetry/*`、`feedback`、Sentry 依赖 | core | 改为 `telemetry/*`、`diagnostics/*`；**删除 sentry 依赖**；install / environment 元数据由服务端负责 |
| `debug_console` | widgets | 保留，数据来自 `diagnostics/logs/read` 和本地 stderr |
| `whats_new`、`release_notes`、`update_flow`、`update_notifier`、`update_prompt` | widgets | 改为 `updates/check` + Notice；删除客户端直接发起的网络请求 |
| `voice`、`voice_app`、`audio_device`、`audio_player`、`narrator_manager`、`tts` | `agere-tui-voice` | 可选 feature；`voice/*` 能力 |
| `headless*`、`run_export`、`run_server` | `agere-tui`（bin） | 无头模式 + `--output jsonl` |
| `agent_socket` | — | 删除，用 `--connect unix://…` 替代 |
| `cli`、`invocation`、`startup*`、`post_ready`、`program_status`、`child_env`、`config`、`observability` | `agere-tui`（bin） | 参数和环境变量统一改为 `AGERE_*`；Agent 注册表 |
| `telemetry/install`、`environment` | — | 删除（由服务端负责） |

### 19.4 解耦清单（M2 完成时 CI 检查必须全部为零）

| 项 | 检查方式 |
|---|---|
| 品牌字符串（原产品名、欢迎语、链接） | 用 `rg` 黑名单词表，CI 检查 |
| 品牌色字面量 | 只允许出现在 `theme`；默认主题保持中性 |
| `AGERE_*` 环境变量、`AGERE_HOME`、`.agere` 路径 | `rg` 检查；全部改为 `AGERE_*` 或 Agent 配置 |
| 写死的后端启动方式（`uv`、特定 app server 命令、Python 解释器探测） | 删除；改为 Agent 注册表中的 `command` |
| `sentry`、直接 HTTP 调用（`reqwest`，传输 OAuth 除外） | `cargo deny` 禁止依赖；`reqwest` 只允许 `agere-auth` 使用 |
| 提供商专属的认证（OIDC 迁移、特定 provider 的 key 名） | 删除，改走 `auth/*` |
| 内部工单号、内部 URL | 用 `rg` 黑名单 |
| 写死的业务模块（MCP / 技能 / 插件 / 定时任务等） | 只能以 Catalog 配置的形式存在于示例 Agent 中 |
| e2e fixture 依赖源仓库的 app server | 改为 `.atp.jsonl` + `--mock-server` |

---

## 20. 路线图

```mermaid
flowchart LR
  M0["M0：建仓库、MIT 改许可授权、filter-repo 迁入、原样可编译并建立基线"] --> M1["M1：机械拆成多个 crate（protocol / transport / client / shared / core / term / widgets / voice / bin / replay），行为和 golden 不变"]
  M1 --> M2["M2：解耦：品牌、环境变量、启动方式、遥测、网络调用；ATP 方法改名；fixture 改为 .atp.jsonl；解耦清单检查全部为零"]
  M2 --> M3["M3：通用原语：Command / Form / Catalog / Panel / Notice，合并并删除专用模块"]
  M3 --> M4["M4：auth / onboarding / telemetry / diagnostics 改为服务端驱动；agere-auth"]
  M4 --> M5["M5：本机共享服务通用化（agere-shared + 服务端 SDK）+ 观察和接管"]
  M5 --> M6["M6：远程：tcp+tls / wss、OIDC、ACL、审计、限流、隔离要求"]
  M6 --> M7["M7：SDK（rs / py / ts / go）、doctor、一致性测试、ACP 桥接、文档和示例"]
  M7 --> R["发布前审查（§21）→ ATP v1 / agere-tui 1.0"]
```

M1 和 M2 之间可以并行推进 SDK 代码生成（schema 稳定后就能开始）。

---

## 21. v1 发布前必须满足的条件

- [ ] 许可：迁入代码拿到改为 MIT 的书面授权，或按 Apache-2.0 正确标注（§2.4）；`cargo deny` 许可检查通过。
- [ ] 解耦清单（§19.4）检查全部为零。
- [ ] `conformance/` 全部通过：Rust、Python、TS、Go 四个 SDK + `--mock-server`。
- [ ] `e2e/` 全部 golden 通过（迁入的 123 个场景 + 新增的共享 / 远程 / 原语场景）。
- [ ] **远程多用户共享的外部安全评审**（身份、ACL、隔离、客户端工具、审计、限流、TLS / WebSocket）。
- [ ] 本机共享服务的会合键测试向量在三个平台上都通过。
- [ ] 性能基线：首帧 ≤ 50ms（本机）；10 万条 entry 的会话中滚动和打字 p99 ≤ 16ms。
- [ ] 文档：接入指南、能力矩阵、协议参考（由 schema 生成）、安全模型。

---

## 22. 待确认问题

1. **改许可授权**：谁负责向源代码的版权方取得 Apache-2.0 → MIT 的书面授权？拿到之前，是否接受迁入文件暂时保留 Apache-2.0 头？
2. **SDK 范围**：Go SDK 是否必须进 v1（本文按四个 SDK 都进 v1 来规划）？
3. **e2e harness 语言**：是否保留现有的 Python（pyte + rich）harness，还是改用 Rust 实现、去掉 Python 依赖？
4. **包名占用**：需要确认 crates.io 的 `agere-*`、npm 的 `@agere`、PyPI 的 `agere-server` 是否可用。
