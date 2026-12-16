//! Unit tests for `agents.toml` registry parsing and resolution.

#[cfg(unix)]
use std::path::PathBuf;

use agere_tui::agent_registry::{AgentRegistry, AgentTarget, parse_server_cmd};
#[cfg(unix)]
use agere_tui::server::Endpoint;

#[cfg(unix)]
#[test]
fn parses_default_command_and_connect_agents() {
    let toml = r#"
default = "echo"

[agents.echo]
command = ["echo-agent", "--stdio"]
cwd = "/tmp/work"

[agents.local]
connect = "unix:///tmp/agere.sock"

[agents.inline]
command = "python3 -m my_agent --atp"
"#;
    let reg = AgentRegistry::parse(toml).unwrap();
    assert_eq!(reg.default.as_deref(), Some("echo"));

    match reg.resolve(None).unwrap() {
        AgentTarget::Command(launch) => {
            assert_eq!(launch.program, "echo-agent");
            assert_eq!(launch.args, vec!["--stdio"]);
            assert_eq!(launch.cwd, Some(PathBuf::from("/tmp/work")));
        }
        other => panic!("expected Command, got {other:?}"),
    }

    assert_eq!(
        reg.resolve(Some("local")),
        Some(AgentTarget::Connect(
            agere_tui::agent_registry::ConnectConfig {
                endpoint: Endpoint::Unix(PathBuf::from("/tmp/agere.sock")),
                auth_token: None,
                auth_env: None,
            }
        ))
    );

    match reg.resolve(Some("inline")).unwrap() {
        AgentTarget::Command(launch) => {
            assert_eq!(launch.program, "python3");
            assert_eq!(launch.args, vec!["-m", "my_agent", "--atp"]);
        }
        other => panic!("expected Command, got {other:?}"),
    }
}

#[test]
fn parses_per_agent_env_and_connect_auth_fields() {
    let toml = r#"
[agents.with_env]
command = ["python3", "agent.py"]
env = { AGENT_MODE = "strict", API_HOST = "http://127.0.0.1:9000" }

[agents.remote_tok]
connect = "wss://agent.example.com/atp"
auth_token = "tok-123"

[agents.remote_env]
connect = "wss://agent.example.com/atp"
auth_env = "MY_AGENT_TOKEN"
"#;
    let reg = AgentRegistry::parse(toml).unwrap();

    match reg.resolve(Some("with_env")).unwrap() {
        AgentTarget::Command(launch) => {
            assert_eq!(
                launch.env.get("AGENT_MODE").map(String::as_str),
                Some("strict")
            );
            assert_eq!(
                launch.env.get("API_HOST").map(String::as_str),
                Some("http://127.0.0.1:9000")
            );
        }
        other => panic!("expected Command, got {other:?}"),
    }

    match reg.resolve(Some("remote_tok")).unwrap() {
        AgentTarget::Connect(cfg) => {
            assert_eq!(cfg.auth_token.as_deref(), Some("tok-123"));
            assert_eq!(cfg.resolve_auth_token().as_deref(), Some("tok-123"));
        }
        other => panic!("expected Connect, got {other:?}"),
    }

    match reg.resolve(Some("remote_env")).unwrap() {
        AgentTarget::Connect(cfg) => {
            assert_eq!(cfg.auth_env.as_deref(), Some("MY_AGENT_TOKEN"));
            assert_eq!(cfg.auth_token, None);
        }
        other => panic!("expected Connect, got {other:?}"),
    }
}

#[test]
fn rejects_conflicting_or_empty_agent_entries() {
    let both = r#"
[agents.bad]
command = ["a"]
connect = "inproc:"
"#;
    assert!(AgentRegistry::parse(both).is_err());

    let empty = r#"
[agents.empty]
command = []
"#;
    assert!(AgentRegistry::parse(empty).is_err());

    let both_auth = r#"
[agents.bad_auth]
connect = "wss://agent.example.com/atp"
auth_token = "a"
auth_env = "B"
"#;
    assert!(AgentRegistry::parse(both_auth).is_err());

    let env_on_connect = r#"
[agents.bad_env]
connect = "unix:///tmp/a.sock"
env = { FOO = "bar" }
"#;
    assert!(AgentRegistry::parse(env_on_connect).is_err());

    let auth_on_cmd = r#"
[agents.bad_cmd_auth]
command = ["echo"]
auth_token = "abc"
"#;
    assert!(AgentRegistry::parse(auth_on_cmd).is_err());
}

#[test]
fn parses_server_cmd_with_quotes() {
    let launch = parse_server_cmd(r#""/path with spaces/agent" --flag "a b""#, None).unwrap();
    assert_eq!(launch.program, "/path with spaces/agent");
    assert_eq!(launch.args, vec!["--flag", "a b"]);
}
