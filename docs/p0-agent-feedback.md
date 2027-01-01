# P0 体验优化任务清单 · Agent 实时状态反馈

> 基线为 `main@6364a50`。本文记录调研和拟议改动，所有任务尚未实施。示例沿用产品现有的英文界面。

**优先做 07、08、09，详见[第 5 节](#tool-feedback)。** 让用户不用展开就能定位失败、并行时能看见进度、收起后能区分执行和跳过。01–03 是独立的底部状态行修正。正文和底部配合呈现，正文给出具体操作和结果，底部说明整轮正在做什么、是否需要用户介入。

## 1. 任务看板

工作量包含补测试。「小」只改局部条件或复用现有查询，「中」需要协调多类事件或多个界面组件。第 3 节和第 5 节的清单可逐项勾选。

| 编号 | 任务 | 用户能看到的变化 | 工作量 | 依赖 |
| --- | --- | --- | --- | --- |
| 01 | 让审批和提问优先 | 等待子代理时弹出审批，状态行立即说明需要我确认 | 小 | 可独立做 |
| 02 | 工具状态永不空白 | 缺少文案时仍显示 `Running command` 等短标签 | 小 | 可独立做 |
| 03 | Hook 或重试结束后恢复工具状态 | Hook 或重试结束，仍在运行的命令重新成为主状态 | 小 | 复用 02 |
| 04 | 稳定并行工具反馈 | 两个工具同时运行时显示 `Running 2 tools`，收尾后显示剩余工具 | 中 | 复用 02、03 |
| 05 | 推理过程中保持状态 | 收到推理增量后继续显示 `Thinking` | 小 | 可独立做 |
| 06 | 区分无输出和仍在等待 | 命令结束且确定没有输出时，移除 `No output yet` 中的等待暗示 | 小 | 独立的后台任务窗口改动 |
| 07 | 收起后保留失败对象 | 一眼看到哪条命令失败，整轮收起也能看到失败数 | 小到中 | 先做单条和工具组，整轮另验收 |
| 08 | 给有输出的任务保留一行 | 另一条静默命令启动后，已有的进度行仍在 | 小到中 | 可独立做 |
| 09 | 区分完成、取消和跳过 | 取消或跳过的命令不再被算作已执行 | 小 | 与 07 共用结果分类 |
| 10 | 限制并行预览总高度 | 80×24 下 12 个并行任务默认最多占 5 个内容行 | 中 | 复用 04、08，单独评估 |
| 11 | 在收起行保留修改对象 | 一组只改了一个文件时，收起后仍能看到文件名 | 小 | 沿用现有文件去重 |

### 底部状态行的两处改动

审批场景，用户正在等子代理，另一个工具请求授权。省略动画、耗时和右侧已有的子代理标记。

```text
当前     Waiting for 1 subagent
         ╭─ Permission for the bash tool ─────────╮

拟改     Waiting for approval to run bash
         ╭─ Permission for the bash tool ─────────╮

处理后   Waiting for 1 subagent
```

并行场景，Shell 命令先启动，随后开始网页搜索。两个工具都还在工作，Shell 持续写日志。

| 事件 | 当前状态行 | 拟改状态行 |
| --- | --- | --- |
| 启动 Shell | Running command | Running command |
| 启动搜索 | Searching the web | Running 2 tools |
| Shell 追加输出 | Running command | Running 2 tools |
| Shell 完成，搜索继续 | Searching the web | Searching the web |
| 搜索完成，模型继续回答 | Generating | Generating |
| 本轮结束，无其他活动 | 收起 | 收起 |

具体命令与搜索内容继续由正文工具行展示。新状态行不复制参数、路径或模型推理内容，括号里的时间仍代表本轮累计用时。

## 2. 调研依据

### 实际观察

在 WSL 的 LF 副本中核对了源码、依赖锁和回放输入，使用 [capture_scenario](../e2e/e2e/app_server/capture.py) 驱动真实 TUI 和回放服务端。用[已有事件构造器](../e2e/e2e/app_server/events.py)在内存组合事件，读取终端最终帧。没有改动 fixture 或 golden。以下结果说明客户端收到这些事件时的表现，不能据此推断线上发生频率。

| 回放输入 | 实际观察 | 对方案的影响 |
| --- | --- | --- |
| `bash_started` 后推进 UI 时间 4 秒 | 正文已有 `● Shell cargo test · 4s`，底部为 `Running command` | 不再增加第二行重复命令。工具耗时和回合耗时各自保留 |
| 子代理运行，主回合只执行 `self.wait`，再加入审批 | 120、80 列均显示 `Waiting for 1 subagent`，40、30 列只剩 `Waiting`，审批框同时可见。换成提问后在 120、40 列也能复现 | 01 必须在窄屏保留审批语义 |
| 删除 Shell 的 `detail.display.statusText`，或改成纯空格 | 状态行只剩动画、计时和中断提示。再追加输出仍可复现 | 02 同时覆盖新增和更新 |
| Web 连接器新增时显示 `Calling connector`，随后更新输出 | 更新后改成 `Searching the web` | 02 统一通过合并后的类型化条目读取 |
| 活跃 Shell 上叠加 Hook 开始与结束，或叠加重试快照再清除 | Shell 仍在正文中运行，状态行却变成 `Generating` | 03 退出临时状态时重新查询当前回合 |
| Shell 与 `self.wait` 以相反顺序加入 | 相同的活动集合可能显示 `Running command` 或 `Waiting for background work` | 04 只在纯等待时让等待标签接管 |
| `reasoning` 仍为 `in_progress`，只给 `/text` 追加一段内容 | `Thinking` 变回 `Generating` | 05 根据合并后的条目判断，不读取推理正文 |

**现有能力值得保留。** [工具行](../crates/agere-tui/src/ui/transcript/entry/live.rs)已展示具体操作，[刷新逻辑](../crates/agere-tui/src/transcript/commands.rs)会延迟显示短暂的非 Shell 工具，并在完成后短暂保留行。屏幕上可见的行数不能用作运行数量。[等待逻辑](../crates/agere-tui/src/background_work.rs)已经区分模型等待和手动命令，[加载动画](../crates/agere-tui/src/ui/loading/mod.rs)也已经支持用户操作时暂停计时。

### 外部设计参考

- [Gemini CLI 的动态窗口标题](https://geminicli.com/docs/cli/settings/)区分就绪、工作中和需要操作。借鉴其中的状态区分，把需要用户处理的事项排在普通活动之前。
- [Claude Code 的状态行布局](https://code.claude.com/docs/en/statusline)根据终端尺寸控制输出。Agere 还要给右侧 Rail 留位置，因此按实际分到的列宽降级。
- [Nielsen Norman Group 的系统状态可见性原则](https://www.nngroup.com/articles/visibility-system-status/)强调及时、可理解的反馈。这里用下一次已提交的界面帧验收切换，不增加轮询。

## 3. 实施任务

**改动边界**　保持子代理独立视图、启动、失败、后台命令和手动 Shell 的既有分支。只在主回合的加载行处理下面的交接。优先显示已经交给用户的回调，其次保留生效中的重试或 Hook，再显示前台工具、纯等待、推理或普通生成。回合结束后回到原有空闲或队列提示。

**最短复现路径**　在 [waiting_line_narrow.py](../e2e/scenarios/conversation/waiting_line_narrow.py) 的事件序列中，紧跟 `model_wait_started()` 加入 `tool_approval_added(...)` 与 `tool_approval(...)`，沿用审批场景的零输入宽限配置。若保留原来的分步释放，先释放 5 个事件观察等待，再释放 2 个事件观察审批。单测还要检查底层标签，因为渲染层会再次选择文案。

### 01 · 需要用户操作时，优先说明在等谁

- [ ] 在 [loading/line.rs](../crates/agere-tui/src/ui/loading/line.rs) 的 `build` 中，主回合先检查 `LoadingAnim::action_required()`。有阻塞回调时跳过 `only_waiting` 的文案覆盖和 `Waiting` 缩写。无标题的提问要结合 [App::callback_waiting](../crates/agere-tui/src/app.rs) 与当前面板类型兜底。
- [ ] 宽屏沿用 [approval.rs](../crates/agere-tui/src/approval.rs) 和 [question_app](../crates/agere-tui/src/question_app/mod.rs) 给出的标签。窄屏放不下时分别保留 `Approval needed` 或 `Answer needed`。用回调种类决定短文案，禁止按英文字符串猜类型。
- [ ] 测量和绘制走同一分支。沿用原有暂停计时、[中断键提示](../crates/agere-tui/src/ui/interrupt_keys.rs)和队列规则。不要改 `background_work::steerable`，它还影响输入框。
- [ ] 验收时先出现等待，再弹出审批或提问，处理后回到实时状态。回调期间如果所有任务均已结束，应恢复当前有效状态，不能回放旧等待文案。回调尚未交给用户时保留原有输入宽限行为。

### 02 · 统一工具文案，缺字段也能读懂

- [ ] 在 [transcript.rs](../crates/agere-tui/src/transcript.rs) 收拢 `effect_loading_status` 与 `live_status_text` 的选词规则。[event_handler.rs](../crates/agere-tui/src/event_handler.rs) 在新增和补丁合并后，都从已存条目取值，避免新增分支直接用 `unwrap_or_default()`。
- [ ] 首选 [EffectEntry::status_text()](../crates/agere-protocol/src/protocol/effect.rs) 的非空单行文本，保留已有 Web 连接器映射。缺失、全空白时才根据 `kind()` 选择下表短语。无可用条目时沿用已有恢复路径。
- [ ] 验收覆盖缺字段、纯空格、正常自定义标签、连接器、输出增量和恢复会话。正常标签保持原样。终态条目不得触发运行中兜底。

| 已知工具类别 | 建议兜底 |
| --- | --- |
| `shell` | Running command |
| `file_read` / `file_edit` / `file_write` | Reading file / Editing file / Writing file |
| `file_search` / `web_search` / `web_fetch` | Searching files / Searching the web / Fetching URL |
| 其余明确运行中的工具 | Running tool |

### 03 · 结束 Hook 或重试时，找回仍在执行的工具

- [ ] [event_handler.rs](../crates/agere-tui/src/event_handler.rs) 的 `hook_completed` 和 [session_state.rs](../crates/agere-tui/src/session_state.rs) 的重试清除分支共享同一恢复查询。保留原有重试清除条件，不让普通快照重置其他状态。
- [ ] 仅检查 `active_turn_id` 对应的活动条目，优先恢复仍在运行的具体操作。没有可恢复活动才显示 `Generating`。通过 `set_label` 更新，不调用 `restart_loading`。
- [ ] 验收覆盖工具仍在、工具已结束、上一回合遗留工具，以及重试期间出现审批。保留 [手动重试](../crates/agere-tui/src/commands/retry.rs) 行为。当前 [retrying 字段](../crates/agere-protocol/src/protocol/types.rs)只保留有无信息，不能显示重试次数或倒计时。

### 04 · 并行工具显示数量，避免日志抢占主状态

- [ ] 沿用 `turn_entries` 的当前回合边界。只统计明确运行的前台工具，排除 `is_model_wait()`、已结束条目和本地行。后台进程及子代理沿用 Rail 计数，不与工具相加。
- [ ] 纯等待保留 `Waiting for 1 subagent` 等原有文案。等待和一个具体工具并存时显示具体工具。多个工具同时运行时显示 `Running N tools`，剩一个时立即恢复其标签。
- [ ] 计数只影响展示，不覆盖审批、提问、重试、Hook、手动 `!` 命令和子代理独立视图。保留单工具标签供恢复使用。不能用标签字符串识别状态。
- [ ] 仅在活动集合变化时重算。普通输出追加不应改变主状态，不要在 `tick_spin`、宽度测量或绘制中增加历史扫描。若判断补丁是否影响状态代价过高，先交付 01–03，单独评测 04。
- [ ] 验收并行两个 Shell、Shell 与搜索、Shell 与等待、任意完成顺序、取消和失败。即使正文仍短暂保留已完成的工具行，计数也应立即减少。

### 05 · 推理增量不切回通用文案

- [ ] 在 `notification::HISTORY_ENTRY_UPDATED` 合并后，按条目 ID 检查当前回合的 `HistoryEntry::Reasoning` 和 `in_progress()`。单纯追加文本时保持已有推理状态。不得覆盖阻塞回调或更高优先级活动。
- [ ] 推理完成、丢弃或被回答接替后走恢复逻辑。覆盖隐藏推理节点的配置，状态行不展示推理内容。保留[彩蛋开关](../crates/agere-tui/src/ui/loading/easter_eggs.rs)，验收时关闭随机替换。

### 06 · 已结束的空任务不再暗示用户继续等

回放 [完成场景](../e2e/scenarios/rail/tasks_output_completed.py) 和 [失败场景](../e2e/scenarios/rail/tasks_output_failed.py)，把返回页设为 `isFinal=true`、`bytesAvailable=nextCursor=0` 且内容为空。两个窗口的标题已显示终态，正文仍写着 `No output yet`。[输出窗口](../crates/agere-tui/src/ui/task_output.rs) 的 `lines` 当前只根据 `unavailable` 和 `loaded` 选择空态文案。

- [ ] 在已加载、已确认读到最后一页、任务已结束且没有输出时显示 `No output`。仍运行用 `No output yet`，读取中和不可用保持原提示。
- [ ] 复用 [follow.rs](../crates/agere-tui/src/tasks_panel/follow.rs) 的最终页判断和 [shown_state](../crates/agere-tui/src/tasks_panel.rs)。单独收到进程结束、断线或任务从列表消失都不足以证明日志已读完。若需要改协议则延期。
- [ ] 验收最终页为空、最后一页迟到且有数据、读取失败三种情况。不得为了确认空输出额外请求服务端。

## 4. 拆分与验证

**状态行的第一批做 01–03。** 每项先在 [conversation 场景目录](../e2e/scenarios/conversation/)写失败用例，再改 Rust。04 单独提交，05 和 06 可独立安排。正文折叠的任务和用例单列在第 5 节。以下文件名为建议新增项。

| 任务 | 建议场景名 | 关键断言 |
| --- | --- | --- |
| 01 | `waiting_then_approval`、`waiting_then_question` | 同一位置从等待切到用户操作，再恢复。审批期间无错误中断提示 |
| 02 | `running_without_status_text`、`connector_label_stable` | 新增与补丁后均有文案，已有自定义标签不被覆盖 |
| 03 | `hook_returns_to_tool`、`retry_returns_to_tool` | 临时状态结束后正确回到命令，空闲对照组回到生成 |
| 04 | `parallel_tool_count`、`wait_with_running_tool` | 交换启动顺序和输出顺序，状态一致。最后一个工具完成后不残留计数 |
| 05 | `reasoning_delta_status` | 文本增量期间保持推理，结束后正常交接 |
| 06 | `rail/tasks_output_empty_final` | 未读完不宣告为空，终态空输出不再显示 `yet` |

- [ ] 用 [waiting_line_narrow](../e2e/scenarios/conversation/waiting_line_narrow.py)、[approval_hides_interrupt_hint](../e2e/scenarios/conversation/approval_hides_interrupt_hint.py)、[retrying_status](../e2e/scenarios/conversation/retrying_status.py) 和 [settled_call_hands_label_to_running_one](../e2e/scenarios/conversation/settled_call_hands_label_to_running_one.py) 的事件构造器复用现有流程。分步释放事件。最终帧用文本断言，中间状态可拆成短场景或仅在必要时截图。
- [ ] 扩充 [loading_label_live_call.rs](../crates/agere-tui/tests/units/loading_label_live_call.rs) 和 [waiting_line.rs](../crates/agere-tui/tests/units/waiting_line.rs)。覆盖旧回合迟到补丁、审批时暂停计时、当前工具结束及状态恢复。
- [ ] 检查 120、80、40、30 列。相同输入和 Rail 条件下不额外占行，不挤掉原本可见的关键操作。用 `advance` 驱动时间，检查输入光标、滚动位置和鼠标命中区域。
- [ ] 第一批优先跑 `cargo test --no-default-features -p agere-tui --test units loading_label_live_call` 和 `cargo test --no-default-features -p agere-tui --test units waiting_line`。按 [E2E 规则](../e2e/AGENTS.md) 在 LF 的 Linux、macOS 或 WSL 副本运行目标场景和全量 `make test_golden QUIET=1`，本地按 CPU 配置 `E2E_JOBS`。核对已有场景 RPC 无意外变化。
- [ ] 04 额外用同一条命令连续追加 100 段输出，检查活动数量、主文案和已分配行数保持稳定。终端失焦时动画照常推进，见 [blur_keeps_loading_animation](../e2e/scenarios/conversation/blur_keeps_loading_animation.py)。

**本轮暂缓**新任务中心、历史日志持久化、自动重连、无事件倒计时和预计完成百分比。它们涉及额外协议、持久化或缺少可靠依据。长时间没有输出只能说明暂时没有收到新内容，不能判定 Agent 卡死。

<a id="tool-feedback"></a>

## 5. 正文中的执行反馈与自动收起

### 5.1 同一组任务从执行到收起

建议用「测试鉴权模块」这一轮做体验验收。以下是目标画面示意，时间和测试进度仅作示例。`52/100` 是命令实际打印的文本，客户端不推算进度。

**执行中**　测试先启动并持续输出，格式检查随后启动，暂时没有输出。

```text
● Shell  cargo test -p auth                         14s
  └ worker zero: 52/100
● Shell  cargo fmt --check                           2s

Running 2 tools ⠄⠄⠄ (18s Esc/Ctrl+C to interrupt)
```

**有一个调用失败，另一个仍在运行**　失败命令留在原工具组，底部继续显示仍在执行的操作。

```text
⏵ 1 failed · cargo test -p auth
● Shell  cargo fmt --check                           4s

Running command ⠄⠄⠄ (20s Esc/Ctrl+C to interrupt)
```

**全部收起**　结果压缩到一行。只有能展开的条目才画折叠箭头，失败数量使用现有错误样式。

```text
⏵ Ran 2 commands · 1 failed · cargo test -p auth
```

**用户主动查看**　沿用现有两级操作。点击组头只展开调用列表，点击对应命令才看具体输出。`Ctrl+O` 仍按现有语义批量展开。第一次改动不自动弹窗、不移动光标。

```text
⏷ Ran 2 commands · 1 failed
│ ⏷ Failed  cargo test -p auth
│ └ Error: assertion failed: expected 401, got 200
└ ⏵ Ran     cargo fmt --check
```

### 5.2 与 Claude Code 对照

Claude Code 一侧依据公开的终端文档与变更记录，未在真实账号中运行同一作业。Agere 一侧使用本地 PTY 回放。以下行数和阈值均为 Agere 的设计提案。

| 可借鉴的体验 | Agere 已经有的能力 | 本轮取舍 |
| --- | --- | --- |
| Claude Code 在折叠摘要中显示运行耗时，区分失败、被阻止和未执行。[官方变更记录](https://code.claude.com/docs/en/changelog?v=2.1.352) | [实时行](../crates/agere-tui/src/ui/transcript/entry/live.rs)已有耗时，[工具组摘要](../crates/agere-tui/src/ui/transcript/entry/bordered.rs)已有失败数 | 复用计时。补失败对象、取消和跳过，保持结果文字可读 |
| Claude Code 终端全屏下的 [`/focus`](https://code.claude.com/docs/en/commands) 用一行工具摘要保留编辑统计及最终回答 | [TurnDetails](../crates/agere-tui/src/transcript/turn_details.rs) 已可按回合收起，且能单独展开组和调用 | 先让用户在已有收起行看懂结果。保留当前视图设置，不增加新模式 |
| Claude Code 将详细记录和专注视图区分开来。[终端更新说明](https://code.claude.com/docs/en/changelog?v=2.1.352) | [局部折叠](../crates/agere-tui/src/transcript/folds.rs)和 [Ctrl+O](../crates/agere-tui/src/app.rs) 已可用 | 让可展开的收起行有箭头，避免用户为找一个错误展开整段记录 |

### 5.3 回放发现与可勾选改动

#### 07 · 收起后直接指出哪次调用失败

**已复现。** 读两个文件、执行失败的 `cargo test -p auth`、再成功执行 `cargo fmt`。默认收起为 `Read 2 files, ran 2 shell commands, 1 failed`。点击组头才看到两条命令，两条都写着 `Ran`。再点击失败命令才看到错误。打开 `collapseTurnDetails` 后，同一组回放最外层只剩 `Worked for <1s · 4 tool calls`。

- [x] 折叠组头只保留计数、失败数和运行数：`⏵ Ran 8 shell commands · 6 failed · 1 running · 38s`。失败数是历史，运行数是当前，二者独立变化；后续成功不抹去失败数，也不被失败数盖住。
- [x] 失败调用的标题不进折叠行。点击 `N failed` 以 `tool-group-failures:` 键只展开失败项，轨道在最后一条失败项上收口；点击组头展开全部，两种折叠互斥。
- [x] 窄屏按字段优先级降级：先丢耗时，再把计数去掉名词（`Ran 18 · 6 failed`），最后只留失败数；任何长文本都不能挤掉计数和失败数。
- [x] 最外层 [Worked for 摘要](../crates/agere-tui/src/transcript/turn_details.rs) 已显示 `Worked for 18s · 4 tools · 1 failed`，按用户消息分段。
- [x] 场景：[folded_failure_target](../e2e/scenarios/conversation/folded_failure_target.py)、[folded_failure_recovery](../e2e/scenarios/conversation/folded_failure_recovery.py)、[folded_summary_width](../e2e/scenarios/conversation/folded_summary_width.py)、[folded_failures_click](../e2e/scenarios/conversation/folded_failures_click.py)。

- [x] [失败筛选](../e2e/scenarios/conversation/folded_failure_hold_filter.py)在暂留期间也只显示失败项。[WSL 长命令](../e2e/scenarios/conversation/shell_title_diagnostic.py)显示实际探测命令及末行错误。单击展开长命令结果时保留开头 8 行和结尾 24 行，点击省略行或使用 `Ctrl+O` 可读完整结果。

#### 08 · 谁在输出，就让用户看见有用的一行

- [x] [自动预览](../crates/agere-tui/src/transcript/commands.rs)优先显示最先产生有效输出的任务。其他任务开始输出时，正在阅读的进度保持可见。原任务结束或连续 10 秒没有新输出时，可以切换到仍在输出的任务。
- [x] 自动预览复用 [output_tail](../crates/agere-tui/src/ui/transcript/entry/live.rs) 和已有刷新期限，单任务最多显示三行尾部输出。
- [x] [先输出的任务](../e2e/scenarios/conversation/parallel_owner_order.py)与[静默后交接](../e2e/scenarios/conversation/parallel_owner_handoff.py)覆盖启动顺序和输出顺序不一致的情况。

#### 09 · 收起前后始终区分执行、取消、跳过

**已复现。** 对正在运行的 Shell 分别发送 `cancelled`、`skipped` 终态。两次收起后均为 `Ran 1 shell command`，跳过一次再成功一次会显示 `Ran 2 shell commands`。

- [x] 实时行、单条摘要和工具组共用 `EffectOutcome`。显式 `cancelled` 显示 `Cancelled`，`skipped` 显示 `Skipped`，两者均不加入普通执行次数。缺少明确结果时不推断成功或拒绝。
- [ ] 例如一条成功、一条跳过显示 `Ran 1 command · 1 skipped`。全部取消时只显示 `Cancelled` 和可用短标题。保留现有展开详情，不根据错误字符串判断授权结果。
- [x] [取消与跳过](../e2e/scenarios/conversation/folded_command_outcomes.py)、[窄屏取消](../e2e/scenarios/conversation/folded_narrow_cancelled.py)和[缺失结果](../e2e/scenarios/conversation/settled_no_result.py)分别检查各类结局。
- [x] [取消原因](../e2e/scenarios/conversation/cancelled_body.py)展开后保留 `Cancelled` 标签。[缺少结果的调用](../e2e/scenarios/conversation/no_result_loading.py)结束后退出底部运行计数。

#### 10 · 并行工具再多也不要挤走整屏对话

- [x] [手动展开的日志](../e2e/scenarios/conversation/parallel_user_open.py)单独显示，[任务结束后](../e2e/scenarios/conversation/parallel_user_settled.py)仍可阅读。运行数按调用统计，即使[多个任务读取同一文件](../e2e/scenarios/conversation/parallel_same_path.py)也分别计数。
- [x] 在 `Ctrl+X` 导航中选中 [`+N more running`](../e2e/scenarios/session_nav/open_more_running.py)，按 Enter 展开当前组。搜索可定位到[组内长命令](../e2e/scenarios/transcript_search/grouped_long_title.py)和[长日志中间的匹配行](../e2e/scenarios/transcript_search/long_log_middle.py)。
- [x] 同一收起组按可用高度的三分之一分配预览行，最少 2 行、最多 10 行。80×24 回放中可用 6 行，可显示 4 个标题、1 行当前输出、1 个展开入口。无输出时可以多放一个标题。若空间不足先减少次要标题，尽量保住当前输出。已结束的失败摘要、手动展开、审批和提问不受此限制。
- [x] 保留有输出的任务和最早仍在运行的任务，余量按稳定的原顺序分配。已显示的任务不重复计算，`+9 more` 只数实际隐藏的活动调用。无隐藏项就不画入口。
- [x] 复用原工具组键，确保只有运行中工具、还没有已完成摘要时也能展开。同步检查[布局缓存](../crates/agere-tui/src/ui/transcript/layout.rs)、[鼠标命中](../crates/agere-tui/src/ui/transcript/viewport.rs)、[键盘导航](../crates/agere-tui/src/session_nav/items.rs)和搜索定位。仅隐藏绘制会留下不可见的操作目标。
- [x] [并行预览](../e2e/scenarios/conversation/parallel_preview_budget.py)覆盖 1、2、6、12 个任务、完成、缩放和手动展开。[跨组预览](../e2e/scenarios/conversation/parallel_activity_budget.py)检查隐藏数只计算当前组，[乱序结束](../e2e/scenarios/conversation/parallel_result_order.py)检查最后完成的命令接替旧失败。

```text
● Shell  job-0                                14s
  └ worker zero: 52/100
● Shell  job-1                                12s
● Shell  job-2                                10s
⏵ +9 more
```

#### 11 · 保留最有辨识度的修改对象

**已复现。** 读取、编辑 `src/auth.rs` 后运行格式检查，收起行只报告读取、编辑和命令的数量。过一会儿再看，很难从连续的相似摘要中找到这次修改。

- [ ] 只有一个成功修改的文件时，优先展示 `Edited auth.rs · Ran 1 command`。有余量再补读取统计。多个文件保留计数。如果同名有歧义且空间允许，使用可区分的最短可见路径。
- [ ] 复用已有文件去重和显示路径。失败信息优先于文件名。没有可靠的统计就不显示增删行数，避免多次改同一文件时把累计改动当作最终 diff。
- [ ] 拟增 `conversation/folded_edit_target`。覆盖同一文件多次编辑、两个同名文件、中文长文件名、失败编辑，并确认 [live_edit_preview](../e2e/scenarios/conversation/live_edit_preview.py) 的实时预览仍然有效。

### 5.4 最小交付顺序与验收

1. **先把结果说准确。** 07 的工具组摘要与 09 共用分类。先覆盖单条和工具组，再补最外层。验收时只看收起画面，应能定位失败、取消和跳过。
2. **再保住有效输出。** 08 可独立做，先用两条命令验收。11 也可以独立交付。
3. **最后再限制总高度。** 10 涉及折叠、定位和命中，收益主要集中在高并发会话。用 80×24 的压力场景确认节省空间，再决定其他尺寸的阈值。

复用 [tool_group_membership](../crates/agere-tui/tests/units/tool_group_membership.rs)、[transcript_tool_group](../crates/agere-tui/tests/units/transcript_tool_group.rs)、[turn_details](../crates/agere-tui/tests/units/turn_details.rs) 和第 4 节的 E2E 门禁。工具结果以结构化状态为准，不能从 stdout 中的 `failed` 字样推断，不能把工具历史失败数解释成最终任务失败。
