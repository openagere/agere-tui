//! Sign-out messages for the account-enabled /logout command.

use std::time::Duration;

use serde::Deserialize;

use crate::server::RpcError;

/// Bounded wait for `setup/logout`: exceeds macOS Keychain's 60s unlock timeout plus OIDC revocation.
pub const LOGOUT_TIMEOUT: Duration = Duration::from_secs(90);

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogoutResponse {
    pub signed_out: bool,
    #[serde(default)]
    pub cleared_oidc: bool,
    #[serde(default)]
    pub cleared_api_key: bool,
    #[serde(default)]
    pub env_var_still_set: Option<String>,
}

/// Terminal confirmation message printed after signing out on TUI exit.
pub fn cli_message(response: &LogoutResponse) -> String {
    match (response.signed_out, response.env_var_still_set.as_deref()) {
        (true, None) => {
            "Signed out of Agere. Run \"agere\" or \"agere --setup\" to sign in again.".to_owned()
        }
        (true, Some(env_var)) => format!(
            "Cleared stored Agere credentials, but {env_var} is still set in your shell environment. Run \"unset {env_var}\" to finish signing out."
        ),
        (false, Some(env_var)) => format!(
            "No stored credentials to clear, but {env_var} is set in your shell environment. Run \"unset {env_var}\" to sign out."
        ),
        (false, None) => "You are already signed out.".to_owned(),
    }
}

/// In-TUI transcript message when `/logout` did not clear any persisted credentials.
pub fn tui_message(response: &LogoutResponse) -> String {
    match response.env_var_still_set.as_deref() {
        Some(env_var) => format!(
            "No stored credentials to clear. `{env_var}` is set in your shell environment.\n\nExit Agere and run `unset {env_var}` to sign out."
        ),
        None => "You are already signed out.".to_owned(),
    }
}

/// Format an RPC error from `setup/logout`, handling old-server skew cleanly.
pub fn error_message(error: &RpcError) -> String {
    if is_method_not_found(error) {
        return "Sign-out is unavailable: update the Agere CLI and app-server.".to_owned();
    }
    format!("Failed to sign out: {}", error.message)
}

fn is_method_not_found(error: &RpcError) -> bool {
    error.code.as_str() == Some("method_not_found") || error.code.as_i64() == Some(-32601)
}
