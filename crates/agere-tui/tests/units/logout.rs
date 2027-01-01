//! CLI `agere logout` parsing, `/logout` slash command registration, and message formatting.

use clap::Parser;
use serde_json::json;

use agere_tui::cli::{Cli, try_parse};
use agere_tui::commands::{drops_queue, is_side_channel, parse};
use agere_tui::logout_command::{LogoutResponse, cli_message, error_message, tui_message};
use agere_tui::server::RpcError;

#[test]
fn logout_is_hidden_and_never_becomes_a_prompt() {
    let help = try_parse(vec!["agere".into(), "--help".into()], false).unwrap_err();
    assert!(!help.to_string().contains("logout"));
    let err = try_parse(vec!["agere".into(), "logout".into()], false).unwrap_err();
    assert_eq!(err.kind(), clap::error::ErrorKind::InvalidSubcommand);
    assert!(err.to_string().contains("No credentials were changed."));
}

#[test]
fn double_dash_logout_remains_initial_prompt() {
    let cli = Cli::try_parse_from(["agere", "--", "logout"]).expect("parse agere -- logout");
    assert!(cli.command.is_none());
    assert_eq!(cli.initial_prompt.as_deref(), Some("logout"));
}

#[test]
fn slash_logout_is_registered_non_side_channel_and_drops_queue() {
    assert_eq!(parse("/logout"), Some("/logout"));
    assert_eq!(parse("/LOGOUT"), Some("/logout"));
    assert!(!is_side_channel("/logout"));
    assert!(drops_queue("/logout"));
}

#[test]
fn logout_response_deserializes_wire_payload() {
    let signed_out: LogoutResponse = serde_json::from_value(json!({
        "signedOut": true,
        "clearedOidc": true,
        "clearedApiKey": false,
    }))
    .expect("deserialize signed-out response");
    assert!(signed_out.signed_out);
    assert!(signed_out.cleared_oidc);
    assert!(!signed_out.cleared_api_key);
    assert!(signed_out.env_var_still_set.is_none());

    let with_env: LogoutResponse = serde_json::from_value(json!({
        "signedOut": false,
        "clearedOidc": false,
        "clearedApiKey": false,
        "envVarStillSet": "AGERE_API_KEY",
    }))
    .expect("deserialize env-var response");
    assert!(!with_env.signed_out);
    assert_eq!(with_env.env_var_still_set.as_deref(), Some("AGERE_API_KEY"));
}

#[test]
fn logout_messages_cover_all_auth_states() {
    let signed_out = LogoutResponse {
        signed_out: true,
        cleared_oidc: true,
        cleared_api_key: false,
        env_var_still_set: None,
    };
    assert!(cli_message(&signed_out).contains("Signed out of Agere"));

    let signed_out_with_env = LogoutResponse {
        signed_out: true,
        cleared_oidc: false,
        cleared_api_key: true,
        env_var_still_set: Some("AGERE_API_KEY".into()),
    };
    let msg = cli_message(&signed_out_with_env);
    assert!(msg.contains("Cleared stored Agere credentials"));
    assert!(msg.contains("unset AGERE_API_KEY"));

    let env_only = LogoutResponse {
        signed_out: false,
        cleared_oidc: false,
        cleared_api_key: false,
        env_var_still_set: Some("AGERE_API_KEY".into()),
    };
    assert!(cli_message(&env_only).contains("unset AGERE_API_KEY"));
    assert!(tui_message(&env_only).contains("Exit Agere and run `unset AGERE_API_KEY`"));

    let already_out = LogoutResponse {
        signed_out: false,
        cleared_oidc: false,
        cleared_api_key: false,
        env_var_still_set: None,
    };
    assert_eq!(cli_message(&already_out), "You are already signed out.");
    assert_eq!(tui_message(&already_out), "You are already signed out.");
}

#[test]
fn logout_error_message_classifies_method_not_found() {
    let old_server = RpcError {
        code: json!("method_not_found"),
        message: "Unknown method".into(),
        data: None,
    };
    assert!(error_message(&old_server).contains("Sign-out is unavailable"));

    let jsonrpc_not_found = RpcError {
        code: json!(-32601),
        message: "Method not found".into(),
        data: None,
    };
    assert!(error_message(&jsonrpc_not_found).contains("Sign-out is unavailable"));

    let failed = RpcError {
        code: json!("internal_error"),
        message: "Could not remove stored AGERE_API_KEY credentials".into(),
        data: None,
    };
    assert_eq!(
        error_message(&failed),
        "Failed to sign out: Could not remove stored AGERE_API_KEY credentials"
    );
}
