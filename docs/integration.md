# 接入指南

你的 agent(任意语言)要实现 ATP,`agere-tui` 才能连上来。本文按**能跑起来的最少步骤**排序,逐层点亮。线格式的完整定义查 [protocol.md](protocol.md);本文只讲"你要做什么"。

---

## 0. 先看事实基线

下面是实测的调用序列:用 §6.1 的示例 agent 配 `agere-tui -p`,记录服务端收到的全部方法。

**无头模式(`-p`)**:

```
initialize → initialized → session/start → session/ready/wait → workspace/trust/status
→ runtime/read → config/effective/read → turn/start → session/subagents/wait
→ session/history/list → runtime/read → session/subagents/read → session/stop
```

**交互模式**(以 `--mock-server` 实现的方法集为参照):

```
initialize → initialized → workspace/trust/status → session/start
→ runtime/read → config/read → config/effective/read
→ (用户输入) session/turn/enqueue → turn/start(队列为空时)
→ (退出) session/stop
```

四条可直接利用的结论:

- **无头用 `turn/start`,交互用 `session/turn/enqueue`。** 两条路径服务端都要实现。
- 启动阶段有若干探测调用(`session/ready/wait`、`session/subagents/*`、`config/*`),回 `{"ok": true}` 即可静默降级。
- `session/stop` 是收尾请求,必须应答;否则客户端要等 4 秒宽限才强杀。
- 客户端对字段容错很宽(全部可选),但**顺序(`eventId`)和整数 `id` 不能容错**。

---

## 1. 先选接入形态

| 形态 | 你的 agent 怎么起 | 适用 | 成本 |
| :--- | :--- | :--- | :--- |
| **子进程(stdio)** | 由 `agere-tui` 拉起,读写 stdin/stdout | 本地 CLI agent、容器内单机、最省事 | 最低 |
| **本地端点** | 你常驻,监听 `unix:///path.sock` 或 `tcp://127.0.0.1:PORT` | 一个 agent 被多个终端连、IDE sidecar、热重载 | 中 |
| **远程端点** | 你服务多个用户,`wss://host/atp` + `atpHello` | 团队共享会话、远端沙箱 | 高 |
| **进程内(Rust)** | 不出进程,`InProcTransport::pair()` | Rust 宿主把引擎与 UI 编进同一二进制 | 仅 Rust |

选择依据是**连接数量**,不是语言。

```text
子进程              本地端点                    远程端点
┌──────┐ stdio  ┌────┐  unix/tcp  ┌────────┐  wss  ┌──────┐
│agere │◄──────►│agent│◄──────────►│ daemon │◄─────►│ 服务 │
└──────┘        └────┘            └────────┘       └──────┘
 一对一          多终端共享一个进程        多机多用户
```

`unix://` / `tcp://` **没有鉴权**(见 [architecture.md §8.1](architecture.md#81-传输与帧)),安全性等于文件权限。不要在无权限隔离的机器上开 `tcp://`。

本地端点的服务端骨架:监听 socket,每个连接一条线程或异步任务,按行读写 JSON-RPC。**每条连接是独立会话上下文**,服务端自己决定多个连接是否共享同一个会话。

---

## 2. Tier 0:最小可用

目标:能发一条消息、看到流式回答、看到一次工具调用。

### 2.1 必须实现的请求

| 方法 | 应答要求 |
| :--- | :--- |
| `initialize` | 至少 `serverInfo.name`、`serverInfo.version`;建议带 `processId`、`shellCommandSyntax` |
| `initialized`(通知) | 无需应答 |
| `session/start` | `state.eventId`、`state.session.id` 必填;`history`、`turns`、`turnQueue` 建议给空数组 |
| `workspace/trust/status` | `{"trusted": true}`,否则信任闸门挡住输入 |
| `runtime/read` | `runtime.config.activeModel`(`alias`、`displayName`、`thinking`)与 `runtime.contextWindow` |
| `config/read` | 同上的 `config.activeModel`;缺 `displayName` 或 `thinking` 会让启动报错 |
| `session/history/list` | `{"items": [...], "nextCursor": null}` |
| `session/turn/enqueue`(交互) | `{"queueItemId": "..."}`,并把 `entries[0].entryId` 回显为用户条目的 `id` |
| `turn/start`(无头) | `{"turn": {"id": "..."}}` |
| `session/stop` | `{"ok": true}`,然后可以退出 |

其余方法回 `{"ok": true}` 起步。这些调用客户端会静默降级。

### 2.2 必须推送的事件

| 通知 | 时机 | 必备字段 |
| :--- | :--- | :--- |
| `turn/started` | 回合开始 | `eventId`、`sessionId`、`turn.id`、`turn.status` |
| `history/entryAdded` | 新条目 | `eventId`、`sessionId`、`entry`(含 `type`、`generationStatus`) |
| `history/entryUpdated` | 流式增量 | `eventId`、`sessionId`、`entryId`、`patch` |
| `turn/completed` | 回合结束 | `eventId`、`sessionId`、`turn.status`、`finalAnswer` |

**只有四条。** 交互模式再加一条 `turn/queueUpdated`。

### 2.3 检查点

1. `agere-tui --server-cmd "python3 your_agent.py" -p "hi"` 打印回答,退出码 0。
2. 同样命令加 `--output streaming`,看到流式条目。
3. 交互模式输入文字,出现**一条**用户气泡和一条流式助手气泡。
4. 流式过程中有加载动效,结束后消失。
5. Ctrl-C 或 `/exit` 后进程立即退出,没有数秒挂起。

第 3 条失败通常是 `entryId` 没回显;第 4 条是 `generationStatus` 没带 `in_progress`;第 5 条是 `session/stop` 没应答。

---

## 3. Tier 1:完整交互

按"用户最可能先抱怨什么"排序。

### 3.1 队列

交互主路径是 `session/turn/enqueue`。用户连续输入时客户端全部入队,**服务端**决定何时提升。

一次入队的线上顺序:

```text
C→S  session/turn/enqueue  {entries:[{entryId:"u-9", ...}]}
S→C  响应                   {queueItemId:"q-7"}
S→C  turn/queueUpdated      {queue:{paused:false, items:[{id:"q-7", ...}]}}
     ... 用户又输入两条,q-8、q-9 入队 ...
S→C  turn/started           {turn:{id:"t-3", queueItemId:"q-7"}}
S→C  history/entryAdded     {entry:{id:"u-9", role:"user", ...}}   ← id 等于 entryId
S→C  turn/queueUpdated      {queue:{items:[q-8, q-9]}}              ← q-7 已移出
```

规则:

- `turn/started.queueItemId` 必须等于被提升项,否则排队气泡不移出。
- `paused: true` 时服务端不自动提升,客户端显示"已暂停"。
- 编辑是持有-释放:`edit/start` → `edit/save` / `edit/cancel` / `edit/abandon`,必须成对。

### 3.2 中断

`turn/interrupt` 带 `expectedTurnId`。应答后**必须**推 `turn/completed` 且 `status: "interrupted"`。

### 3.3 回调:审批与提问

这是 Tier 0 之后最有价值的一块。三件事必须做对:

1. **`callback/call` 的 `id` 是整数**,`callbackId` 放在 `params.callback.callbackId`。
2. **客户端会先回一个传输层 ack** `{callbackId, accepted: true}`,这只表示送达,不是批准。
3. 真正的决定来自客户端的 `callback/result` **请求**,服务端要应答它,并据此继续或跳过工具。

完整形状与 `user_input` 的提问结构见 [protocol.md §11](protocol.md#11-回调契约)。

### 3.4 重同步

共享连接在客户端冻结或网络抖动后,服务端要发 `connection/resync`。你的责任:

- `session/read` 返回**当前全量** `state`,`state.eventId` 是最新水位。
- 能承受 10 秒内的重复调用。
- 重读期间不要停止推送;客户端会暂存最多 4096 条、8 MiB。

### 3.5 错误与警告

- `warning`:能继续但用户该知道的事(hook 拦截、集成不可用)。
- `error`:这一轮失败了。
- 回合失败用 `turn/completed` 的 `turn.error.code` / `.message`,`status: "failed"`;只发 `error` 通知不会结束加载状态。

---

## 4. Tier 2:面板与长尾

缺了只是入口不可用。建议**先返回明确的空结果**,让客户端正确隐藏入口。

| 领域 | 方法族 | 对应界面 |
| :--- | :--- | :--- |
| 配置 | `config/fields/read`、`config/write`、`config/model/write` | `/config`、`/model`、`/theme` |
| 会话管理 | `session/list`、`session/resume`、`session/rename`、`session/archive` | `/sessions`、`/resume` |
| 上下文 | `session/context/read`、`session/compact`、`session/rewind*` | `/context`、`/compact`、`/rewind` |
| 扩展 | `mcp_catalog/*`、`connector_catalog/*`、`plugin_catalog/*`、`skills/*` | `/mcp`、`/plugins`、`/skills` |
| 工作区 | `workspace/trust/folders/*`、`hooks/*` | `/trusted-folders`、`/hooks` |
| 诊断 | `session/log/read`、`diagnostics/logs/read` | `/log`、`/debug` |
| 产物与存储 | `artifacts/*`、`storage/*` | `/pr`、`/storage` |

---

## 5. 自测清单

契约本身见 [protocol.md §14](protocol.md#14-一致性自检)。这里是可以**跑一遍**的行为检查:

| # | 操作 | 期望 |
| :--- | :--- | :--- |
| 1 | `-p "hi"` | 打印回答,退出 0 |
| 2 | `--output streaming` | 每行一个条目,最后一个 `generationStatus: completed` |
| 3 | 交互输入一句 | 一条用户气泡 + 一条流式助手气泡 |
| 4 | 流式中观察 | 加载动效出现,结束后消失 |
| 5 | 连续快速输入三句 | 排队气泡出现,随回合逐条移出 |
| 6 | 回合中按 Esc | 回合中断,加载态结束 |
| 7 | 触发一个需审批的工具 | 弹出审批框;批准后工具继续;拒绝后工具显示拒绝 |
| 8 | Ctrl-C 退出 | 立即退出,无 4 秒挂起 |
| 9 | Ctrl-Z 挂起再恢复(本地端点) | 界面追平,无重复条目 |
| 10 | 杀掉服务端进程 | 界面显示断开,不崩溃 |

---

## 6. 可运行示例

### 6.1 Python:echo agent,含工具调用与审批(已实测)

每个回合:回显用户消息 → 发起一次需要审批的工具调用 → 等待客户端决定 → 流式输出回答。注释标出每一帧满足的契约。

```sh
agere-tui --server-cmd "python3 atp_echo_agent.py" -p "hello"
# 无头模式自动拒绝审批,所以会看到工具被 declined,回答仍是 echo: hello
```

```python
#!/usr/bin/env python3
"""Minimal ATP agent: NDJSON JSON-RPC over stdio. Frames on stdout, logs on stderr.

Each turn echoes the prompt through one tool call that asks for approval,
then streams the answer. Comments mark the contract each frame satisfies.
"""
import json
import sys

SESSION_ID = "s-1"
HISTORY = []
EVENT_ID = 0
TURN_SEQ = 0
REQ_SEQ = 0


def log(message):
    sys.stderr.write("[agent] " + message + "\n")
    sys.stderr.flush()


def send(frame):
    # One JSON object per line, flushed at once: a buffered frame looks like a hang.
    sys.stdout.write(json.dumps(frame, separators=(",", ":")) + "\n")
    sys.stdout.flush()


def reply(req_id, payload):
    send({"jsonrpc": "2.0", "id": req_id, "result": payload})


def next_req_id():
    # JSON-RPC ids are integers on both sides; a string id frame is dropped as unparsable.
    global REQ_SEQ
    REQ_SEQ += 1
    return REQ_SEQ


def next_event_id():
    # Strictly increasing: the client drops repeats and resyncs on gaps.
    global EVENT_ID
    EVENT_ID += 1
    return EVENT_ID


def notify(method, **params):
    params.setdefault("sessionId", SESSION_ID)
    params["eventId"] = next_event_id()
    send({"jsonrpc": "2.0", "method": method, "params": params})


def session_state():
    return {
        "eventId": EVENT_ID,
        "session": {"id": SESSION_ID, "title": "Echo session", "cwd": "."},
        "history": HISTORY,
        "turns": [],
        "turnQueue": {"paused": False, "items": []},
    }


def patch_entry(entry_id, ops):
    # Only add / replace / remove: any other op is skipped by the client.
    notify("history/entryUpdated", entryId=entry_id, patch=ops)


def run_turn(lines, text, user_entry_id, queue_item_id=None):
    """One turn: user echo, a tool call that needs approval, then the streamed answer."""
    global TURN_SEQ
    TURN_SEQ += 1
    turn_id = "turn-{}".format(TURN_SEQ)
    tool_id = "x-{}".format(TURN_SEQ)
    answer_id = "a-{}".format(TURN_SEQ)
    answer = "echo: " + text

    notify("turn/started", turn={
        "id": turn_id, "status": "running", "queueItemId": queue_item_id})

    # The client's entryId comes back as the user entry's id, so the bubble is not duplicated.
    if user_entry_id:
        user = {
            "id": user_entry_id, "turnId": turn_id, "type": "message", "role": "user",
            "generationStatus": "completed",
            "content": [{"type": "text", "text": text}],
        }
        notify("history/entryAdded", entry=user)
        HISTORY.append(user)

    # A tool call in progress: `detail` carries the running display.
    tool = {
        "id": tool_id, "turnId": turn_id, "type": "effect",
        "toolCallId": "call-{}".format(TURN_SEQ), "generationStatus": "in_progress",
        "detail": {"kind": "file_edit", "display": {
            "verb": "Reading", "message": text[:40], "statusText": "Reading input"}},
    }
    notify("history/entryAdded", entry=tool)
    HISTORY.append(tool)

    # Ask the client: a request with an integer id. The client first acks it with a
    # JSON-RPC response {callbackId, accepted}, then answers with a callback/result request.
    callback_id = "cb-{}".format(TURN_SEQ)
    send({"jsonrpc": "2.0", "id": next_req_id(), "method": "callback/call", "params": {
        "callback": {"callbackId": callback_id, "sessionId": SESSION_ID, "detail": {
            "kind": "approval", "reason": "The echo tool reads the prompt",
            "choices": ["approve", "deny"],
            "requiredPermissions": [{"label": "Read prompt"}],
            "effect": {"toolName": "echo", "kind": "read", "input": {"text": text},
                       "display": {"statusText": "Reading input"}},
        }}}})
    approved = wait_for_decision(lines, callback_id)

    # Settle the tool with `state`; the client reads state.display before detail.display.
    status, verb = ("success", "Read") if approved else ("declined", "Skipped")
    patch_entry(tool_id, [
        {"op": "add", "path": "/state", "value": {
            "status": status,
            "display": {"success": approved, "verb": verb,
                        "settledMessage": text[:40], "suffix": ""}}},
        {"op": "replace", "path": "/generationStatus", "value": "completed"},
    ])

    entry = {
        "id": answer_id, "turnId": turn_id, "type": "message", "role": "assistant",
        "generationStatus": "in_progress",
        "content": [{"type": "text", "text": ""}],
    }
    notify("history/entryAdded", entry=entry)
    HISTORY.append(entry)

    for chunk in ("echo: ", text):
        entry["content"][0]["text"] += chunk
        patch_entry(answer_id, [{"op": "replace", "path": "/content/0/text",
                                 "value": entry["content"][0]["text"]}])
    patch_entry(answer_id, [{"op": "replace", "path": "/generationStatus",
                             "value": "completed"}])
    entry["generationStatus"] = "completed"

    notify("turn/completed", turn={
        "id": turn_id, "status": "completed", "stopReason": "end_turn",
        "finalAnswer": answer})


def wait_for_decision(lines, callback_id):
    """Block on the client's answer; other requests that arrive meanwhile get `ok`."""
    for line in lines:
        message = json.loads(line)
        req_id, method = message.get("id"), message.get("method")
        params = message.get("params") or {}
        if method == "callback/result" and params.get("result", {}).get("callbackId") == callback_id:
            if req_id is not None:
                reply(req_id, {"ok": True})
            return params["result"]["output"].get("decision", {}).get("type") == "approve"
        if method and req_id is not None:
            reply(req_id, {"ok": True})
    return False


def handle(lines, method, params, req_id):
    """Return True while the agent should keep running."""
    if method == "initialize":
        reply(req_id, {
            "protocolVersion": 1,
            "serverInfo": {"name": "python-echo", "version": "0.1.0"},
            "processId": None,
            "shellCommandSyntax": "posix",
        })
    elif method == "workspace/trust/status":
        reply(req_id, {"trusted": True})
    elif method in ("session/start", "session/read"):
        reply(req_id, {"state": session_state()})
    elif method == "runtime/read":
        reply(req_id, {"runtime": {
            "ready": True, "contextWindow": 128000,
            "config": {"activeModel": {"alias": "echo", "displayName": "Echo",
                                       "thinking": "off"}, "theme": "default"},
        }})
    elif method == "config/read":
        reply(req_id, {"config": {
            "activeModel": {"alias": "echo", "displayName": "Echo", "thinking": "off"},
            "theme": "default",
        }})
    elif method == "config/effective/read":
        reply(req_id, {"config": {}})
    elif method == "session/history/list":
        reply(req_id, {"items": HISTORY, "nextCursor": None})
    elif method == "session/turn/enqueue":
        entries = params.get("entries") or []
        first = entries[0] if entries else {}
        text = first.get("content", [{}])[0].get("text", "")
        entry_id = first.get("entryId") or first.get("id")
        queue_item_id = "q-{}".format(TURN_SEQ + 1)
        notify("turn/queueUpdated", queue={"paused": False, "items": []})
        reply(req_id, {"queueItemId": queue_item_id})
        run_turn(lines, text, entry_id, queue_item_id)
    elif method == "turn/start":
        text = params.get("message", [{}])[0].get("text", "")
        reply(req_id, {"turn": {"id": "turn-{}".format(TURN_SEQ + 1)}})
        run_turn(lines, text, params.get("clientUserMessageId"))
    elif method == "session/stop":
        reply(req_id, {"ok": True})
        return False
    else:
        # Probe calls (ready/wait, subagents/*, ...) degrade silently.
        reply(req_id, {"ok": True})
    return True


def main():
    lines = iter(sys.stdin)
    for line in lines:
        line = line.strip()
        if not line:
            continue
        try:
            message = json.loads(line)
        except json.JSONDecodeError:
            log("skip non-JSON line")
            continue
        method = message.get("method")
        req_id = message.get("id")
        if method is None or req_id is None:
            continue  # notifications need no answer
        log(method)
        if not handle(lines, method, message.get("params") or {}, req_id):
            break


if __name__ == "__main__":
    main()
```

这份代码里每个"容易写错"的点都是有意为之:

| 位置 | 做对了什么 | 写错的症状 |
| :--- | :--- | :--- |
| `send` | 立即 flush | 缓冲一帧,客户端以为卡死 |
| `next_req_id` / `next_event_id` | 两个独立计数器:`id` 是整数,`eventId` 严格递增 | 字符串 `id` 整帧被丢;`eventId` 重复界面不动 |
| `reply` 先于 `notify` | 客户端拿到应答才认为回合已建 | 事件早于应答,客户端忽略 |
| `user_entry_id` 回显 | `entries[0].entryId` 成为 `entry.id` | 两条用户气泡 |
| `detail` → `state` | 工具进行中用 `detail`,结束用 `state` 补上 | 工具行空白 |
| `wait_for_decision` | 等 `callback/result`,期间其他请求照常应答 | 把 ack 当批准;或卡死在等待 |
| 未知方法回 `ok` | 探测调用静默降级 | 启动阶段报错 |

### 6.2 Node.js / TypeScript:分帧骨架

只需替换 §6.1 的 `main` 与 `handle`,协议逻辑一致:

```ts
import * as readline from "node:readline";

const out = process.stdout;
function send(frame: unknown) {
  out.write(JSON.stringify(frame) + "\n");
}

const rl = readline.createInterface({ input: process.stdin, terminal: false });
rl.on("line", (line) => {
  if (!line.trim()) return;
  let msg: any;
  try { msg = JSON.parse(line); } catch { return; }
  if (msg.id === undefined) return;            // 通知与传输层 ack 不需要应答
  if (typeof msg.id !== "number") return;      // 本客户端的 id 永远是整数
  // handle(msg.method, msg.params ?? {}, msg.id)
});
```

Node 的 `process.stdout.write` 不保证逐帧 flush;出现"发出了但客户端没反应"时,用 `out.cork(); out.write(..); out.uncork();` 或直接写阻塞 fd。

### 6.3 Rust:进程内嵌入

`InProcTransport` 把 agent 与 UI 编进同一进程:

```sh
cargo run -p agere-tui --no-default-features --example inproc_agent
```

演示 `InProcTransport::pair()` → `Client::from_transport` → `client.request(..)` → `reduce(&mut store, Action::*)` → `Renderer::render`。**注意**这个 example 是接线演示,`initialize` 参数与 `turn/completed` 载荷都做了简化;真实协议以 [protocol.md](protocol.md) 为准。

### 6.4 桥接非 ATP 后端

后端不是 ATP 协议时不必改后端,写一层翻译器,参考 `bridges/agere-bridge`:

```sh
cargo build --manifest-path bridges/agere-bridge/Cargo.toml
```

它做三件事:`translate_client_request`(ATP 请求 → 上游方法)、`translate_upstream_message`(上游响应与回调 → ATP)、`translate_mcp_catalog_result`(合成 `CatalogItem`)。在 `initialize` 应答里注入 `branding` / `capabilities` 也在这层。

---

## 7. 测试你的 agent

| 手段 | 用法 |
| :--- | :--- |
| 对照实现 | `agere-tui --mock-server`:内置 agent 的行为就是"能工作的最小集",源码在 `crates/agere-tui/src/mock_server.rs`(290 行) |
| 看条目 | `-p "..." --output streaming`:逐行打印客户端收到的助手条目,是流式与 patch 是否正确的最直接证据 |
| 看调用序列 | 在 agent 里把每个 `method` 写到 stderr 文件,对照 §0 的序列 |
| 看审批往返 | 无头模式自动拒绝;日志里应出现 `callback/result` 且 `decision.type == "deny"` |
| 交互验证 | `agere-tui --server-cmd ...`,按 §5 的 10 条走一遍 |

---

## 8. 排障

| 现象 | 定位 | 处理 |
| :--- | :--- | :--- |
| `invalid session state: missing field eventId` | `state` 缺 `eventId` | 补上并递增 |
| `runtime/read response missing startup config` | 缺 `activeModel.displayName` 或 `.thinking` | 返回完整对象 |
| 输入后界面无反应 | 只实现了 `turn/start` | 实现 `session/turn/enqueue` |
| 两条用户气泡 | `entryId` 没回显 | 原样回显 |
| 文本不流式 | 条目没带 `in_progress` | 首帧带上,结束 patch 成 `completed` |
| 文本停滞 | `patch` 用了未识别 `op`,或 `path` 的父节点不存在 | 只用三种 `op`,`path` 从存在的节点起 |
| 工具行空白 | `detail.display` 与 `state.display` 都缺 | 至少给一个 |
| 服务端发了 `callback/call` 但客户端无反应 | `id` 是字符串,整帧被丢弃 | `id` 用整数 |
| 审批后工具没继续 | 把传输层 ack 当成了批准 | 等 `callback/result` |
| stdout 解析间歇失败 | 日志打到了 stdout | 全部改到 stderr |
| `tcp+tls://` 报 not implemented | 传输未实现 | 改 `wss://` |
| 退出挂 4 秒 | `session/stop` 无应答 | 应答后退出 |
| 配了 `agents.toml` 不生效 | legacy 启动变量(`AGERE_REPLAY_FIXTURE` / `AGERE_APP_SERVER_CMD` / `AGERE_APP_SERVER_BIN`)压过 | 见 [usage.md §3.2](usage.md#32-解析优先级) |
| 界面卡在"启动中" | `session/ready/wait` 或 `workspace/trust/status` 未应答 | 分别回 `{"ok":true}` / `{"trusted":true}` |
