# 使用与配置

面向在终端里跑 `agere-tui` 的人,以及围绕它写脚本的人。协议细节见 [protocol.md](protocol.md);从零实现一个 agent 见 [integration.md](integration.md)。

---

## 1. 四种启动形态

```sh
# 交互式,连默认后端(见 §3 解析优先级)
agere-tui

# 交互式,进程内 mock,不依赖任何外部 agent
agere-tui --mock-server

# 交互式,连一个自己拉起的外部 agent
agere-tui --server-cmd "python3 my_agent.py"

# 无头:发一次提问,打印回答,退出
agere-tui --server-cmd "python3 my_agent.py" -p "解释这个仓库"
```

`--mock-server` 是零依赖自测的入口:内置 agent 只做 `echo: <你的输入>`,用来验证终端、渲染与键位,不验证协议实现。

---

## 2. CLI 参数

### 2.1 后端连接(最常改的部分)

| 参数 | 说明 |
| :--- | :--- |
| `--server-cmd <CMD>` | 以 stdio 拉起 agent 子进程。整串命令行按 shell 规则切分。等价 env `AGERE_AGENT_CMD` |
| `--connect <URI>` | 连已有服务端:`unix:///path.sock`、`tcp://127.0.0.1:PORT`、`wss://host/path` |
| `--mock-server` | 进程内 mock agent |
| `--agent <NAME>` | 选 `agents.toml` 中的命名条目 |

优先级与冲突处理见 §3.2。

### 2.2 会话

| 参数 | 说明 |
| :--- | :--- |
| `[INITIAL_PROMPT]` | 位置参数:交互模式的初始提问,或(带 `-p` 时)提问本身 |
| `-c, --continue` | 续接本终端在该目录的上一会话,没有则取该目录最近一个 |
| `--resume [<ID>]` | 恢复会话;不带 ID 时弹交互选择器 |
| `--session-id <UUID>` | 用指定 ID 新建会话,便于以后 `--resume` |
| `--workdir <DIR>` | 运行前切换目录(env `AGERE_CWD`) |
| `--add-dir <DIR>` | 追加可访问目录,可重复 |
| `--worktree [<NAME>]` | 在 `$AGERE_HOME/worktrees` 下的 git worktree 里运行;不带 NAME 时按提问或随机名新建 |
| `--trust` | 本次运行信任当前目录(跳过一次信任闸门) |

### 2.3 模型与审批

| 参数 | 说明 |
| :--- | :--- |
| `--model <ALIAS>` | 覆盖 `active_model`,仅新会话,不持久化 |
| `--thinking <LEVEL>` | `off`/`low`/`medium`/`high`/`xhigh`/`max`,其他词原样发送,仅新会话 |
| `--approval-policy <NAME>` | `ask`、`accept-edits`、`smart-approve`、`auto-approve` |
| `--auto-approve`(别名 `--yolo`) | 所有工具调用不询问 |
| `--smart-approve` | 自动放行安全调用,只对高风险询问 |
| `--enabled-tools` / `--disabled-tools` | 工具白/黑名单,可重复 |
| `--setup` | 配好 API key 后退出 |

### 2.4 无头模式专用

| 参数 | 说明 |
| :--- | :--- |
| `-p, --prompt [<TEXT>]` | 进入无头模式;不给 TEXT 时从 stdin 或 `--prompt-file` 读 |
| `--prompt-file <PATH>` | 从文件读提问 |
| `--output <FMT>` | `text`(默认)、`json`、`streaming` |
| `--output-dir <DIR>` | 每次退出都写 `export.json` 与会话日志副本到该目录 |
| `--system-prompt-file <PATH>` | 替换 agent 自身系统提示词正文 |
| `--max-turns` / `--max-tokens` / `--max-price` | 预算上限,触及即停 |
| `--time-limit <SECONDS>` | 到点中断、写导出、退出 3;`SIGTERM` 同效 |

### 2.5 子命令

| 子命令 | 用途 |
| :--- | :--- |
| `mcp` | 不启动会话,直接管理 MCP 服务端配置 |
| `config` | 不启动会话,打印配置结构 |
| `logout` | 清理已存凭证 |

子命令 `status` / `stop` 只在共享服务器客户端(enabled 编译)里注册;常驻版本里这两个词会被当成初始提问。

---

## 3. `agents.toml`

把常用后端命名,免得每次写 `--server-cmd`。文件位置:`$AGERE_CONFIG_DIR/agents.toml`,否则 `~/.config/agere/agents.toml`。

```toml
default = "local-echo"

[agents.local-echo]
command = ["python3", "/path/to/agent.py"]
cwd = "/path/to/workspace"          # 可选
env = { MODEL_PROVIDER = "custom" } # 仅 command 可用

[agents.daemon]
connect = "unix:///tmp/my-agent.sock"

[agents.team]
connect = "wss://agent.example.com/atp"
auth_env = "TEAM_AGENT_TOKEN"       # 推荐:只写变量名
# auth_token = "literal-token"      # 与 auth_env 互斥
```

### 3.1 字段约束

| 字段 | 适用 | 约束 |
| :--- | :--- | :--- |
| `default` | 文件级 | 无 `--agent` 且无 `AGERE_AGENT` 时使用 |
| `command` | 条目级 | 字符串数组;与 `connect` **互斥** |
| `connect` | 条目级 | 合法 URI;与 `command` **互斥** |
| `cwd` | 两者 | 可选 |
| `env` | 仅 `command` | 传给子进程;配 `connect` 会报错 |
| `auth_token` | 仅 `connect` | 字面量 token |
| `auth_env` | 仅 `connect` | 承载 token 的环境变量名;与 `auth_token` 互斥 |

解析失败会明确报出条目名与原因(`agents.x cannot specify both \`command\` and \`connect\``)。宁可报错也不猜测。

### 3.2 解析优先级

从高到低,先命中者胜:

1. `--mock-server`
2. `--connect <URI>`
3. `--server-cmd <CMD>` / `AGERE_AGENT_CMD`
4. `agents.toml` 的 `--agent` / `AGERE_AGENT` / `default`
5. 内置默认 `Launch`:`AGERE_APP_SERVER_CMD` / `AGERE_APP_SERVER_BIN` 在这一层生效

只要环境里设了非空的 `AGERE_REPLAY_FIXTURE`、`AGERE_APP_SERVER_CMD` 或 `AGERE_APP_SERVER_BIN`,第 4 步整层跳过(`--agent` 也不例外),直接落到第 5 步。这是已知缺口(台账 A5,见 [architecture.md](architecture.md) §10):要用 `agents.toml` 的后端,先去掉这些变量;或改用 `--server-cmd` / `--connect`,它们在第 2、3 步,不受影响。

排查:

```sh
env | grep -E '^(AGERE|AGERE)'    # 看有没有残留
AGERE_AGENT=my-agent agere-tui   # 显式指定条目
```

---

## 4. 键位

没有配置文件可改键;下面是编译期的固定绑定。来源:`crates/agere-tui/src/keymap.rs`(编辑键)、`crates/agere-tui/src/input.rs`(全局键)、`crates/agere-tui/src/input/ctrl_c.rs`(Ctrl+C 梯)、`crates/agere-tui/src/input/esc.rs`(Esc 梯)。

### 4.1 编辑键(输入框有焦点时)

| 键 | 作用 |
| :--- | :--- |
| `Enter` | 提交 |
| `Ctrl+J` / `Ctrl+M` / `Shift+Enter` / `Alt+Enter` | 换行(后两者取决于终端是否区分上报) |
| `Tab` / `Shift+Tab` | 补全;有立即提交的待办时 Tab 先执行它 |
| `↑` / `↓`(`Ctrl+P` / `Ctrl+N` 同义) | 浏览输入历史 |
| `Ctrl+R` | 反向搜索输入历史 |
| `Ctrl+A` / `Ctrl+E` | 行首 / 行尾(`Cmd+←` / `Cmd+→` 同义) |
| `Ctrl+B` / `Ctrl+F` | 左移 / 右移一个字符 |
| `Alt+B` / `Alt+F` | 左移 / 右移一个词(macOS 终端的 Option+←/→) |
| `Ctrl+W` / `Alt+Backspace`(`Ctrl+Alt+H`) | 删除左边一个词 |
| `Alt+D` | 删除右边一个词 |
| `Ctrl+U` / `Ctrl+K` | 删到行首 / 删到行尾 |
| `Ctrl+Shift+K` | 删除整行 |
| `Ctrl+H` | 退格(部分终端的 Backspace 字节) |
| `Ctrl+S` | 暂存草稿,再按恢复 |
| `Ctrl+Y`(Unix) | 有选区则复制,否则把 kill 缓冲区粘回输入框 |
| `Cmd+Z` / `Cmd+Y` | 撤销 / 重做(Unix 上 `Ctrl+Z` 保留给挂起,`Ctrl+Y` 是 yank) |
| `F6` / `F7` | 选中整行 / 全选 |
| `Shift+←` `Shift+→` `Shift+Home/End` | 扩展选区 |

### 4.2 全局键

| 键 | 作用 |
| :--- | :--- |
| `Ctrl+C` | **梯式**:按当前状态决定做什么,见 §4.3 |
| `Ctrl+D` | 输入框非空:删除光标右侧字符;输入框为空:退出 |
| `Esc` | 关闭最上层弹层;在对话上按两次回到上一条消息(等同 `/rewind`) |
| `Ctrl+Shift+C` / `Cmd+C` | 复制选区或最后一条回答 |
| `Ctrl+V` / `Alt+V` | 粘贴剪贴板里的图片 |
| `Ctrl+T` | 语音录制开关(需 `voice` feature) |
| `Ctrl+O` | 折叠 / 展开工具调用 |
| `Ctrl+\` 或 `Ctrl+4` | 调试控制台(等同 `/debug`) |
| `Ctrl+/` / `Ctrl+7` / `Ctrl+_` / `Ctrl+Shift+:` | 对话搜索 |
| `Ctrl+X` | 从输入框进入侧栏(工具、计划、子代理等窗口) |
| `Alt+\` / `Cmd+\` | 计划(todo)侧栏 |
| `Shift+Tab` | 切换 agent(会话页上是向上导航) |
| `Shift+↑` / `Shift+↓` | 对话区滚动 5 行 |
| `Ctrl+Z`(Unix) | 挂起进程(`fg` 恢复) |

### 4.3 Ctrl+C 梯

`Ctrl+C` 不是"立即退出",而是从上到下找第一条命中的规则(`input/ctrl_c.rs::step`):

| 顺序 | 条件 | 动作 |
| :---: | :--- | :--- |
| 1 | 服务端已断开 | 退出 |
| 2 | 代理设置页 | 复制当前字段 |
| 3 | 正在录音 / 压测运行 | 取消录音 / 停止压测 |
| 4 | 反向搜索打开 | 关闭它 |
| 5 | 队列里有选中项 | 移除选中的排队消息 |
| 6 | 输入框里有选区 | 复制选区 |
| 7 | 侧栏窗口打开 | 关闭窗口 |
| 8 | 会话页 / 循环页打开 | 关闭 |
| 9 | 正在查看子代理 | 首次警告,再按退出 |
| 10 | 输入框非空 | 清空输入框 |
| 11 | **上一按已是 Ctrl+C**(已"装填") | 退出 |
| 12 | 审批 / 提问弹层打开 | 拒绝 / 取消 |
| 13 | 朗读中 | 停止朗读 |
| 14 | 回合进行中 | 中断回合 |
| 15 | 其余 | 装填退出;再按一次执行第 11 条 |

所以"想退出却把输入清空了"是第 10 条,再按一次即可。第 12 条把审批放在装填之后,是为了避免用户按 Ctrl+C 退出时误拒一个没看清的审批。

### 4.4 焦点面

键盘归属按"最上层拥有焦点"决定:弹层(picker、审批、搜索)> 侧栏窗口 > 输入框。弹层打开时,除 `Ctrl+C` 梯、`Ctrl+\`、复制键以外的输入都归弹层;`Esc` 只关最上层一层。

---

## 5. 环境变量

| 变量 | 作用 |
| :--- | :--- |
| `AGERE_CONFIG_DIR` | `agents.toml` 所在目录,默认 `~/.config/agere` |
| `AGERE_AGENT` | 等价 `--agent` |
| `AGERE_AGENT_CMD` | 等价 `--server-cmd` |
| `AGERE_AUTH_TOKEN` | `wss://` 的 Bearer token;被 `agents.toml` 的 `auth_token`/`auth_env` 与 `--connect` 覆盖 |
| `AGERE_HOLD_TOKEN` | 远程共享的会话持有权令牌,进 `atpHello.holdToken` |
| `AGERE_CONNECT_TOKEN` | **仅定义未使用**;本地端点当前不鉴权 |
| `AGERE_HOME` | 会话、worktree、插件等本地存储根目录;默认 `~/.agere`。应用服务端以 `AGERE_HOME` 收到同一路径 |
| `AGERE_CWD` | 等价 `--workdir` |
| `AGERE_THEME` | 覆盖主题 |
| `LOG_LEVEL` / `LOG_MAX_BYTES` | 日志级别与单文件上限 |
| `NO_COLOR` / `TERM` / `COLORTERM` | 终端能力探测输入 |
| `EDITOR` / `VISUAL` | 外部编辑器 |
| `BROWSER` | 打开 URL 时优先使用 |
| `AGERE_API_KEY` | 由具体后端读取,客户端只做预检 |

`AGERE_REPLAY_*`、`AGERE_APP_SERVER_*`、`AGERE_STARTUP_TIMINGS` 属于测试与内部开关,不面向用户,见 [development.md](development.md)。

---

## 6. Slash 命令

`/` 开头的命令由客户端拦截,其余内容发送给 agent。完整列表取自 `crates/agere-tui/src/commands/commands.rs`,以该文件为准。

| 命令(含别名) | 作用 |
| :--- | :--- |
| `/help` | 帮助 |
| `/clear`、`/new` | 清空当前对话,可附带种子提问 |
| `/compact` | 压缩历史,可附指令 |
| `/retry` | 重试失败或中断的回答,可附追加指令 |
| `/rewind` | 回退到某条消息(Esc 两次等效) |
| `/branch`、`/fork` | 复制当前对话为新会话 |
| `/resume`、`/continue` | 打开会话页恢复 |
| `/sessions` | 会话页,按项目分组 |
| `/rename` | 重命名会话 |
| `/cd` | 把会话迁到另一个目录 |
| `/storage` | 磁盘占用与旧会话清理 |
| `/find` | 在对话与工具输出里搜索 |
| `/raw` | 以原始 Markdown 显示回答,便于复制 |
| `/copy` | 复制最后一条回答 |
| `/paste-image` | 从系统剪贴板粘贴图片 |
| `/model` | 切换模型 |
| `/thinking`、`/effort` | 切换思考级别 |
| `/config` | 编辑配置项 |
| `/reload` | 从磁盘重载配置、指令与技能 |
| `/status` | 统计、模型与提供方详情 |
| `/context` | 上下文占用明细 |
| `/whoami` | 已登录用户、工作区与套餐 |
| `/logout` | 登出并清除凭证 |
| `/proxy-setup` | 代理与证书设置 |
| `/theme` | 主题 |
| `/goal` | 设置或查看长期目标 |
| `/loop` | 管理定时循环,或直接 `/loop [schedule] [prompt]` |
| `/agent` | 列出或切换 agent |
| `/mcp`、`/connectors` | MCP 与连接器;`add <url> [--transport ...]`、`status`、`login <alias>`、`logout <alias>` |
| `/plugins` | 本会话插件 |
| `/reload-plugins` | 重新固定插件并报告变化 |
| `/skills` | 技能浏览与管理 |
| `/trusted-folders` | 信任目录管理 |
| `/hooks` | 钩子浏览与编辑 |
| `/voice` | 语音设置(需 `voice` feature) |
| `/pr` | 本会话的 PR / MR |
| `/data-retention` | 数据保留信息 |
| `/log` | 当前交互日志路径 |
| `/log-level` | 改变本终端或持久化的日志级别 |
| `/debug` | 调试控制台 |
| `/stress` | 用重复条目压渲染,`/stress 500` 之类 |
| `/exit`、`:q`、`:quit`、`exit`、`quit` | 退出 |

`/whoami`、`/logout`、`/status` 等文案里仍有写死的厂商字样(Agere),这是未完成的去品牌化,见 [architecture.md §10](architecture.md#10-缺口台账) 的 A7。

---

## 7. 无头模式

### 7.1 三种输出

```sh
agere-tui -p "hi" --output text       # 纯文本回答
agere-tui -p "hi" --output json       # 助手条目数组,缩进 JSON
agere-tui -p "hi" --output streaming  # NDJSON,每行一个条目
```

`json` 与 `streaming` 输出的是**助手消息条目本身**(`id`、`turnId`、`role`、`content`),不是包了一层的外壳。已实测:

```json
[
  {
    "id": "a-1",
    "turnId": "turn-1",
    "type": "message",
    "role": "assistant",
    "generationStatus": "completed",
    "content": [{ "type": "text", "text": "echo: json probe" }]
  }
]
```

### 7.2 退出码

| 码 | 含义 |
| :---: | :--- |
| `0` | 正常结束 |
| `1` | 用法错误或配置错误 |
| `2` | 基础设施失败(拉不起 agent、传输断开) |
| `3` | 被上限或外部终止:回合数、token、价格、时间上限、`SIGTERM`、长度截断、拒答 |
| `4` | 主动中止 |

脚本里判断"agent 没起来"就看 `2`;判断"预算用尽"看 `3`。

### 7.3 导出

`--output-dir DIR` 让每次退出都落盘:

- `export.json` — 客户端版本、生效配置、token 用量、成本、停止原因、结果
- `session/` — 会话日志副本

`--time-limit` 到点也会先写导出再以 `3` 退出,适合放进 CI 当超时兜底。

### 7.4 退出码与 `error.code`

`0`/`1`/`2`/`4` 由客户端决定;`3` 由回合结束原因决定。`turn/completed` 的 `turn.error.code` 到退出码的映射:

| `error.code` | 退出码 | 含义 |
| :--- | :---: | :--- |
| `invalid_api_key` / `invalid_model` / `pricing_unavailable` | `1` | 配置问题,改环境再来 |
| `turn_limit` / `token_limit` / `price_limit` / `deadline` | `3` | 预算用尽(`--max-*`、`--time-limit`) |
| `terminated` / `length` / `refusal` | `3` | 外部终止、截断、拒答 |
| `aborted` | `4` | 用户中止 |

`stopReason` 只认 `end_turn` / `limit` / `length` 三个值,其他值按 `end_turn` 处理。

### 7.5 CI 配方

```sh
# 1. 只要回答文本,失败即失败
agere-tui -p "总结 git diff" --output text > summary.md

# 2. 结构化:取最后一条助手消息的纯文本
agere-tui -p "列出改动文件" --output json \
  | jq -r '.[-1].content[] | select(.type=="text") | .text'

# 3. 流式:每行一个条目,边到边处理,末尾统计条目数
agere-tui -p "review" --output streaming | jq -c '{id, generationStatus}'

# 4. 超时兜底:60 秒到点中断,导出到 out/,退出 3
agere-tui -p "大任务" --time-limit 60 --output-dir out/
rc=$?
[ "$rc" -eq 3 ] && echo "超时,见 out/export.json 的 stopReason"

# 5. 预算封顶 + 固定会话 ID 便于追溯
agere-tui -p "重构" --session-id "$(uuidgen)" --max-turns 10 --max-price 0.50
```

要点:

- `--output json` 输出的是**数组**,空数组表示没有任何已完成助手条目;不要用 `[0]` 直接取。
- `streaming` 包含 `in_progress` 的中间态条目,只要最终结果时按 `generationStatus == "completed"` 过滤。
- `--time-limit` 与外部 `timeout(1)` 的区别:前者走协议中断并写导出,后者只是杀进程。
- 无头模式下客户端层**一律自动拒绝回调**(`headless/session.rs` 调用 `set_deny_callbacks(true)`,没有 UI 可以问),收到审批就回 `deny`。要让工具真正执行,只能让 agent **不发起审批**:`--approval-policy auto-approve` / `--auto-approve` 会随会话配置发给服务端,由服务端据此跳过询问;客户端不会代为批准。

---

## 8. 排障速查

| 现象 | 原因 | 处理 |
| :--- | :--- | :--- |
| 启动时打印 "Reading API keys from the macOS Keychain" | 预检提示,启动子进程时总会打印 | 无实际影响;配好环境变量后不再需要 Keychain |
| 配了 `agents.toml` 却连不上期望的后端 | 环境里有 `AGERE_REPLAY_FIXTURE`、`AGERE_APP_SERVER_CMD` 或 `AGERE_APP_SERVER_BIN`(整层跳过 `agents.toml`),或 `--server-cmd` / `--connect` 排在 registry 前面 | 去掉这些变量或参数;优先级见 §3.2 |
| 连 `unix://` / `tcp://` 报连接失败 | 服务端没在监听,或 socket 路径不对 | 先确认监听;本地端点不做鉴权,失败一定是路径/权限问题 |
| `--connect` 到 `wss://` 报握手失败 | `atpHello` 被拒,或 `remote` feature 没编进去 | 看服务端 `atpHello.error`;确认默认 feature 含 `remote` |
| 中文/emoji 输入错位 | 终端未上报宽度或字体不全 | 换等宽字体;`TERM`/`COLORTERM` 影响探测 |
| tmux 下键位异常 | 未正确处理 tmux 的转义序列 | 客户端有 tmux 适配,若仍异常报告 `TERM` 与 `TMUX_PANE` |
| `--output json` 为空数组 | agent 没发 `turn/completed` 的 `finalAnswer`,也没有已完成助手条目 | 见 [integration.md §8](integration.md#8-排障) |
| 退出挂起数十秒 | agent 没应答 `session/stop` | 应答后退出;客户端有 `SHUTDOWN_GRACE` 兜底 |
| `--worktree` 报 git 错误 | 当前目录不是 git 仓库,或 `$AGERE_HOME` 权限不足 | 先确认 git 状态与目录权限 |

## ACP 子代理

使用支持外部执行绑定的本地 Agere 服务端，并在服务端配置相应的启动器。输入 / 后，菜单列出当前会话可用的插件命令。选择 /agy 或直接输入 /agy plan 和任务说明。提交会经过普通提示队列，服务端在入队和开始时核对插件版本。外发前请检查接收方、摘要和清单中的每个文件。一次授权允许适配器补读和搜索这些文件的完整内容。

运行时，点击 ACP 可进入外部子会话。普通子代理仍显示在 Agents。两组各自计数，当前子任务可单独停止。适配器报告进度时，子会话标题显示已完成的计划步骤数、进行中的工具数和失败数。列表下方最多显示最近三条工具活动，包括序号、类型和状态。旧版服务端没有这些字段时仍显示原来的标题。

返回 Main 查看计划。`/agy plan` 到此停止。`/agy` 可在主会话选择 **Implement once** 交回 Agere 执行，或选择 **Decline** 只保留计划。外发与实施分两次确认，原生工具权限保持不变。

支持复审的插件还提供 **Implement and review**。实施成功且会话空闲时，主会话会重新询问是否共享变更文件。发现阻塞项后，**Fix once** 只确认一次修复，**Fix and re-review** 在修复成功后再申请最后一次复审。复审只覆盖批准清单里的文件。
