# ATP 线协议

本文是 `agere-tui` 与 agent 后端之间的**线上契约**。客户端会发出的字节、会读取的字段,都以这里为准;类型的唯一出处是 `crates/agere-protocol/src/`。

协议有两个命名空间,不要混用:

| 命名空间 | 位置 | 内容 | 状态 |
| :--- | :--- | :--- | :--- |
| `protocol::*` | `protocol/proto_*.rs`、`protocol/types.rs` | 实际运行的 JSON-RPC 方法、通知、条目与回调 | 已接线 |
| `atp::*` | `atp.rs` | 供应商中立扩展:白标、能力协商、声明式 UI、`atpHello` | 仅 `atpHello` 已接线,见 §15 |

---

## 1. 概览与兼容策略

- **编码**:JSON-RPC 2.0,UTF-8,NDJSON 分帧。
- **方向**:客户端发请求(`id` 非空);服务端推通知(`id` 为空);服务端也可以**反向请求**客户端,唯一的例子是 `callback/call`。
- **规模**:客户端方法 117 个、通知 28 个、服务端反向请求 1 个。重算方法见 [README.md 维护约定](README.md#维护约定)。
- **命名**:请求与通知参数一律 `camelCase`;枚举值一律 `snake_case`(`approve_for_session`、`in_progress`、`end_turn`)。
- **`id` 必须是整数**:两个方向的 JSON-RPC `id` 都是 `u64`。带字符串 `id` 的帧会被客户端当作无法解析而**整帧丢弃**,表现为"服务端发了请求但客户端毫无反应"。

### 1.1 没有版本号,靠"全部可选"

协议**没有**版本协商字段。兼容策略是:每个读取点都带默认值,旧服务端少发字段不会解析失败(代码注释里称 ADR 0014)。由此推出三条对接规则:

| 规则 | 对服务端的要求 |
| :--- | :--- |
| 字段可缺省 | 不知道的字段直接不发,不要发 `null` 以外的占位值 |
| 新字段可加 | 客户端忽略未知字段,可以随时加 |
| **顺序不可缺省** | `eventId` 与 `sessionId` 是少数没有默认值的字段,缺了界面就停 |

三条反序列化辅助函数值得知道,排障时会遇到:

| helper | 行为 |
| :--- | :--- |
| `lenient` | 单个元素解析失败不拖垮整个数组 |
| `lenient_opt` | 同上,且 `null` 当作"未发送" |
| `null_default` | `null` 当作默认值,而不是错误 |

---

## 2. 传输矩阵

| 传输 | 触发 | 分帧 | 握手 | 鉴权 | feature |
| :--- | :--- | :--- | :--- | :--- | :--- |
| stdio 子进程 | 默认 / `--server-cmd` | `\n` | `initialize` | 无 | `client` |
| Unix socket | `--connect unix:///path.sock` | `\n` | `initialize` | 无,靠文件权限 | `client` |
| 回环 TCP | `--connect tcp://127.0.0.1:PORT` | `\n` | `initialize` | 无;非回环被拒绝 | `client` |
| WebSocket | `--connect wss://host/path`(或回环 `ws://`) | 一条 WS 文本帧 = 一帧 | `atpHello` 然后 `initialize` | `Authorization: Bearer` | `remote` |
| 进程内 | `InProcTransport::pair()`、`--mock-server` | 内存消息 | `initialize` | 无 | `client` |
| 重放 | `agere-tui-replay` | `\n` | `initialize` | 无 | `client` |

`wss://` 的 Upgrade 必须带 `Sec-WebSocket-Protocol: atp.v1`。Bearer token 来源优先级:`--connect` 携带的显式 token → `agents.toml` 的 `auth_token` / `auth_env` → 环境变量 `AGERE_AUTH_TOKEN`。

---

## 3. 帧规则

| 规则 | 值 |
| :--- | :--- |
| 单帧上限 | 8 MiB(`MAX_FRAME_BYTES`),超限即连接错误 |
| 读积压上限 | 8 MiB(`BACKLOG_MAX_BYTES`),超出判失败 |
| 待处理通知 | 512 条,满了暂停读取 |
| 行终止与刷新 | `\n`,写端立即 flush |
| stdio 的 stdout | **只允许** JSON 帧;日志、进度条、ANSI、banner 一律禁止 |
| stdio 的 stderr | 诊断输出,客户端单独采集 |
| 一次性请求超时 | 30 s |
| 重同步读超时 | 10 s,最多重试一次 |

`stdout` 纪律是接入失败的头号原因:一次 `print("ready")` 就会让后续帧全部错位。

---

## 4. 握手

### 4.1 `initialize` / `initialized`

```json
{
  "jsonrpc": "2.0", "id": 1, "method": "initialize",
  "params": {
    "clientInfo": {
      "name": "agere_tui",
      "entrypoint": "cli",
      "version": "0.0.1",
      "title": "Agere Rust",
      "terminalEmulator": "ghostty"
    },
    "capabilities": {
      "callbackKinds": ["approval", "user_input"],
      "clientTools": [],
      "disabledNotifications": [],
      "childSessionEvents": true
    }
  }
}
```

| 请求字段 | 必填 | 说明 |
| :--- | :--- | :--- |
| `clientInfo.name` | 是 | 固定 `agere_tui`(服务端遥测的 `client_name`) |
| `clientInfo.entrypoint` | 否 | `cli`、`programmatic`(无头)、`acp` |
| `clientInfo.version` | 是 | 客户端版本 |
| `clientInfo.terminalEmulator` | 是 | 探测到的宿主终端 |
| `capabilities.callbackKinds` | 是 | 客户端**会应答**的回调种类;服务端只应发起列表内的 |
| `capabilities.disabledNotifications` | 否 | 要求服务端不要发的通知 |
| `capabilities.childSessionEvents` | 否 | 是否接收子会话事件,缺省省略 |

应答示例,客户端只读四个字段:

```json
{
  "jsonrpc": "2.0", "id": 1,
  "result": {
    "protocolVersion": 1,
    "serverInfo": { "name": "my-agent", "version": "0.4.0" },
    "processId": 84213,
    "shellCommandSyntax": "posix",
    "cliAuthMechanism": "api_key"
  }
}
```

| 应答字段 | 用途 | 缺失时 |
| :--- | :--- | :--- |
| `serverInfo.version` | 状态栏显示 | 回退到客户端版本 |
| `processId` | 区分自己的租约 | 无租约豁免 |
| `shellCommandSyntax` | `posix` / `powershell` | 按 posix |
| `cliAuthMechanism` | 凭证提示 | 不加提示 |

客户端随后发通知 `initialized`(`params: {}`)。**一条连接上 `initialize` 只能调一次**,服务端应当拒绝重复调用。

### 4.2 `atpHello`(仅 `wss://`)

WebSocket 上的第一帧不是 JSON-RPC:

```json
{
  "atpHello": 1, "agentId": "agere-tui", "build": "0.0.1", "intent": "connect",
  "clientPid": 42190,
  "auth": { "scheme": "bearer", "token": "eyJhbGci..." },
  "holdToken": null
}
```

| 字段 | 说明 |
| :--- | :--- |
| `atpHello` | 版本,固定 `1` |
| `intent` | `connect` / `status` / `stop` |
| `auth.scheme` | `none` / `peer` / `token` / `bearer` / `mtls`;未知值解析为 `unknown`,不报错 |
| `holdToken` | 会话持有权令牌,来自 `AGERE_HOLD_TOKEN` |

应答:`{ "atpHello": 1, "ok": true, "build": "1.0.0", "pid": 1001, "channel": "ch-9f2a", "error": null, "protocolVersions": [1] }`。`ok: false` 时 `error` 必须非空。

握手通过后才进入 §4.1。`channel` 与 `protocolVersions` 目前客户端不消费。

---

## 5. 请求方法目录

方法名常量在 `protocol/types.rs` 的 `method` 模块。按领域分组,标注实现优先级:**T0** 没有它界面不工作;**T1** 缺失时降级;**T2** 单一面板。

### 5.1 核心方法的参数与应答

先给最常用的几个完整形状,其余按名字索引。

**`session/start`**

```json
{
  "agentConfig": {
    "cwd": "/work/project", "agent": "default", "approvalPolicy": "accept-edits",
    "headless": false, "trustWorkspace": false, "workspaceRoots": [],
    "terminalKey": "xterm-256color"
  },
  "historyLimit": 200, "sessionOnly": true
}
```

`agentConfig` 的可选字段:`model` 不在这里(是顶层 `model` / `reasoningEffort`)、`autoApprove`、`enabledTools`、`disabledTools`、`maxTurns`、`maxPrice`、`maxSessionTokens`、`systemPrompt`、`worktree`(仅 `session/start` 接受)、`kind: "ephemeral"`(预热会话)、`sessionId`。

应答:`{ "state": PublicSessionState }`,形状见 §6。

**`session/resume`** / **`session/continue`**

```json
{ "sessionId": "s-1", "agentConfig": { "cwd": "/work/project" }, "historyLimit": 200 }
```

`continue` 不带 `sessionId`,由服务端挑本目录最近的会话。两者的 `agentConfig` 都**不含** `worktree`。应答同样是 `{ "state": ... }`。

**`session/turn/enqueue`**(交互主路径)

```json
{
  "idempotencyKey": "9f1c...",
  "sessionId": "s-1",
  "entries": [{
    "entryId": "u-1",
    "role": "user",
    "annotations": { "agere.userDisplayContent": { "text": "clean the build" } },
    "content": [{ "type": "text", "text": "clean the build" }]
  }]
}
```

应答:`{ "queueItemId": "q-7" }`。`entryId` 必须在用户消息的 `entry.id` 里回显。

**`turn/start`**(无头路径)

```json
{
  "idempotencyKey": null, "sessionId": "s-1", "injected": false,
  "clientUserMessageId": "u-1",
  "message": [{ "type": "text", "text": "explain this repo" }]
}
```

可选:`autoTitle`、`userDisplayContent`、`mentionStats`。应答:`{ "turn": { "id": "t-1" } }`。`injected: true` 时服务端不投影用户消息。

**`turn/interrupt`**:`{ "sessionId": "s-1", "expectedTurnId": "t-1" }`。

**`session/shellCommand`**:`{ "sessionId", "command", "cwd", "timeoutSeconds", "operationId", "action": "run" | "interrupt" }`。

**`callback/result`**:见 §11。

**`runtime/read`**:`{ "sessionId": "s-1" }` → `{ "runtime": RuntimeSnapshot }`,见 §12。

**`config/read`**:`{ "cwd": "/work/project" }` → `{ "config": ConfigView }`。

**`workspace/trust/status`** → `{ "trusted": true }` 或带 `details` 的未信任结构。

### 5.2 握手

| 级别 | 常量 | 方法 |
| :--- | :--- | :--- |
| T0 | `INITIALIZE` | `initialize` |
| T0 | `INITIALIZED`(通知) | `initialized` |

### 5.3 会话生命周期

| 级别 | 常量 | 方法 | 说明 |
| :--- | :--- | :--- | :--- |
| T0 | `SESSION_START` | `session/start` | 建会话,返回初始 `state` |
| T0 | `SESSION_STOP` | `session/stop` | 关会话;客户端可据此退出 |
| T1 | `SESSION_READ` | `session/read` | 全量读状态,重同步复用 |
| T1 | `SESSION_LIST` | `session/list` | `/resume`、`/sessions` |
| T1 | `SESSION_HISTORY_LIST` | `session/history/list` | 分页历史,`{items, nextCursor}` |
| T1 | `SESSION_RESUME` / `SESSION_CONTINUE` | `session/resume`、`session/continue` | `--resume`、`--continue` |
| T1 | `SESSION_RENAME` / `SESSION_RELOCATE` / `SESSION_ARCHIVE` | 同名 | `/rename`、`/cd`、归档 |
| T1 | `SESSION_MARK_AS_SEEN` | `session/markAsSeen` | 已读标记 |
| T1 | `SESSION_HISTORY_CLEAR` | `session/history/clear` | `/clear` |
| T1 | `SESSION_COMPACT` | `session/compact` | `/compact` |
| T1 | `SESSION_FORK` | `session/fork` | `/branch`、`/fork` |
| T1 | `SESSION_REWIND_READ` / `SESSION_REWIND` / `SESSION_REWIND_SUMMARIZE` | `session/rewind*` | `/rewind` |
| T1 | `SESSION_AGENT_UPDATE` / `SESSION_APPROVAL_POLICY_UPDATE` | 同名 | `/agent`、审批策略 |
| T1 | `SESSION_SHELL_COMMAND` | `session/shellCommand` | `!` 命令 |
| T1 | `SESSION_LEASE_SUBSCRIBE` | `session/lease/subscribe` | 会话租约,防两个终端抢同一会话 |
| T1 | `SESSION_READY_WAIT` | `session/ready/wait` | 引擎就绪等待 |
| T2 | `SESSION_SUBAGENTS_WAIT` / `_INTERRUPT` / `_READ` | `session/subagents/*` | 子代理控制 |
| T2 | `SESSION_LOG_READ` / `SESSION_CONTEXT_READ` | `session/log/read`、`session/context/read` | `/log`、`/context` |
| T2 | `BACKGROUND_PROCESS_STOP` / `_OUTPUT` | `session/backgroundProcess/*` | 后台进程面板 |

### 5.4 回合与队列

| 级别 | 常量 | 方法 |
| :--- | :--- | :--- |
| T0 | `TURN_ENQUEUE` | `session/turn/enqueue` |
| T0 | `TURN_START` | `turn/start` |
| T0 | `TURN_INTERRUPT` | `turn/interrupt` |
| T1 | `TURN_QUEUE_REMOVE` / `_REPLACE` / `_STEER` / `_RESUME` | `session/turn/queue/*` |
| T1 | `TURN_QUEUE_EDIT_START` / `_SAVE` / `_CANCEL` / `_ABANDON` | `session/turn/queue/edit/*` |

队列编辑是"持有-释放"协议:`edit/start` 锁住条目 → `edit/save`(带新内容释放)/ `edit/cancel`(不改释放)/ `edit/abandon`(丢弃并暂停队列)。四个动作必须成对。

`steer` 的参数是 `{ sessionId, queueItemId, expectedTurnId }`:把一条已接受的队列项原子地转入活动回合。

### 5.5 运行时与配置

| 级别 | 常量 | 方法 |
| :--- | :--- | :--- |
| T0 | `RUNTIME_READ`、`CONFIG_READ` | `runtime/read`、`config/read` |
| T1 | `CONFIG_EFFECTIVE_READ`、`CONFIG_FIELDS_READ`、`CONFIG_SCHEMA` | `config/effective/read`、`config/fields/read`、`config/schema` |
| T1 | `CONFIG_WRITE`、`CONFIG_MODEL_WRITE`、`CONFIG_RELOAD` | 持久化设置 |
| T2 | `CONFIG_PROXY_READ`、`CONFIG_PROXY_WRITE` | `/proxy-setup` |

### 5.6 工作区与信任

| 级别 | 常量 | 方法 |
| :--- | :--- | :--- |
| T0 | `WORKSPACE_TRUST_STATUS` | `workspace/trust/status` |
| T1 | `WORKSPACE_TRUST_DECISION`、`WORKSPACE_TRUST_UNTRUSTED_CONFIG` | 信任闸门 |
| T1 | `WORKSPACE_TRUST_FOLDERS_LIST` / `_UPDATE` / `_INSPECT` / `_ADD` | `/trusted-folders` |
| T1 | `WORKSPACE_PROMPT_PREPARE`、`WORKSPACE_WORKTREE_REMOVE` | 提示预处理、worktree 清理 |
| T2 | `PROJECTS_LIST` | `/sessions` 的项目分组 |

### 5.7 扩展与长尾

| 级别 | 常量 | 方法 |
| :--- | :--- | :--- |
| T2 | `HOOKS_LIST` / `_SAVE` / `_DELETE` | `hooks/*` |
| T2 | `MCP_READ` / `_REFRESH` / `_TOGGLE` / `_ADD` / `_REMOVE` / `_LOGIN` / `_LOGOUT` | `mcp_catalog/*` |
| T2 | `CONNECTOR_CATALOG_READ` / `_REFRESH` / `_TOGGLE` / `_CONNECT`、`CONNECTOR_AUTH_READ`、`CONNECTOR_REFRESH` | `connector_catalog/*`、`connectors/*` |
| T2 | `PLUGIN_CATALOG_READ`、`PLUGIN_RELOAD`、`PLUGINS_LOCAL_LIST`、`PLUGINS_LOCAL_SET_ENABLED` | `plugin_catalog/read`、`plugins/local/*` |
| T2 | `SKILLS_INSTALLED` / `_CATALOG` / `_VERSIONS` / `_DETAIL` / `_UPDATES` / `_IMPORT` / `_REMOVE` / `_SET_ENABLED` / `_DELETE_LOCAL` | `skills/*` |
| T2 | `LOOPS_CREATE` / `_UPDATE` / `_RUN` / `_DELETE` | `loops/*` |
| T2 | `GOAL_SET` / `GOAL_CLEAR` | `goal/*` |

### 5.8 账号、诊断、产物与存储

| 级别 | 常量 | 方法 |
| :--- | :--- | :--- |
| T2 | `IDENTITY_READ`、`ACCOUNT_READ`、`PROVIDER_AUTH_READ` | `/whoami`、`/status` |
| T2 | `SETUP_STATUS` / `_LOGOUT` / `_STORE_CREDENTIAL` / `_SUBMIT_CHOICES` | 首启向导 |
| T2 | `DIAGNOSTICS_LOGS_READ` | `/debug` |
| T2 | `ARTIFACTS_LIST` / `_SYNC` / `_MARK_VIEWED` | `/pr` |
| T2 | `STORAGE_USAGE_READ` / `_REFRESH`、`STORAGE_LEFTOVERS_CLEAN`、`STORAGE_SESSIONS_DELETE` | `/storage` |
| T2 | `FEEDBACK_SHOULD_SHOW` / `FEEDBACK_RECORD`、`TELEMETRY_RECORD`、`NARRATION_SUMMARIZE` | 反馈、遥测、语音摘要 |

未实现的方法应返回 JSON-RPC 错误或明确的空结果。回 `{}` 后静默成功会让客户端以为功能可用。

---

## 6. 会话状态与队列

`session/start` / `session/read` / `session/snapshot` 共享同一个 `state`:

```json
{
  "eventId": 412,
  "session": {
    "id": "s-1", "title": "Fix login", "cwd": "/work/project",
    "tokenUsage": { "inputTokens": 1200, "outputTokens": 340, "totalTokens": 1540 },
    "status": { "activeTurnId": null },
    "loops": []
  },
  "history": [ /* HistoryEntry,见 §9 */ ],
  "historyBeforeCursor": "e-100",
  "turns": [],
  "turnQueue": { "paused": false, "items": [] },
  "childSessions": [],
  "backgroundProcesses": [],
  "activeCallbacks": []
}
```

| 字段 | 必填 | 说明 |
| :--- | :--- | :--- |
| `eventId` | **是** | 当前事件水位,后续通知必须大于它 |
| `session.id` | **是** | 会话标识 |
| `history` | 否 | 最近 `historyLimit` 条 |
| `historyBeforeCursor` | 否 | 还有更早历史时的游标 |
| `turnQueue` | 否 | 队列真值 |
| `retrying` | 否 | 提供方重试中;`turn/retrying` 通知已废弃,以此为准 |
| `childSessions` | 否 | 子代理会话,按创建顺序 |
| `backgroundProcesses` | 否 | 后台进程 |
| `activeCallbacks` | 否 | 重连时仍待应答的回调 |

`turnQueue.items[]`:

```json
{ "id": "q-7", "entries": [{ "entryId": "u-9", "role": "user",
  "content": [{ "type": "text", "text": "then run tests" }], "annotations": {} }] }
```

队列的规则:

- `paused: true` 时服务端不自动提升下一条;客户端显示"已暂停"。
- 回合开始时 `turn/started.turn.queueItemId` 必须等于被提升项的 `id`,否则界面上的排队气泡无法移出。
- 用户正在编辑的条目由服务端持有(`edit/start`),期间客户端显示编辑态。

---

## 7. 通知契约

### 7.1 `eventId` 是唯一的顺序锚点

| 规则 | 后果 |
| :--- | :--- |
| 严格递增 | 按序应用 |
| 重复或倒退 | 判为重复,丢弃 |
| 跳号 | 触发 `session/read` 全量重同步 |
| 缺失 | 服务端被判不合规,界面不更新 |

### 7.2 会话路由

| 情形 | 客户端行为 |
| :--- | :--- |
| `sessionId` ≠ 当前会话 | 丢弃 |
| `session/compacted`、`session/contextCleared` 的 `oldSessionId` ≠ 当前会话 | 丢弃(上一代的迟到事件) |
| `/clear` 进行中 | 属于被替换会话的事件丢弃 |
| 启动阶段(`Starting`) | 除 `warning` / `error` 外暂存,就绪后应用 |
| 待审批队列已满(64) | **保留通知不 ack**,腾出容量后再应用 |

### 7.3 通知全表

| 常量 | method | params 关键字段 |
| :--- | :--- | :--- |
| `SESSION_SNAPSHOT` | `session/snapshot` | `{eventId, state}` |
| `SESSION_UPDATED` | `session/updated` | `{eventId, sessionId, patch}`,常用于标题、worktree、goal、loops |
| `HISTORY_ENTRY_ADDED` | `history/entryAdded` | `{eventId, sessionId, entry}` |
| `HISTORY_ENTRY_UPDATED` | `history/entryUpdated` | `{eventId, sessionId, entryId, patch}` |
| `TURN_STARTED` | `turn/started` | `{eventId, sessionId, turn:{id, status:"running", queueItemId?}}` |
| `TURN_COMPLETED` | `turn/completed` | `{eventId, sessionId, turn:{id, status, stopReason, finalAnswer, error?, skipReason?, rejectReason?, budgetStopReason?}}` |
| `TURN_QUEUE_UPDATED` | `turn/queueUpdated` | `{eventId, sessionId, queue:{paused, items}}` |
| `SESSION_STATS_UPDATED` | `session/statsUpdated` | `{eventId, sessionId, stats, contextWindow}` |
| `SESSION_COMPACTED` | `session/compacted` | `{eventId, oldSessionId, ...}` |
| `SESSION_CONTEXT_CLEARED` | `session/contextCleared` | `{eventId, oldSessionId, state}` |
| `CHILD_SESSION_UPDATED` | `session/childSessionUpdated` | `{childSession:{id, status, ...}}` |
| `RUNTIME_UPDATED` | `runtime/updated` | runtime 快照 |
| `WARNING` | `warning` | `{warning:{message, code?}}` |
| `ERROR` | `error` | `{error:{message}}` |
| `TURN_RETRYING` | `turn/retrying` | **已忽略**;以 `state.retrying` 为准 |
| `SESSION_LEASE_UPDATED` / `_ENDED` | `session/lease/*` | 租约变更 |
| `ARTIFACTS_CREATED` / `_UPDATED` | `artifacts/*` | `{artifact}` |
| `STORAGE_USAGE_UPDATED` | `storage/usageUpdated` | 存储用量 |
| `MCP_AUTH_URL` | `mcp_catalog/authUrl` | `{url}` |
| `MCP_AUTH_URL_LEGACY` | `mcp/authUrl` | 旧名,客户端吞掉 |
| `AGENT_SOCKET_ABORTED` | `agentSocket/aborted` | 子代理 socket 中止 |
| `CONNECTION_RESYNC` | `connection/resync` | 见 [architecture.md §8.4](architecture.md#84-断线重同步connectionresync) |
| `SERVER_DISCONNECTED` | `__server_disconnected` | 客户端内部合成 |
| `CALLBACK_RESULT_FAILED` | `__callback_result_failed` | 客户端内部合成 |
| `REPLAY_DRAINED` / `REPLAY_FENCE` | `replay/*` | 仅重放服务端 |

最小集合四条:`turn/started`、`history/entryAdded`、`history/entryUpdated`、`turn/completed`。

---

## 8. 回合生命周期

一次带工具调用与审批的完整回合,线上顺序如下(`C` 客户端,`S` 服务端):

```mermaid
sequenceDiagram
  participant C as agere-tui
  participant S as agent

  C->>S: session/turn/enqueue(entryId=u-1)
  S-->>C: { queueItemId: q-7 }
  S-->>C: turn/queueUpdated(items=[])
  S-->>C: history/entryAdded(user, id=u-1)
  S-->>C: turn/started(id=t-3, queueItemId=q-7)
  S-->>C: history/entryAdded(reasoning, in_progress)
  S-->>C: history/entryUpdated(patch: reasoning.text += ...)
  S-->>C: history/entryAdded(effect, in_progress)
  S->>C: callback/call(id=9001, approval, callbackId=cb-2)
  C-->>S: 响应 id=9001 {accepted: true}(传输层 ack)
  C->>S: callback/result(approve)(用户的决定)
  S-->>C: history/entryUpdated(effect → state.status=success)
  S-->>C: history/entryAdded(message assistant, in_progress)
  S-->>C: history/entryUpdated(patch: content/0/text += ...)
  S-->>C: history/entryUpdated(generationStatus=completed)
  S-->>C: turn/completed(status=completed, finalAnswer)
  S-->>C: session/statsUpdated
```

客户端侧对应的状态变化:

| 事件 | 界面 |
| :--- | :--- |
| `turn/started` | 状态栏进入"生成中",打开工具组 |
| `effect` 进入 | 工具行显示动词与目标,带脉冲 |
| `callback/call` | 弹审批框,焦点移到审批 |
| `callback/result` 发出 | 审批框关闭,工具行继续 |
| `entryUpdated` 文本追加 | 流式行追加,不重排全文 |
| `turn/completed` | 加载态结束,工具组收起,请求旁白摘要 |

### 8.1 中断

`turn/interrupt` 之后必须跟一条 `turn/completed` 且 `status: "interrupted"`。缺少它,客户端会一直显示"生成中"。被中断的回合如果已经有部分回答,客户端会挂一个中断标记条目(本地合成,服务端不发)。

### 8.2 失败

用 `turn/completed` 携带失败,而不是只发 `error` 通知:

```json
{ "turn": { "id": "t-3", "status": "failed",
            "error": { "code": "rate_limit", "message": "429 from provider" } } }
```

`stopReason` 客户端识别的值:`end_turn`(正常)、`limit`(回合数上限)、`length`(输出截断)。中断用 `status: "interrupted"` 表达,不用 `stopReason`。

`error.code` 的影响分两组。交互模式:`rate_limit` 触发用量刷新,`incomplete_stream` 在没有排队工作时自动续跑。无头模式把它映射成退出码(`headless/drive.rs::turn_error_outcome`):

| `error.code` | 退出码 |
| :--- | :--- |
| `invalid_api_key`、`invalid_model`、`pricing_unavailable` | 1(配置错误) |
| `context_too_long`、`response_too_long` | 3(长度) |
| `refusal` | 3(拒答,回答仍计入报告) |
| 其他 | 2(基础设施失败) |

---

## 9. 条目模型

`HistoryEntry` 按 `type` 判别:

| `type` | 结构 | 用途 |
| :--- | :--- | :--- |
| `message` | `MessageEntry` | 用户 / 助手消息 |
| `reasoning` | `ReasoningEntry` | 思考过程,字段 `text` |
| `effect` | `EffectEntry` | 工具调用与结果 |
| `callback` | `CallbackEntry` | 等待用户应答的交互项 |
| `checkpoint` | `CheckpointEntry` | 回滚点,字段 `kind`、`message` |
| `notice` | `NoticeEntry` | 条目级提示 |
| `agent_result` | `AgentResultEntry` | 子代理结果 |
| 未知 | `Unknown` | 不渲染,不崩溃 |

### 9.1 通用字段

| 字段 | 说明 |
| :--- | :--- |
| `id` | 条目 ID,patch 与选区都用它定位 |
| `turnId` | 所属回合 |
| `type` | 判别式 |
| `generationStatus` | `in_progress` / `completed`;流式条目**首帧必须带** |
| `detail.kind` | 子类型,如 `session_title_updated`、`compaction`、`hook_completed`、`scheduled_loop_fired` |

### 9.2 `message`

```json
{ "id": "a-4", "turnId": "t-3", "type": "message", "role": "assistant",
  "generationStatus": "in_progress",
  "content": [{ "type": "text", "text": "let me look" }] }
```

`content` 支持 `text` 与 `image`(`attachment: { uri, mediaType, altText }`);未知块类型跳过。`role` 缺省为 `assistant`。`source: "turn_steer"` 标记被转入活动回合的用户消息。

### 9.3 `effect`

分两半,流式阶段用 `detail`,结束阶段用 `state`:

| 字段 | 说明 |
| :--- | :--- |
| `toolCallId` | 工具调用 ID |
| `detail.display` | 进行中:`verb`、目标、进度文本 |
| `state.status` | `success` / `failed` / `declined` |
| `state.display.success` | 布尔结果,决定颜色 |
| `state.display.settledVerb` / `settledMessage` | 失败时覆盖文案 |
| `state.display.suffix` | 尾部补充(耗时、行数) |

客户端读取顺序固定为 `state.display` → `detail.display`,至少提供一个。

### 9.4 `detail.kind` 举例

`EntryDetail` 只有 `kind`、`title`、`hookName`、`display.statusText` 四个字段,客户端按 `kind` 分支。已识别的几个:

| `kind` | 含义 |
| :--- | :--- |
| `session_title_updated` | 服务端生成了标题,`detail.title` 是新标题 |
| `hook_completed` | 钩子执行完成 |
| `scheduled_loop_fired` | 定时循环触发了这条提示 |
| `compaction` | 压缩记录 |

---

## 10. JSON-Patch 增量

`history/entryUpdated` 与 `session/updated` 都带 `patch`,是 RFC 6902 数组。客户端只支持三种 `op`:

```json
{ "eventId": 415, "sessionId": "s-1", "entryId": "a-4",
  "patch": [
    { "op": "replace", "path": "/content/0/text", "value": "let me look at the file" },
    { "op": "replace", "path": "/generationStatus", "value": "completed" }
  ] }
```

| op | 行为 |
| :--- | :--- |
| `add` | 追加(`/content/-`)或按索引插入 |
| `replace` | 覆盖既有路径 |
| `remove` | 删除该路径 |

`path` 必须指向存在的父节点。流式文本的惯用法是反复 `replace /content/0/text` 为累计全文;客户端把每次 patch 的增量单独显示在流式行上,不重渲染整段。**未识别的 `op` 静默跳过**,不做整体替换。

---

## 11. 回调契约

### 11.1 `approval`

服务端发起。注意 `id` 是整数;`callbackId` 才是业务标识:

```json
{ "jsonrpc": "2.0", "id": 9001, "method": "callback/call",
  "params": {
    "callback": {
      "callbackId": "cb-2", "sessionId": "s-1",
      "detail": {
        "kind": "approval",
        "reason": "Writes outside the workspace",
        "choices": ["approve", "approve_for_session", "deny"],
        "requiredPermissions": [{ "label": "File write" }],
        "grantScopes": { "approve_for_session": [{ "kind": "session" }] },
        "effect": {
          "toolName": "edit_file",
          "kind": "file_edit",
          "input": { "path": "/etc/hosts", "content": "..." },
          "display": { "statusText": "Editing /etc/hosts" }
        }
      }
    }
  } }
```

客户端应答:

```json
{ "jsonrpc": "2.0", "id": 57, "method": "callback/result",
  "params": { "sessionId": "s-1",
              "result": { "callbackId": "cb-2",
                          "output": { "type": "approval",
                                      "decision": { "type": "approve_for_session" },
                                      "feedback": null } } } }
```

`decision.type` ∈ `approve`、`approve_for_session`、`approve_permanently`、`deny`。

### 11.1.1 两步应答:先 ack,再答复

`callback/call` 在传输层与业务层各有一次应答,服务端两处都要处理:

| 步骤 | 帧 | 含义 |
| ---: | :--- | :--- |
| 1 | JSON-RPC 响应 `{"jsonrpc":"2.0","id":9001,"result":{"callbackId":"cb-2","accepted":true}}` | 传输层确认:**客户端已接收**这个回调。服务端据此可以停止重发 |
| 2 | 客户端请求 `callback/result`(见上) | 业务层答复:用户的决定 |

第 1 步由客户端读泵自动发出,与界面无关。第 2 步才代表用户做了决定。**服务端不能用第 1 步当作"已批准"**,它只表示送达。无头模式下第 1 步照发,第 2 步由传输层自动回拒绝。

### 11.2 `user_input`

```json
{ "jsonrpc": "2.0", "id": 9002, "method": "callback/call",
  "params": { "callback": { "callbackId": "cb-5", "sessionId": "s-1",
  "detail": { "kind": "user_input",
    "questions": [{
      "question": "Which test runner?", "header": "Runner",
      "context": "The repo has no config.",
      "options": [
        { "label": "pytest", "description": "Python", "recommended": true },
        { "label": "unittest", "description": "stdlib" }
      ],
      "multiSelect": false, "hideOther": false
    }],
    "footerNote": null } } } }
```

应答:

```json
{ "result": { "callbackId": "cb-5",
              "output": { "type": "user_input",
                          "result": { "answers": [{ "question": "Which test runner?", "answer": "pytest", "isOther": false }],
                                      "cancelled": false } } } }
```

### 11.3 契约要点

- **只在 `capabilities.callbackKinds` 声明的种类会被应答。** 未声明的种类会被拒绝,服务端应放弃等待并继续。
- `callbackId` 由服务端生成,客户端在 `callback/result` 里原样回填。JSON-RPC 的 `id` 只用于传输层 ack,**不要**用它做业务关联。
- 等待决定期间,客户端可能插入其他请求(如 `session/subagents/wait`);服务端要照常应答,不能只在等 `callback/result`。
- 旧服务端可能不传 `callback.sessionId`,客户端用当前会话兜底。
- 审批载荷的 `effect.input` 是用户判断的依据,缺失时只能盲批。
- 待审批队列上限 64:满了客户端不 ack,通知留在事件循环里。
- 无头模式与 `mcp` / `config` / `logout` 子命令会打开 `deny_callbacks`:**已声明**的回调种类由传输层自动回拒绝;**未声明**的种类不回,只告警。因此服务端永远不要发未声明的种类,否则回合会一直等。

---

## 12. 运行时与配置视图

`runtime/read` → `{ "runtime": RuntimeSnapshot }`:

| 字段 | 说明 |
| :--- | :--- |
| `ready` | 引擎是否就绪;`false` 时客户端调 `session/ready/wait` |
| `contextWindow` | 上下文窗口大小,用于进度条 |
| `config` | `ConfigView`,见下 |
| `stats` | `SessionStats` |
| `issues[]` | `{file, message}` 配置问题 |
| `agents[]` | 可切换的 agent:`{name, displayName, safety}` |
| `approvalPolicies[]` | 可切换的审批策略 |

`ConfigView` 是客户端读取的配置子集,常用字段:

| 字段 | 影响 |
| :--- | :--- |
| `activeModel` | `{alias, displayName, thinking}`;缺 `displayName` 或 `thinking` 会让启动报 `runtime/read response missing startup config` |
| `theme` | 主题 |
| `vimKeybindings` | Vim 编辑模式 |
| `cursorBlink`、`enableStickyPrompt`、`enableUserHints` | 界面行为 |
| `collapseTurnDetails` | 回合详情折叠 |
| `enableFileAutocomplete`、`fileWatcherForAutocomplete` | `@` 补全 |
| `askConfirmationOnExit` | 退出确认 |
| `enableMouseCapture` | 鼠标捕获 |
| `showThinkingNodes`、`showSubagentStatusList` | 思考节点、子代理状态 |
| `voiceModeEnabled`、`narratorEnabled` | 语音 |
| `experimentalEnableTabStatus`、`enablePrMonitoring`、`experimentalEnableStorageUsage` | 实验开关 |

`SessionStats`:`steps`、`modelCalls`、`contextTokens`、`sessionPromptTokens`、`sessionCompletionTokens`、`sessionCachedTokens`、`lastTurn*Tokens`、`inputPricePerMillion`、`outputPricePerMillion`、`cachedInputPricePerMillion`。成本由客户端按这些单价计算显示。

---

## 13. 错误、超时与容量

| 层 | 机制 |
| :--- | :--- |
| JSON-RPC | `{code, message, data}`;`code` 可以是字符串(`"conflict"`)或整数,客户端都不拒绝 |
| 识别的码 | `unauthorized`(触发密钥向导)、`invalid_params` + `data.kind == "configuration"`(配置错误)、`method_not_found` |
| 传输 | `TransportError::{Closed, FrameTooLarge, InvalidEndpoint, Io}` |
| 超时 | 一次性请求 30 s;重同步读 10 s,最多两次 |
| 容量 | 帧 8 MiB、积压 8 MiB、通知 512、审批 64、重同步暂存 4096 条 / 8 MiB |

错误信息要能指路。`"invalid session state: missing field eventId"` 远比 `"internal error"` 有用。

---

## 14. 一致性自检

实现完成后逐条对照:

| # | 契约 | 违反症状 |
| :--- | :--- | :--- |
| 1 | 每条会话通知 `eventId` 严格递增 | 界面不更新或回退 |
| 2 | `state.eventId` 是当前水位 | `invalid session state: missing field eventId` |
| 3 | `entries[0].entryId` 回显为 `user.id` | 两条用户气泡 |
| 4 | 流式条目首帧带 `generationStatus: "in_progress"` | 无加载动效 |
| 5 | 会话事件带正确 `sessionId` | 多会话事件互相污染 |
| 6 | 换会话用 `oldSessionId` 声明 | 旧事件重放到新会话 |
| 7 | `patch` 只用三种 `op` | 内容停滞 |
| 8 | `effect` 至少一个 `display` | 工具行空白 |
| 9 | `stdout` 只有 JSON | 帧错位、界面冻死 |
| 10 | 只发声明过的回调种类 | 回合悬挂 |
| 11 | 中断后有 `turn/completed(interrupted)` | 一直"生成中" |
| 12 | `runtime.config.activeModel` 完整 | 启动报错 |
| 13 | `turn/started.queueItemId` 对得上被提升项 | 排队气泡不移出 |
| 14 | 队列编辑四动作成对 | 队列卡在暂停 |

---

## 15. ATP 扩展:声明式 UI

`atp.rs` 定义的原语供服务端驱动的长尾界面使用。**当前未接线**:类型、纯状态(`agere-tui-core/src/primitives.rs`)与渲染组件(`agere-tui-ui/src/primitives.rs`)都有,只有 example 在用。

| 原语 | 用途 | 字段要点 |
| :--- | :--- | :--- |
| `Branding` | 白标 | `productName`、`shortName`、`accent`、`promptGlyph`、`welcomeText` |
| `Capabilities` | 能力协商 | 11 个布尔位:`session`、`turn`、`queue`、`history`、`approvals`、`catalogs`、`forms`、`panels`、`commands`、`voice`、`sharing` |
| `CommandDescriptor` | 动态 slash 命令 | `name`、`aliases`、`description`、`arguments`、`access` |
| `CatalogDescriptor` + `CatalogItem` + `CatalogAction` | 通用列表 | 可搜索、分组、每项动作可带确认文案与表单 |
| `FormSchema` + `FormField` | 声明式表单 | `kind`、`required`、`secret`、`multiline`、`options`、`defaultValue` |
| `PanelUpdate` + `PanelSlot` | 面板槽位 | `status_left`、`status_right`、`sidebar`、`above_input`、`tab` |
| `NoticePayload` | 提示条 | `level` ∈ `info`/`warn`/`error`,`ttlMs` |
| `CallbackRequest` | 统一回调 | 7 种 `kind` |

设计意图是把 Tier 2 的每个面板收敛成"服务端给数据,客户端按 schema 渲染"。在它接入主路径之前,不要依赖这套类型上的任何行为约定;真正的契约是 §7 与 §11。
