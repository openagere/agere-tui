# agere 文档

`agere` 是面向 coding agent 的**供应商中立终端 UI**。它自己不跑 agent 逻辑,而是通过 ATP(App-server JSON-RPC 2.0 over NDJSON / WebSocket)驱动外部 agent 进程或远端服务。

本目录下的文档各自只回答一类问题。先看下表选入口,不要从头读到尾。

## 文档地图

| 文档 | 回答的问题 | 主要读者 |
| :--- | :--- | :--- |
| [architecture.md](architecture.md) | 系统由哪些 crate 组成、依赖为什么只能向下、启动握手与稳态事件循环、一次按键到一帧渲染的数据流、状态归谁、背压与容量、重同步、渲染性能模型、当前实现与目标架构的差距台账 | 维护 `agere` 本身的工程师 |
| [protocol.md](protocol.md) | ATP 的线格式:传输矩阵、帧规则、握手、117 个请求方法、28 个通知、`HistoryEntry` 条目模型、JSON-Patch 增量、回调契约(含两步应答)、错误与超时、容量常量、一致性自检 | 写 agent 后端的人、改协议层的人 |
| [integration.md](integration.md) | 我要让 `agere-tui` 连上我的 agent:选哪种传输、Tier 0/1/2 各要实现什么、十条可跑的自测、已实测的 Python 示例与 Node/Rust 骨架、排障表 | 外部 agent 作者 |
| [usage.md](usage.md) | CLI 参数、`agents.toml`、环境变量、完整键位表与 Ctrl+C 梯、slash 命令全表、无头模式、退出码与 `error.code`、CI 配方 | 终端用户、集成脚本作者 |
| [development.md](development.md) | 怎么构建、跑哪一组测试、e2e 场景与 golden 快照怎么加、门禁脚本查什么、新代码该落在哪个 crate、三类改动的逐步走查、调试配方 | 贡献者 |
| [open-items.md](open-items.md) | 尚未解决的事:需要先决定的两项、缺口台账的待办、有意保留的名字、推送前的状态 | 维护者、决定优先级的人 |
| [p0-agent-feedback.md](p0-agent-feedback.md) | Agent 实时反馈与工具折叠，含 Claude Code 对照、回放发现、P0 任务清单和验收场景 | 交互设计、开发与测试 |
| [../REFACTOR_PLAN.md](../REFACTOR_PLAN.md) | 5-crate 拆分的完整蓝图与迁移决策 | 架构评审 |
| [archive/agere-tui-design-v4.md](archive/agere-tui-design-v4.md) | 早期 v4 设计稿,已被 REFACTOR_PLAN 与本目录取代,仅供追溯;与现行代码不一致处以代码为准 | 追溯设计来历的人 |

## 三条阅读路径

**只接入,不改 `agere`**

1. [integration.md §1 选接入形态](integration.md#1-先选接入形态) — 子进程 / 本地端点 / 远程 / 进程内。
2. [integration.md §2 Tier 0](integration.md#2-tier-0最小可用) — 不到十个方法、四条通知就能跑起来。
3. [integration.md §5 自测清单](integration.md#5-自测清单) — 十条行为检查,过了再往下做。
4. [protocol.md §5 方法目录](protocol.md#5-请求方法目录) 与 [§7 通知契约](protocol.md#7-通知契约) 当字典查。

**改 `agere` 的协议层、传输层或交互**

1. [architecture.md](architecture.md) 全文,特别是 [§5 生命周期](architecture.md#5-生命周期) 与 [§8 关键子系统](architecture.md#8-关键子系统)。
2. [protocol.md §2 传输矩阵](protocol.md#2-传输矩阵) 与 [§3 帧规则](protocol.md#3-帧规则)。
3. [development.md §7–§9 走查](development.md#7-走查新增一个-slash-命令) — 新增命令、RPC、e2e 场景各一节。
4. [development.md §5 门禁](development.md#5-门禁脚本) — 依赖方向错了 CI 直接红。

**排查问题**

1. [usage.md §8 排障](usage.md#8-排障速查) 先看症状匹配。
2. [integration.md §8 排障](integration.md#8-排障) — 协议层面的症状与定位。
3. [protocol.md §13 错误与超时](protocol.md#13-错误超时与容量) 与 [§14 一致性自检](protocol.md#14-一致性自检)。
4. [architecture.md §8.4 重同步](architecture.md#84-断线重同步connectionresync)、[development.md §10 调试配方](development.md#10-调试配方)。

## 读文档前必须知道的三件事

**一,文档里的状态标记是有意义的。** 本仓库存在"类型已定义"与"已接线"两种状态,两者差距很大。每处出现时用下列标记:

| 标记 | 含义 |
| :--- | :--- |
| 已接线 | 代码在运行路径上,默认构建即生效 |
| 未接线 | 类型/实现存在且有测试,但主交互路径没有调用它;写文档和排障时不能当成可用功能 |
| 规划 | 只有设计意图,尚无代码 |

**二,协议有两个命名空间。** `protocol::*`(即 `proto_*.rs` 系列)是当前真正在跑的 app-server 线协议,随 Agere app-server 演化而来。`atp::*` 是供应商中立的 ATP v1 扩展(白标 `Branding`、能力协商 `Capabilities`、声明式 UI 原语、`atpHello` 握手),其中只有 `atpHello` 握手已接线;`SharingState` 的状态机仍在测试里,不在运行路径上。混用两者是现有接入问题的主要来源,`protocol.md` 用整节把这条边界讲清,见 [§1.1](protocol.md#11-没有版本号靠全部可选)。

**三,真正的 TUI 仍是旧代码。** `agere-tui-core`(742 行)与 `agere-tui-ui`(404 行)是纯状态机与渲染骨架,目前仅被 `examples/inproc_agent.rs` 使用;`cargo run -p agere-tui` 跑的仍是 `agere-tui/src/` 下 12 万行的历史实现。这不是笔误,见 [architecture.md §6](architecture.md#6-两轨并行legacy-app-与-store--renderer)。

## 术语表

| 术语 | 含义 | 出处 |
| :--- | :--- | :--- |
| ATP | Agent Transport Protocol:本仓库与 agent 之间的线协议,JSON-RPC 2.0 over NDJSON(stdio、`unix://`、`tcp://`)或 WebSocket(`wss://`) | [protocol.md §1](protocol.md#1-概览与兼容策略) |
| app-server | 协议的另一端,即 agent 进程或服务;客户端从不自己跑 agent 逻辑 | `crates/agere-client` |
| `eventId` | 每条通知携带的单调递增序号,客户端用它排序、去重与判断缺口 | [protocol.md §7.1](protocol.md#71-eventid-是唯一的顺序锚点) |
| 回合(turn) | 一次"用户输入 → agent 工作 → 回答"的完整周期,以 `turn/started` 开始、`turn/completed` 结束 | [protocol.md §8](protocol.md#8-回合生命周期) |
| 队列(queue) | 用户连续输入时在服务端排队的待处理条目;`turn/started.queueItemId` 指出被提升的那条 | [protocol.md §6](protocol.md#6-会话状态与队列) |
| 条目(entry) | 对话历史中的一个元素:消息、推理、工具调用、effect 等 | [protocol.md §9](protocol.md#9-条目模型) |
| 回调(callback) | 服务端向客户端发起的请求:工具审批(`approval`)与向用户提问(`user_input`) | [protocol.md §11](protocol.md#11-回调契约) |
| 传输层 ack | 客户端对 `callback/call` 的即时应答 `{callbackId, accepted}`,只表示送达,不是批准 | [protocol.md §11.1.1](protocol.md#1111-两步应答先-ack再答复) |
| 重同步(resync) | 客户端冻结或网络抖动后,服务端发 `connection/resync`,客户端重读 `session/read` 追平 | [architecture.md §8.4](architecture.md#84-断线重同步connectionresync) |
| 持有权(holdership) | 共享连接上谁有权写:会话创建者或 `atpHello.holdToken` 持有者 | [architecture.md §8.5](architecture.md#85-共享会话与写持有权) |
| effect | 工具调用的结构化描述,含输入、输出与展示状态 | [protocol.md §9.3](protocol.md#93-effect) |
| fence | e2e 同步原语:客户端在帧稳定后回 `OSC 5379;agere-idle;<n>`,harness 据此推进 | [development.md §4.1](development.md#41-同步靠-fence不靠-sleep) |
| golden | 提交在仓库里的终端 SVG 快照,与归一化后的 RPC 列表 | [development.md §4](development.md#4-e2e-与-golden) |
| 无头(headless) | `-p` 模式:发一次提问、打印回答、按退出码结束;不渲染 UI,回调一律自动拒绝 | [usage.md §7](usage.md#7-无头模式) |
| legacy `App` | `crates/agere-tui/src/` 下的现行实现;与 `agere-tui-core` 的 `Store` + `agere-tui-ui` 的 `Renderer` 并存 | [architecture.md §6](architecture.md#6-两轨并行legacy-app-与-store--renderer) |

## 维护约定

- 文档按**单一职责**拆:一个文件只回答一类问题。回答不了的问题就落到另一份,DAG 保持无环。
- 所有断言必须能在代码里指到出处。写"X 会做 Y"时,要么带路径引用,要么明确标 `未接线` / `规划`。
- 协议相关章节以 `crates/agere-protocol/src/` 为唯一事实来源;方法名与通知名一律引用常量名(`method::SESSION_START`),不手写字符串。
- 数字(方法个数、行数、通知个数)随代码变化,更新时用脚本重算而非目测:
  ```sh
  python3 - <<'EOF'
  import re, pathlib
  t = pathlib.Path('crates/agere-protocol/src/protocol/types.rs').read_text()
  for m in ('method', 'notification', 'server_method'):
      body = re.search(r'pub mod %s \{(.*?)\n\}' % m, t, re.S).group(1)
      print(m, len(re.findall(r'pub const \w+: &str =', body)))
  EOF
  python3 scripts/check_hygiene.py   # 源文件数、AGERE_/Agere 残留文件数
  ```
- 改 CLI 或配置时同步 [usage.md](usage.md);改门禁或测试布局时同步 [development.md](development.md)。这两处最容易静默过期。
