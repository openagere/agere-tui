# 未决事项

本文件收集改名、默认目录与钥匙串改名之后仍未解决的事。缺口台账的细节仍在 [architecture.md §10](architecture.md#10-缺口台账),这里只写待办、原因与下一步,不重复台账正文。

## 一、需要先决定的两项

### 1. 钥匙串读写名不一致

- **现状**:客户端读取服务名 `ai.openagere.com`(OIDC 为 `ai.openagere.com.oidc`),见 `crates/agere-tui/src/credentials/keyring.rs`。客户端从不写钥匙串,写入由服务端的 `setup/store-credential` 完成。原代码注释(`git show 4b2a2e4:crates/agere-tui/src/credentials/keyring.rs`,Windows 段)写明服务端以 `ai.agere` 写入。
- **影响**:应用里保存的密钥,以及旧的 `ai.agere` 条目,客户端的本地查找都读不到。受影响的是启动前探测(`default_key_present`)和音频/TTS 的客户端凭据(`resolve_request_credential`)。服务端用自己的密钥握手,理论上聊天仍能用,但没有在真实服务端上验证。
- **选项**:
  - (a) 客户端同时读取新旧两个服务名,过渡期后删除旧名。改动最小,**推荐**。
  - (b) 服务端改为写入新名。服务端是外部 Agere 代码,本仓库改不了;也可以在 bridge 层映射。
  - (c) 维持现状。旧密钥要重新录入,但录入后客户端本地仍读不到,直到 (a) 或 (b) 完成。
- **下一步**:确认服务端实际写入的服务名(需要看 agere-app-server 源码),再选 (a) 或 (b)。

### 2. 默认目录迁移与 `AGERE_HOME` 传递

- **现状**:默认家目录已从 `~/.agere` 改为 `~/.agere`(`crates/agere-client/src/utils/paths.rs`)。旧数据(`.env` 里的密钥、会话、agents、插件、历史)不再默认读取,也没有被移动。
- **为什么要传 `AGERE_HOME`**:上游服务端读取的是 `AGERE_HOME`,`agere-bridge` 的 `translate::upstream_env` 也按此设计。客户端把解析出的家目录以 `AGERE_HOME` 传给子进程(`transport/child.rs`、`shared_server/spawn.rs`)。否则客户端从 `~/.agere/.env` 读入的密钥会被从子进程环境里剔除,而服务端只读 `~/.agere/.env`,密钥就丢了。这一点只依据仓库内 bridge 的设计,没有在真实的 agere-app-server 上验证。
- **选项**:
  - (a) 先不迁移,需要旧数据的人设置 `AGERE_HOME=$HOME/.agere`。无需改代码,**推荐**。
  - (b) 首次启动时把 `~/.agere` 复制到 `~/.agere`。要定:复制还是移动、冲突怎么办、要不要先询问。
  - (c) 撤回默认改动,回到 `~/.agere`。
- **下一步**:决定迁移方式;用真实服务端确认 `~/.agere` 下的 `.env` 与会话能被读到。

## 二、缺口台账的待办

编号沿用 [architecture.md §10](architecture.md#10-缺口台账)。

| 编号 | 事项 | 下一步 |
| :--- | :--- | :--- |
| A1 | 真正的 TUI 仍走 legacy `App`,`agere-tui-core` 与 `agere-tui-ui` 未接线 | 按 [architecture.md §6](architecture.md#6-两轨并行legacy-app-与-store--renderer) 迁移 |
| A2 | `Branding` / `Capabilities` 无消费方 | 接线后服务端才能隐藏未实现的功能 |
| A3 | 本地端点无鉴权,`CONNECT_TOKEN_ENV` 只有定义 | 开放本地端点前加鉴权 |
| A4 | `tcp+tls://` 未实现 | 加密远程目前只能用 `wss://` |
| A5 | `agents.toml` 被 legacy 启动变量压过 | 修复前,测试进程要隔离 `AGERE_CONFIG_DIR`,否则本机配置会抢先生效 |
| A6 | `shared_server` 仍用自有握手(`agereHello`) | 统一到 `SharingState` |
| A7 | 约 25 个源文件仍含 `Agere` 字样(如 `/logout`、`/whoami` 的文案) | 逐处替换文案 |
| A8 | 默认 `Launch` 指向 `uv run ... agere-app-server` | 无后端时报错应指向配置,而不是 uv |
| A9 | 4 个文件直接使用 `reqwest` | 收进统一的 HTTP 边界 |
| A12 | `agere-tui -- <cmd>` 未实现,`--` 已是提示词分隔符 | 另选语法(如 `--exec`);现用 `--server-cmd` 或 `agents.toml` |
| A13 | `--mock-server` 只回显,没有流式、中断、审批 | 补齐后 REFACTOR_PLAN Phase 1 的验收才算完成 |
| A14 | 18 个金标场景已 `skip`:9 个依赖 `/whatsnew`、`/release-notes` 与弹窗,2 个金标菜单列着这两个命令,3 个依赖 `Update now` 更新流程,2 个依赖 VS Code 推广链接,另 2 个原因未查明 | 实现对应功能,或删除场景;不要为被跳过的场景重录金标(会固化缺失的功能) |

## 三、有意保留的名字

这些名字不改,原因写在这里,免得以后当作遗漏:

- 内部标识:函数 `agere_home()`、结构体字段 `agere_home`、目录 `agerehistory`、临时文件前缀 `.agere-` / `.agerehistory.`、日志文件 `agere-tui.log`。只影响内部,不影响用户可见行为,改动面大。
- 项目级 `.agere/`(`skills.toml`、`hooks.toml`、`AGENTS.md`)与插件目录 `ai.agere/`:由服务端读取,是契约,改名会让已有配置失效。
- 上游文档原文,如 `crates/agere-tui/tests/fixtures/skills/agere/SKILL.md`。
- 外部市场 id `vscode:extension/openagere.agere-code`,以及上游配置字段(如 `agere_base_url`)。

## 四、测试与金标

- `tmux_keys/shift_enter_hint` 偶发超时,重跑即过。这是时序抖动,未根治。
- 本轮重录了 4 个金标:`model/model_missing_key`、`model/model_missing_key_turn_failed`、`hooks_command/create`、`hooks_command/browser`。文本差异只有默认路径与提示文案,`requests.json` 未变。

## 五、发布状态

- 远端 `origin/main` 仍是首个提交 `4b2a2e4`。本轮的两个提交只在本地,尚未推送。
- 推送前先决定第一节的两项,并运行 `make test`(AGENTS.md 要求)。
