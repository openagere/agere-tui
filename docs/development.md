# 开发

本文面向改 `agere` 代码的人。构建、测试分层、e2e 与 golden 的完整工作流、门禁脚本、"新代码该落在哪个 crate",以及三类最常见的改动走查(slash 命令、RPC、e2e 场景)和调试配方。

---

## 1. 工具链与构建

| 依赖 | 版本 | 说明 |
| :--- | :--- | :--- |
| Rust | `1.97.1` | `rust-toolchain.toml` 固定,含 `rustfmt` 与 `clippy` |
| `cargo-nextest` | `0.9.146` | `make test_rust` 强依赖;版本与 CI 一致 |
| `uv` | 任意 | 仅 e2e golden 需要,自动拉取 `pytest` / `pyte` / `rich` |

```sh
make build          # 全 crate release 构建
make build_debug    # debug 构建,测试配置(无 voice),本地迭代用这个
make run            # debug 构建并运行,`make run -- --resume` 可透传参数
make clean
```

`TEST_CARGO_FLAGS` 默认为 `--no-default-features`,即**测试时不编译 `voice`**(CI 无音频设备)。golden 快照也是在这个配置下渲染的;用 `cargo build` 的产物去比 golden 会因为 feature 差异而失败。

---

## 2. 测试分层

一次 `make test_rust` 做三件事,顺序有意义:

```sh
cargo build --bins --no-default-features
cargo nextest run --no-default-features -E 'not binary(units)'   # 每测试一进程
cargo test -p agere-tui --test units                              # 单进程并行线程
```

| 层 | 位置 | 进程模型 | 适用 |
| :--- | :--- | :--- | :--- |
| `units` | `crates/agere-tui/tests/units/<name>.rs`,在 `tests/units.rs` 注册 | **单进程多线程**,共享全局状态 | 纯逻辑:<reducer、解析、坐标计算、键位映射、文本处理 |
| `isolated` | `crates/agere-tui/tests/isolated/<name>.rs`,在 `tests/isolated/main.rs` 注册 | **每测试一进程**,仅 nextest 能跑 | 需要进程级隔离:环境变量、cwd、信号、全局 sink、真实二进制 |
| 其余集成测试 | `crates/agere-tui/tests/*.rs` | 每测试一进程 | `run_server_*`、`app_server_*` 等端到端进程行为 |
| e2e 场景 | `e2e/scenarios/` | pytest,PTY 驱动二进制 | 渲染与交互行为 |

三条硬规则:

1. **`units` 里不许碰进程全局状态。** 需要它(env、cwd、信号)就写 `isolated`,或者用共享锁(`tests/units/setup_probe.rs` 的 `ENV_LOCK` 是范例)。
2. **测试不许写用户真实的 `AGERE_HOME`。** 需要写文件就用本进程独立临时目录。
3. **`units` 绝不碰宿主剪贴板。** `tests/units.rs` 的 `ctor` 装了 `NullClipboard`;若 `isolated` 测试能走到复制路径,必须自己装 sink,否则 `copy_to_clipboard` 直接 panic。

```sh
QUIET=1 make test_rust        # 自动化检查时用:nextest 只报失败与汇总
QUIET=1 make test             # 加上 golden,-q
cargo test -p agere-client --features remote   # 单独验远端传输
cargo test --manifest-path bridges/agere-bridge/Cargo.toml
```

`QUIET=1` 是给"agent 验证改动 / 推送前自检"用的;人要读日志时去掉它。

---

## 3. 写测试:选哪层

| 你要测的东西 | 放哪里 |
| :--- | :--- |
| `Store` 的状态转移 | `tests/units/` |
| `geom` 命中测试、坐标换算 | `tests/units/` |
| 协议行解析、JSON-Patch 应用 | `tests/units/` 或 `agere-protocol/src/**/tests.rs` |
| 子进程拉起、退出码、信号处理 | `tests/isolated/` |
| 环境变量影响启动行为 | `tests/isolated/` |
| 界面长什么样、按键后什么反应 | `e2e/scenarios/` |
| **私有函数** | 模块子文件 `src/foo/tests.rs`,用 `#[cfg(test)] mod tests;` 声明 |

`src/` 里**禁止**内联 `#[cfg(test)] mod tests { ... }` 块。这是硬规则,不是风格建议。

---

## 4. e2e 与 golden

e2e 用 PTY 驱动**真实二进制**,发送按键与服务端事件,再把终端画面比成提交在仓库里的 golden。核心约束:整个过程**不使用时间**。

### 4.1 同步靠 fence,不靠 sleep

每一步刺激在它所在的流上带一个编号 fence,harness 等客户端回 `OSC 5379;agere-idle;<n>`:

| 刺激 | fence |
| :--- | :--- |
| 按键 | 按键批次后跟一个 F24 fence 键 |
| 重放事件 | 服务端在受控事件之后写 `replay/fence` |
| 尺寸变化 | resize 事件本身即 fence,所以每步必须真的改尺寸 |
| 启动 | fence 0 |

客户端只在"帧稳定"时 ack:没有在飞任务(`work` 追踪的),且事件循环所有通道为空。它绝不主动 ack。

时间也是脚本化的:重放下 `clock::now()` 冻结,场景用 `advance(ms)`(100 ms 的倍数)推进,见 `scenarios/text_selection/copied_notice_expires.py`。

### 4.2 场景文件

`e2e/scenarios/<name>.py`,以路径为身份,`test_golden.py` 自动发现:

```python
"""One-line docstring stating the behavior under test."""

from e2e.app_server.events import tool_approval, tool_approval_added, turn_started, user_msg
from e2e.app_server.scenario import Timeline

timeline: Timeline = [
    "clean the build\r",
    turn_started(),
    user_msg("clean the build"),
    take_snapshot(),
]
```

- 已知缺口标 `skip = "<reason>"`,不要为了让 CI 绿而删场景。
- 有场景没 golden → `test_golden.py` 失败,并且**永不自动生成**。

### 4.3 优先写期望,少存快照

| 手段 | 用途 |
| :--- | :--- |
| `request_methods` | 断言客户端发了哪些 RPC |
| `expected_actions` | 断言 reducer 产生的 action |
| `expected_clipboard` | 断言复制内容 |
| `expected_titles` | 断言启动后与每步后的窗口标题 |
| `screen_contains` / `screen_excludes` / `screen_rows` | 断言画面片段 |
| `mouse_tracking` | 断言鼠标模式 |
| `exit_output_contains` | 断言 `exit_after_last_step` 时的输出 |
| `take_snapshot()` | **仅在测布局/样式本身时**用 |

快照用一次是全量重写:一个 footer 改动曾重写约 2300 个 SVG。能用断言就别用快照。

### 4.4 命令

```sh
make test_golden                       # 全部场景,pytest-xdist 并行
make store_golden                      # 重生成全部 golden

# 单场景
uv run --no-project --with "pyte==0.8.2" --with "rich==15.0.0" python e2e/store_golden.py <scenario>
uv run --no-project --with "pyte==0.8.2" --with "rich==15.0.0" --with pytest --with pytest-timeout \
  python -m pytest e2e/test_golden.py -k <scenario>
```

版本 pin 必须保留:不 pin 的 `pyte` / `rich` 会渲染出不同的 SVG,造成假失败。本地快迭代可以用 `make build_debug` 后直接跑上面两条,免掉 release 构建。

### 4.5 失败怎么办

- 活画面落在 `goldens/_live/<scenario>/`(不提交),`diff` 一下就是差异。
- 单行差异、常出在 footer:那是环境相关值(路径、PID、版本、耗时)位移了整行。修 `e2e/e2e/app_server/normalize.py` 的 `_normalized_cells`,把整段可变值换成定宽占位符。
- **永不手改 golden。** 改的是归一化规则或场景本身。
- `goldens.lock` 每 golden 一个哈希;`store_golden.py` 重写它,`test_golden.py` 发现它过期就失败。两个 PR 各自改 golden 会在这个文件上冲突,从而挡住"都绿但一起红"的情况。解决方式:`store_golden.py --lock` 后重跑。
- 找同步竞态:设 `AGERE_REPLAY_JITTER=<seed>`,服务端在每帧前随机睡 0–20 ms。任何 seed 下 golden 都必须一致;只在 jitter 下失败的场景,是 ack 抢在落地之前。

---

## 5. 门禁脚本

```sh
make lint_test     # fmt_check + check_deps + check_hygiene + clippy(测试配置 + 默认配置)
make check_deps    # 只查依赖方向
make check_hygiene # 只查隔离不变量与迁移度量
```

| 门禁 | 检查什么 | 失败含义 |
| :--- | :--- | :--- |
| `cargo fmt --check` | 格式 | 直接 `make fmt` |
| `scripts/check_crate_deps.py` | 用 `cargo tree -e normal` 查**传递**依赖;层级与禁用表见 [architecture.md §3.2](architecture.md#32-依赖红线由脚本强制) | 你引了一个不该出现的 crate,即使在 `Cargo.toml` 里看不见 |
| `scripts/check_hygiene.py` | `agere-client` 内不得出现 `sentry::` / `SENTRY_DSN` / `AGERE_CRASH_REPORT_DSN`;同时打印 `AGERE_`/`Agere` 残留文件数(仅统计,不失败) | 客户端被污染 |
| `cargo clippy -- -D warnings` | 含 `clippy.toml` 的 `disallowed-methods` | 用了被禁的原生 API,见下 |

`clippy.toml` 禁止项与替代:

| 禁止 | 改用 |
| :--- | :--- |
| `tokio::spawn`(及 `task::spawn`、`Handle::spawn`、`JoinSet::spawn`) | `work::spawn`(结果要落地)或 `work::spawn_daemon`(长命泵) |
| `tokio::task::spawn_blocking` | `work::spawn_blocking` |
| `std::time::Instant::now` / `::elapsed`、`tokio::time::Instant::*` | `clock::now` / `clock::since`(用户可感知),或 `clock::real_now`(超时与指标) |
| `tokio::time::sleep` / `::interval` / `::sleep_until` | `clock::sleep_real` / `clock::interval_real`(节流轮询)或 `clock::sleep_until` / `clock::interval`(UI 时钟) |
| `crossterm::event::read` | `terminal_read::read`(跨平台事件归一化) |

---

## 6. 新代码该落在哪

| 你要加的东西 | 落点 | 附带要求 |
| :--- | :--- | :--- |
| 新的线协议类型 | `crates/agere-protocol/src/protocol/` | 只加真正用到的方法;所有字段 `#[serde(default)]` |
| 新传输 | `crates/agere-client/src/transport/` | 实现 `Transport`;共用 `check_frame_len`;feature 门控 |
| 客户端状态转移 | `agere-tui-core` 的 `Store` / `Action` / `reduce` | reducer 保持纯函数,副作用走 `Effect` |
| 新渲染组件 | `agere-tui-ui/src/` | 颜色只能从 `Theme` 取 |
| 新主题色 | `crates/agere-tui/src/ui/theme/` | **禁止**在别处写颜色字面量 |
| 新 slash 命令 | `crates/agere-tui/src/commands/commands.rs` | 受 flag 控制的用 `Feature` + `.requires(..)`,不要进程静态量 |
| 用户找不到的新功能 | 同文件 `user_hints/catalog.rs` 加一条提示 | 被 flag 或设置隐藏时套 `Gate` |
| 新用户可见行为 | `e2e/scenarios/` 先写场景 | 见 §4,逐步走查看 §9 |

顺序原则:新能力优先写在下层(纯状态/纯渲染)并在 `examples/` 验证,再接进主交互循环;接线时**一次一个子系统**,搬完立刻删旧代码,不留兼容层。

---

## 7. 走查:新增一个 slash 命令

以 `/pr` 为参照(它受 `Feature::PrMonitoring` 门控)。五处改动,缺一处就会出现"命令能用但 help 里找不到"或"flag 关了还能跑"。

| # | 文件 | 做什么 |
| :---: | :--- | :--- |
| 1 | `crates/agere-tui/src/commands/commands.rs` | 在 `commands()` 里加一条 `cmd(&["/x", "/alias"], "描述", side_channel)`,按需链上 `.args("[arg]")`、`.after_jobs()`、`.drops_queue()`、`.requires(Feature::X)`。**第一个别名是规范名**,help 与补全都按它排序 |
| 2 | 同文件 `Feature` 枚举 | 受 flag 或设置控制时加一个变体,并在 `is_on` 里从 `App` 读开关;不要用进程级 `static` |
| 3 | `crates/agere-tui/src/commands/dispatch.rs` | 加一个 `"/x" => crate::x::run(app, client, args)` 分支。没有分派的别名会被当成普通提问发给 agent |
| 4 | `crates/agere-tui/src/x.rs`(或 `x/` 目录) | 处理函数只做状态变更与发请求;需要等 RPC 的用 `work::spawn`,结果经事件回事件循环,不要在处理函数里 `.await` |
| 5 | `e2e/scenarios/x.py` | 先写场景:输入 `/x`、服务端事件、`screen_contains` 断言,见 §4.2 与 §9 |

三个字段决定命令在"回合进行中"的行为,这是最常被忽略的部分:

| 字段 | 含义 | 不设的后果 |
| :--- | :--- | :--- |
| `side_channel: true` | 回合进行中仍可执行 | 用户要中断回合才能用,体验像是坏了 |
| `waits_for_jobs`(`.after_jobs()`) | 等压缩等后台任务结束再执行 | 在压缩中途改配置,状态不一致 |
| `drops_queue` | 替换会话或历史,顺手丢弃服务端队列 | `/clear` 后排队消息"复活" |

用户靠 help 找不到的新功能,再在 `crates/agere-tui/src/user_hints/catalog.rs` 加一条 `tip(Gate::X, "...").unless_ran(&["/x"])`;`Gate` 的变体决定 flag 关闭时不显示,`unless_ran` 决定用过一次后不再提示。最后更新 [usage.md §6](usage.md#6-slash-命令) 的命令表。

## 8. 走查:新增一个 RPC 调用

以"`session/read` 拉取会话快照"为参照,调用链固定为六段:

```text
agere-protocol  ──►  agere-client  ──►  agere-tui(发起)  ──►  事件循环  ──►  event_handler  ──►  App 状态 ──►  渲染
types.rs 常量        Client::request     work::spawn          Event 变体     match 分支        字段更新
proto_*.rs 载荷      request_err         (等应答)
```

| # | 位置 | 做什么 |
| :---: | :--- | :--- |
| 1 | `crates/agere-protocol/src/protocol/types.rs` | `method` 模块加 `pub const X_READ: &str = "x/read";`;通知则加在 `notification` 模块。**只为真正用到的操作加常量** |
| 2 | `crates/agere-protocol/src/protocol/proto_<domain>.rs` | 定义参数与应答结构;每个字段 `#[serde(default)]`,枚举带 `#[serde(other)]` 或可解析为 `Unknown`,服务端多发字段不报错 |
| 3 | `crates/agere-client/src/transport/process.rs` | 一般不需要改。`client.request(method, params)` 吞掉协议错误返回 `Value`,`request_err` 保留 `RpcError` 供分支处理 |
| 4 | 发起方(如 `subagents/fetch.rs`、`resync.rs`) | `work::spawn(async move { client.request(..).await ... })`,把结果包成 `Event::Xxx`,交给事件循环。需要超时的用 `tokio::time::timeout(READ_TIMEOUT, ..)` 包在请求外层 |
| 5 | `crates/agere-tui/src/event_handler.rs` | 加 `Event::Xxx(result)` 分支:反序列化 → 更新 `App` → 返回 `handled = true` 让循环重绘 |
| 6 | `e2e/e2e/app_server/events.py` | 给 fixture 服务端加一个应答助手,再在场景里断言 `request_methods` 含 `"x/read"` |

通知方向省掉第 3、4 步:`notification::X_UPDATED` 常量 → 载荷结构 → `event_handler` 里按 `method` 字符串分派 → 状态 → 渲染。每条通知都带 `eventId`,处理时经 `session` 路由与水位检查(见 [protocol.md §7](protocol.md#7-通知契约)),不要绕过它直接写 `App`。

反序列化失败的默认行为是记日志并丢弃该帧,**不要**为了"容错"把结构体字段改成 `Value`;解析不完整说明契约理解有误,修类型。

## 9. 走查:新增一个 e2e 场景

场景是 Python 模块,以文件路径为身份;harness 读模块级变量来决定怎么驱动、怎么断言。

```python
"""One-line docstring: the behavior under test."""      # 必填,进报告

from e2e.app_server.events import assistant_msg, turn_completed, user_msg
from e2e.app_server.scenario import Action, Timeline

env = {"TZ": "UTC"}                                      # 可选:子进程环境
skip = "reason"                                          # 可选:已知缺口,不要删场景
screen_contains = ("Expected text",)                     # 期望优先
screen_excludes = ("spinner",)
request_methods = ("session/turn/enqueue",)              # 断言客户端发了什么
expected_actions = [Action("open_url", "https://example.com")]  # 断言客户端动作
exit_after_last_step = True                              # 可选:跑完退出

timeline: Timeline = [
    "hello\r",                                           # 按键:字符串直接写入 PTY
    turn_started(),                                      # 服务端事件:AppServerEvent
    user_msg("hello"),
    assistant_msg("hi", entry_id="a-1"),
    turn_completed(),
]
```

步骤:

1. 先决定同步方式(§4.1):每步之后 harness 等 `OSC 5379;agere-idle;<n>`,不需要手写 sleep。
2. 时间推进用 `advance(ms)`,100 ms 的倍数;受影响的动效才需要。
3. 断言能写的全写;只在测布局本身时放 `take_snapshot()`。
4. 跑单场景(§4.4 的 `pytest -k <scenario>`),它会因为"有场景无 golden"而失败。
5. `python e2e/store_golden.py <scenario>` 生成 golden,**打开 SVG 看一眼**再提交。
6. `make test_golden` 全量跑一次,确认没有别的场景被波及。

`e2e/fixtures/fixture.json` 是手维护的服务端固定应答;新方法需要 fixture 数据时加在这里,不要在场景里内联大段 JSON。

## 10. 调试配方

| 想看什么 | 怎么做 |
| :--- | :--- |
| 客户端日志 | `LOG_LEVEL=debug agere-tui ...`;文件在 `$AGERE_HOME/logs/agere-tui.log`。运行中改级别用 `/log-level`,看路径用 `/log` |
| 服务端往返的原始帧 | 客户端 debug 日志含每个收发的 method;更直接的是在 agent 里把 `method` 打到 stderr |
| 无头模式下条目是否正确 | `-p "..." --output streaming` 逐行打印客户端解析后的助手条目 |
| 实时日志面板 | `/debug` 或 `Ctrl+\`:轮询 `diagnostics/logs/read`,`Esc` 关闭 |
| 启动各阶段耗时 | `AGERE_STARTUP_TIMINGS=1 agere-tui`,启动完成后打印各阶段毫秒数 |
| 崩溃栈 | `RUST_BACKTRACE=1 make run -- <args>`(`make run` 已带此变量) |
| 同步竞态 | `AGERE_REPLAY_JITTER=<seed>` 让重放服务端每帧前随机睡 0–20 ms,任何 seed 下 golden 都应一致 |
| 不依赖 agent 的渲染问题 | `agere-tui --mock-server`:进程内 echo agent,排除服务端因素 |
| 渲染性能 | `/stress 500` 重复条目压渲染,配合 `Ctrl+\` 看 tick |
| 测试为何被跳过/慢 | 去掉 `QUIET=1` 看 nextest 全量输出;`.config/nextest.toml` 的 `slow-timeout` 会标出挂起的测试 |

---

## 11. 编码规范要点

- **注释**:模块文档一句话;不写多行块注释;注释描述代码行为,不描述你的思考过程。
- **文件大小**:按职责拆模块优先;内聚的大文件允许(`app.rs` 1,457 行、`event_handler.rs` 1,158 行是现状,不是目标)。
- **简洁**:行数与复杂度是要防的敌人。同样的能力用更少的行。
- **服务端职责不要抄到客户端**:需要新行为就加 app-server 方法,别在 Rust 里复刻业务逻辑。
- **`vendor/`**:第三方源码按上游原样保留,改动前先读 `vendor/crossterm/PATCHES.md`。

---

## 12. 提交前清单

```sh
make fmt
make lint_test QUIET=1        # 依赖方向 + 卫生 + 两种配置的 clippy
make test_rust QUIET=1        # units + isolated + 其余集成测试
make test_golden QUIET=1      # 只在改动了渲染/交互/文案时需要
```

必须跑 golden 的改动范围:`src/ui/`、`src/selection/`、`src/mouse*`、`App::view` 相关,以及任何用户可见文案或快捷键。

没有 pre-commit hook 帮你跑 Rust 测试——**推送前自己跑 `make test`**。

---

## 13. 常见陷阱

| 陷阱 | 正确做法 |
| :--- | :--- |
| 为了让测试通过而改代码 | 先修代码或修测试意图;规则是"改测试,不改代码迁就测试" |
| 用 `std::time` 做用户可感知的计时 | 用 `clock::now`;否则重放与 golden 无法复现 |
| 在 `units` 里改 env / cwd | 移到 `isolated`,或用共享锁 |
| 手改 golden SVG | 改归一化规则或场景,再重生成 |
| 用 `cargo build` 的产物比 golden | 用 `make build_test`(测试配置,无 `voice`) |
| 在 `agere-tui-core` 里加 `.await` | 纯函数边界被破坏,副作用必须是 `Effect` |
| 新协议字段不带 `default` | 旧服务端少发字段会让整条消息解析失败 |
| 事件里漏 `eventId` | 界面静默不更新,且极难定位 |
| 用进程级 `static` 做命令门控 | 用 `Feature` + `.requires(..)`,随 `App` 状态生效 |
