//! The credential read model: env first, empty
//! reads as absent. The live-keyring lookup itself is not unit-tested
//! against a real keychain — e2e runs pin `AGERE_TEST_DISABLE_KEYRING=1`.

use super::setup_probe::locked_and_keyring_disabled;
use agere_tui::credentials::{
    RequestCredential, oidc, resolve_api_key, resolve_request_credential,
};
use agere_tui::server::{CliAuthMechanism, Client};

#[test]
fn a_non_empty_env_value_resolves() {
    let _guard = locked_and_keyring_disabled();
    crate::env::remove_var("AGERE_CLI_OIDC_ENABLED");
    crate::env::set_var("AGERE_API_KEY", "sk-mock-key");
    // Env wins over the keyring (trivially: the keyring is disabled here).
    assert_eq!(
        resolve_api_key("AGERE_API_KEY").as_deref(),
        Some("sk-mock-key")
    );
    crate::env::remove_var("AGERE_API_KEY");
}

#[test]
fn an_absent_env_value_reads_keyless() {
    let _guard = locked_and_keyring_disabled();
    crate::env::remove_var("AGERE_CLI_OIDC_ENABLED");
    crate::env::remove_var("AGERE_API_KEY");
    assert_eq!(resolve_api_key("AGERE_API_KEY"), None);
}

#[test]
fn an_empty_env_value_reads_absent() {
    let _guard = locked_and_keyring_disabled();
    crate::env::remove_var("AGERE_CLI_OIDC_ENABLED");
    // An empty value falls through, here to a disabled
    // keyring, so the read is keyless.
    crate::env::set_var("AGERE_API_KEY", "");
    assert_eq!(resolve_api_key("AGERE_API_KEY"), None);
    crate::env::remove_var("AGERE_API_KEY");
}

/// A non-UTF-8 value counts as present, so the read
/// is lossy rather than absent (unix-only: it takes an `OsString` from bytes).
#[test]
#[cfg(unix)]
fn a_non_utf8_env_value_resolves_lossily() {
    use std::os::unix::ffi::OsStringExt;
    let _guard = locked_and_keyring_disabled();
    crate::env::remove_var("AGERE_CLI_OIDC_ENABLED");
    crate::env::set_var(
        "AGERE_API_KEY",
        std::ffi::OsString::from_vec(vec![0xff, b'k']),
    );
    assert_eq!(
        resolve_api_key("AGERE_API_KEY").as_deref(),
        Some("\u{fffd}k")
    );
    crate::env::remove_var("AGERE_API_KEY");
}

#[test]
fn env_flag_enabled_or_uses_default_when_blank_and_opt_out_otherwise() {
    assert!(oidc::env_flag_enabled_or(None, true));
    for enabled in ["", "  ", "1", "true", "TRUE", "yes", "on", "maybe"] {
        assert!(
            oidc::env_flag_enabled_or(Some(enabled), true),
            "expected enabled with default=true for {enabled:?}"
        );
    }
    for disabled in [
        "0", "false", "FALSE", "False", " false ", "no", "NO", "off", "OFF",
    ] {
        assert!(
            !oidc::env_flag_enabled_or(Some(disabled), true),
            "expected disabled with default=true for {disabled:?}"
        );
    }

    assert!(!oidc::env_flag_enabled_or(None, false));
    for disabled in [
        "", "  ", "0", "false", "FALSE", "False", " false ", "no", "NO", "off", "OFF",
    ] {
        assert!(
            !oidc::env_flag_enabled_or(Some(disabled), false),
            "expected disabled with default=false for {disabled:?}"
        );
    }
    for enabled in [
        "1", "true", "TRUE", " true ", "yes", "YES", "on", "ON", "maybe",
    ] {
        assert!(
            oidc::env_flag_enabled_or(Some(enabled), false),
            "expected enabled with default=false for {enabled:?}"
        );
    }
}

#[test]
fn env_flag_defaults_enabled_and_honors_rollback_values() {
    let _guard = locked_and_keyring_disabled();
    crate::env::remove_var("AGERE_CLI_OIDC_ENABLED");
    assert_eq!(oidc::env_flag_enabled(), !cfg!(windows));
    for enabled in ["1", "true", "TRUE", "yes", "on"] {
        crate::env::set_var("AGERE_CLI_OIDC_ENABLED", enabled);
        assert!(oidc::env_flag_enabled(), "expected enabled for {enabled:?}");
    }
    for empty in ["", "  "] {
        crate::env::set_var("AGERE_CLI_OIDC_ENABLED", empty);
        assert_eq!(
            oidc::env_flag_enabled(),
            !cfg!(windows),
            "unexpected flag for {empty:?}"
        );
    }
    for disabled in [
        "0", "false", "FALSE", "False", " false ", "no", "NO", "off", "OFF",
    ] {
        crate::env::set_var("AGERE_CLI_OIDC_ENABLED", disabled);
        assert!(
            !oidc::env_flag_enabled(),
            "expected disabled for {disabled:?}"
        );
    }
    crate::env::remove_var("AGERE_CLI_OIDC_ENABLED");
}

#[test]
fn bound_oidc_mechanism_overrides_disabled_rollout_flag() {
    let _guard = locked_and_keyring_disabled();
    crate::env::set_var("AGERE_CLI_OIDC_ENABLED", "0");
    crate::env::set_var("AGERE_API_KEY", "ambient-api-key");
    let client = Client::stub();
    client.set_cli_auth_mechanism(CliAuthMechanism::Oidc);
    assert_eq!(
        resolve_request_credential("AGERE_API_KEY", Some(&client)),
        Some(RequestCredential::Oidc)
    );
    // Custom providers never use CLI OIDC.
    crate::env::set_var("CUSTOM_API_KEY", "custom-key");
    assert_eq!(
        resolve_request_credential("CUSTOM_API_KEY", Some(&client)),
        Some(RequestCredential::ApiKey("custom-key".into()))
    );
    crate::env::remove_var("AGERE_CLI_OIDC_ENABLED");
    crate::env::remove_var("AGERE_API_KEY");
    crate::env::remove_var("CUSTOM_API_KEY");
}

#[test]
fn bound_api_key_mechanism_overrides_enabled_rollout_flag() {
    let _guard = locked_and_keyring_disabled();
    crate::env::set_var("AGERE_CLI_OIDC_ENABLED", "1");
    crate::env::set_var("AGERE_API_KEY", "persisted-api-key");
    let client = Client::stub();
    client.set_cli_auth_mechanism(CliAuthMechanism::ApiKey);
    assert_eq!(
        resolve_request_credential("AGERE_API_KEY", Some(&client)),
        Some(RequestCredential::ApiKey("persisted-api-key".into()))
    );
    // Legacy server (no cliAuthMechanism set) falls back to env flag.
    let legacy = Client::stub();
    assert_eq!(
        resolve_request_credential("AGERE_API_KEY", Some(&legacy)),
        Some(RequestCredential::Oidc)
    );
    crate::env::remove_var("AGERE_CLI_OIDC_ENABLED");
    crate::env::remove_var("AGERE_API_KEY");
}

#[test]
fn unavailable_account_service_disables_oidc_even_when_enabled() {
    use agere_protocol::atp::Capabilities;
    use std::collections::BTreeMap;

    let _guard = locked_and_keyring_disabled();
    crate::env::set_var("AGERE_CLI_OIDC_ENABLED", "1");
    crate::env::set_var("AGERE_API_KEY", "local-api-key");

    let client = Client::stub();
    client.set_capabilities(Capabilities {
        optional_services: Some(BTreeMap::from([("account".into(), "unavailable".into())])),
        ..Default::default()
    });
    assert!(!oidc::uses_oidc_for_client(Some(&client)));
    assert_eq!(
        resolve_request_credential("AGERE_API_KEY", Some(&client)),
        Some(RequestCredential::ApiKey("local-api-key".into()))
    );

    client.set_cli_auth_mechanism(CliAuthMechanism::Oidc);
    assert!(!oidc::uses_oidc_for_client(Some(&client)));
    assert_eq!(
        resolve_request_credential("AGERE_API_KEY", Some(&client)),
        Some(RequestCredential::ApiKey("local-api-key".into()))
    );

    let ready = Client::stub();
    ready.set_capabilities(Capabilities {
        optional_services: Some(BTreeMap::from([("account".into(), "ready".into())])),
        ..Default::default()
    });
    assert!(oidc::uses_oidc_for_client(Some(&ready)));
    assert_eq!(
        resolve_request_credential("AGERE_API_KEY", Some(&ready)),
        Some(RequestCredential::Oidc)
    );

    crate::env::remove_var("AGERE_CLI_OIDC_ENABLED");
    crate::env::remove_var("AGERE_API_KEY");
}
