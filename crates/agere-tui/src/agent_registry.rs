//! User agent registry (`agents.toml`) mapping named agents to launch commands or endpoints.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use toml_edit::{DocumentMut, Item};

use crate::server::{Endpoint, Launch};

/// Connection target and optional auth token settings for `agents.toml`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConnectConfig {
    pub endpoint: Endpoint,
    pub auth_token: Option<String>,
    pub auth_env: Option<String>,
}

impl ConnectConfig {
    /// Resolve `auth_token` directly or by reading `auth_env` from the process env.
    pub fn resolve_auth_token(&self) -> Option<String> {
        self.auth_token
            .as_deref()
            .filter(|v| !v.trim().is_empty())
            .map(str::to_owned)
            .or_else(|| {
                self.auth_env
                    .as_deref()
                    .and_then(|key| std::env::var(key).ok())
                    .filter(|v| !v.trim().is_empty())
            })
    }
}

/// Resolved target for an entry in `agents.toml`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AgentTarget {
    Command(Launch),
    Connect(ConnectConfig),
}

/// Parsed `~/.config/agere/agents.toml` registry.
#[derive(Clone, Debug, Default)]
pub struct AgentRegistry {
    pub default: Option<String>,
    agents: BTreeMap<String, AgentTarget>,
}

impl AgentRegistry {
    /// Default location: `$AGERE_CONFIG_DIR/agents.toml`, else `~/.config/agere/agents.toml`.
    pub fn default_path() -> Option<PathBuf> {
        if let Some(dir) = std::env::var_os("AGERE_CONFIG_DIR").filter(|v| !v.is_empty()) {
            return Some(PathBuf::from(dir).join("agents.toml"));
        }
        crate::utils::paths::user_home()
            .map(|home| home.join(".config").join("agere").join("agents.toml"))
    }

    /// Load the default `agents.toml` if it exists.
    pub fn load_default() -> Result<Option<Self>> {
        let Some(path) = Self::default_path() else {
            return Ok(None);
        };
        if !path.is_file() {
            return Ok(None);
        }
        let content =
            std::fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
        Ok(Some(Self::parse(&content)?))
    }

    /// Parse an `agents.toml` document.
    pub fn parse(text: &str) -> Result<Self> {
        let doc: DocumentMut = text.parse().context("parse agents.toml")?;
        let default = doc.get("default").and_then(Item::as_str).map(str::to_owned);
        let mut agents = BTreeMap::new();
        if let Some(table) = doc.get("agents").and_then(Item::as_table) {
            for (name, item) in table {
                let entry = item
                    .as_table()
                    .with_context(|| format!("agents.{name} must be a table"))?;
                agents.insert(name.to_owned(), parse_agent_target(name, entry)?);
            }
        }
        Ok(Self { default, agents })
    }

    /// Resolve an explicit agent name, or `default` when `name` is `None`.
    pub fn resolve(&self, name: Option<&str>) -> Option<AgentTarget> {
        let key = name.or(self.default.as_deref())?;
        self.agents.get(key).cloned()
    }

    /// Resolve using `$AGERE_AGENT` when no explicit name was given.
    pub fn resolve_env(&self, explicit: Option<&str>) -> Option<AgentTarget> {
        let env_agent = std::env::var("AGERE_AGENT")
            .ok()
            .filter(|v| !v.trim().is_empty());
        self.resolve(explicit.or(env_agent.as_deref()))
    }
}

fn parse_agent_target(name: &str, table: &toml_edit::Table) -> Result<AgentTarget> {
    let cwd = read_optional_non_empty(table, name, "cwd")?.map(PathBuf::from);
    let has_cmd = table.get("command").is_some();
    let has_connect = table.get("connect").is_some();
    if has_cmd && has_connect {
        bail!("agents.{name} cannot specify both `command` and `connect`");
    }
    let has_env = table.get("env").is_some();
    let auth_token = read_optional_non_empty(table, name, "auth_token")?;
    let auth_env = read_optional_non_empty(table, name, "auth_env")?;
    let has_auth = table.get("auth_token").is_some() || table.get("auth_env").is_some();

    if let Some(connect_item) = table.get("connect") {
        if has_env {
            bail!("agents.{name}.env is only valid with `command`");
        }
        if auth_token.is_some() && auth_env.is_some() {
            bail!("agents.{name} cannot specify both `auth_token` and `auth_env`");
        }
        let uri = connect_item
            .as_str()
            .with_context(|| format!("agents.{name}.connect must be a string"))?;
        let endpoint =
            Endpoint::parse(uri).map_err(|err| anyhow::anyhow!("agents.{name}.connect: {err}"))?;
        return Ok(AgentTarget::Connect(ConnectConfig {
            endpoint,
            auth_token,
            auth_env,
        }));
    }
    if let Some(cmd_item) = table.get("command") {
        if has_auth {
            bail!("agents.{name}.auth_token/auth_env are only valid with `connect`");
        }
        let env = parse_env_table(name, table.get("env"))?;
        let launch = parse_command(name, cmd_item, cwd, env)?;
        return Ok(AgentTarget::Command(launch));
    }
    bail!("agents.{name} must specify either `command` or `connect`");
}

fn read_optional_non_empty(
    table: &toml_edit::Table,
    name: &str,
    field: &str,
) -> Result<Option<String>> {
    let Some(item) = table.get(field) else {
        return Ok(None);
    };
    let val = item
        .as_str()
        .with_context(|| format!("agents.{name}.{field} must be a string"))?;
    Ok((!val.trim().is_empty()).then(|| val.to_owned()))
}

fn parse_env_table(name: &str, item: Option<&Item>) -> Result<BTreeMap<String, String>> {
    let Some(item) = item else {
        return Ok(BTreeMap::new());
    };
    let table = item
        .as_table_like()
        .with_context(|| format!("agents.{name}.env must be a table"))?;
    let mut env = BTreeMap::new();
    for (k, v) in table.iter() {
        let val = v
            .as_str()
            .with_context(|| format!("agents.{name}.env.{k} must be a string"))?;
        env.insert(k.to_owned(), val.to_owned());
    }
    Ok(env)
}

fn parse_command(
    name: &str,
    item: &Item,
    cwd: Option<PathBuf>,
    env: BTreeMap<String, String>,
) -> Result<Launch> {
    let parts: Vec<String> = if let Some(cmd_str) = item.as_str() {
        shlex::split(cmd_str)
            .unwrap_or_else(|| cmd_str.split_whitespace().map(str::to_owned).collect())
    } else if let Some(arr) = item.as_array() {
        arr.iter()
            .map(|val| {
                val.as_str()
                    .map(str::to_owned)
                    .with_context(|| format!("agents.{name}.command array items must be strings"))
            })
            .collect::<Result<Vec<_>>>()?
    } else {
        bail!("agents.{name}.command must be a string or array of strings");
    };
    let mut iter = parts.into_iter();
    let Some(program) = iter.next().filter(|p| !p.is_empty()) else {
        bail!("agents.{name}.command cannot be empty");
    };
    Ok(Launch {
        program,
        args: iter.collect(),
        cwd,
        env,
    })
}

/// Parse a CLI `--server-cmd` command line into a [`Launch`].
pub fn parse_server_cmd(cmd: &str, cwd: Option<PathBuf>) -> Result<Launch> {
    let parts =
        shlex::split(cmd).unwrap_or_else(|| cmd.split_whitespace().map(str::to_owned).collect());
    let mut iter = parts.into_iter();
    let Some(program) = iter.next().filter(|p| !p.is_empty()) else {
        bail!("server command cannot be empty");
    };
    Ok(Launch {
        program,
        args: iter.collect(),
        cwd,
        env: BTreeMap::new(),
    })
}

/// True when the environment sets a legacy launch override.
pub fn has_legacy_launch_env() -> bool {
    [
        "AGERE_REPLAY_FIXTURE",
        "AGERE_APP_SERVER_CMD",
        "AGERE_APP_SERVER_BIN",
    ]
    .iter()
    .any(|key| std::env::var_os(key).is_some_and(|v| !v.is_empty()))
}

/// Resolve an agent target from `agents.toml` at an explicit path (test helper).
pub fn load_from_path(path: &Path) -> Result<AgentRegistry> {
    let content =
        std::fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    AgentRegistry::parse(&content)
}

/// Target resolved for the current invocation.
#[derive(Clone, Debug)]
pub enum ResolvedTarget {
    MockServer,
    Endpoint {
        endpoint: Endpoint,
        auth_token: Option<String>,
    },
    Launch(Launch),
}

/// Resolve the backend target from CLI flags, `agents.toml`, and legacy env fallback.
pub fn resolve_target(
    mock_server: bool,
    connect: Option<&str>,
    server_cmd: Option<&str>,
    agent_name: Option<&str>,
    fallback: Launch,
) -> Result<ResolvedTarget> {
    if mock_server {
        return Ok(ResolvedTarget::MockServer);
    }
    if let Some(uri) = connect.filter(|u| !u.trim().is_empty()) {
        let endpoint = Endpoint::parse(uri).map_err(|err| anyhow::anyhow!("{err}"))?;
        return Ok(ResolvedTarget::Endpoint {
            endpoint,
            auth_token: None,
        });
    }
    if let Some(cmd) = server_cmd.filter(|c| !c.trim().is_empty()) {
        return Ok(ResolvedTarget::Launch(parse_server_cmd(cmd, fallback.cwd)?));
    }
    if !has_legacy_launch_env() {
        if let Some(registry) = AgentRegistry::load_default()? {
            if let Some(target) = registry.resolve_env(agent_name) {
                return Ok(match target {
                    AgentTarget::Command(launch) => ResolvedTarget::Launch(launch),
                    AgentTarget::Connect(cfg) => ResolvedTarget::Endpoint {
                        auth_token: cfg.resolve_auth_token(),
                        endpoint: cfg.endpoint,
                    },
                });
            }
        }
    }
    Ok(ResolvedTarget::Launch(fallback))
}
