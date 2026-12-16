# 凭据清单（credentials manifest）

agere-tui 启动时、在任何 app server 运行之前，需要知道这次启动该先显示 chat 还是 onboarding 向导。不同 provider 的 key 放在不同的环境变量里（`ARK_API_KEY`、`OPENAI_API_KEY`……），而生效配置由后端多层合并得出，客户端不解析也不合并后端配置。为此，agere-tui 约定一份由后端写出、客户端只读的小文件。

## 位置

`$AGERE_HOME/credentials-manifest.toml`，`AGERE_HOME` 未设置时为 `~/.agere/credentials-manifest.toml`。

## 格式（version 1）

```toml
version = 1
provider = "ark"
api_key_env_var = "ARK_API_KEY"
keyring_services = ["ai.agere.app", "agere"]
```

| 字段 | 必填 | 含义 |
| --- | --- | --- |
| `version` | 是 | 整数，目前只有 `1`。客户端不认识的版本按"没有清单"处理。 |
| `api_key_env_var` | 是 | 当前生效 provider 的 key 所在的变量名；`""` 表示该 provider 启动时不检查 key（本地模型、credential command 等）。 |
| `provider` | 否 | provider 名称，仅用于日志。 |
| `keyring_services` | 否 | 按顺序查找 key 的钥匙串服务名，账户名为 `api_key_env_var`。省略时用客户端默认值 `["ai.agere.app", "agere"]`。 |

清单**从不包含 key 本身**。

## 读写职责

- **后端写**：每次会话启动时，在检查 key 之前写入，内容不变时不重写，原子替换。写入失败只记日志。
- **客户端只读**：缺失、读取失败、超过 64 KiB、TOML 损坏、字段类型不对、版本不认识，一律按"没有清单"处理，不报错。

## 客户端如何使用（启动预判）

| 情况 | 预判 | 首屏 |
| --- | --- | --- |
| 清单 `api_key_env_var = ""` | 有 key | chat 界面，后台等待 app server 就绪 |
| 清单指定的 key 能在进程环境变量（含 `$AGERE_HOME/.env`）或 `keyring_services` 中找到，空值视为不存在 | 有 key | 同上 |
| 清单指定的 key 找不到 | 无 key | 立刻显示向导欢迎页，app server 在后台启动 |
| 没有可用清单 | 退回旧规则：`AGERE_API_KEY` 或已保存的 OIDC 会话 | 有则 chat，无则欢迎页 |
| 设置了 `AGERE_ACTIVE_MODEL` | 有 key（乐观处理） | chat 界面 |

清单只是提示，最终以服务端为准：

- 预判为无 key 时，欢迎页后台会调用 `setup/status`。服务端报告有 key 时，在用户做任何选择之前关掉欢迎页，直接进入 chat。
- 预判为有 key 时，若会话握手报告缺少 key（例如 key 刚被删除），进入 onboarding。
