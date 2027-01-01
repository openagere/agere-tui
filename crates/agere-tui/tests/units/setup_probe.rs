//! The default-key probe, where an empty value reads as absent: absent,
//! empty, and set.

use agere_tui::credentials::default_key_present;

/// `std::env::set_var` is process-global: the env-mutating tests serialize
/// (the credentials tests share this lock — they mutate the same vars).
pub(crate) static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The keyring stays disabled and `AGERE_HOME` points at an isolated empty dir
/// for the whole test binary: an absent env key must never read the
/// developer's real keychain or `~/.agere` (the credentials tests reuse this).
pub(crate) fn locked_and_keyring_disabled() -> std::sync::MutexGuard<'static, ()> {
    static ISOLATED_HOME: std::sync::OnceLock<tempfile::TempDir> = std::sync::OnceLock::new();
    let guard = ENV_LOCK.lock().unwrap_or_else(|poison| poison.into_inner());
    crate::env::set_var("AGERE_TEST_DISABLE_KEYRING", "1");
    let dir = ISOLATED_HOME.get_or_init(|| tempfile::tempdir().expect("isolated AGERE_HOME"));
    crate::env::set_var("AGERE_HOME", dir.path());
    crate::env::remove_var("AGERE_TOKEN_STORE");
    crate::env::remove_var("AGERE_CLI_OIDC_ENABLED");
    guard
}

#[test]
fn an_absent_key_reads_negative() {
    let _guard = locked_and_keyring_disabled();
    crate::env::remove_var("DEEPSEEK_API_KEY");
    assert!(!default_key_present());
}

#[test]
fn an_empty_key_reads_absent() {
    let _guard = locked_and_keyring_disabled();
    // The dotenv load treats an empty shell value as unset, and so does the
    // probe: only a non-empty value may skip the pre-session check.
    crate::env::set_var("DEEPSEEK_API_KEY", "");
    assert!(!default_key_present());
    crate::env::remove_var("DEEPSEEK_API_KEY");
}

#[test]
fn a_set_key_reads_positive() {
    let _guard = locked_and_keyring_disabled();
    crate::env::set_var("DEEPSEEK_API_KEY", "sk-mock-key");
    assert!(default_key_present());
    crate::env::remove_var("DEEPSEEK_API_KEY");
}

#[test]
fn agere_active_model_reads_positive_optimistically() {
    let _guard = locked_and_keyring_disabled();
    crate::env::remove_var("DEEPSEEK_API_KEY");
    // When AGERE_ACTIVE_MODEL is set (e.g. "local"), the active provider may
    // not need a key. The probe is optimistic: draw first, let the
    // handshake's typed MissingApiKey verdict be the backstop.
    crate::env::set_var("AGERE_ACTIVE_MODEL", "local");
    assert!(default_key_present());
    crate::env::remove_var("AGERE_ACTIVE_MODEL");
}

#[test]
fn stored_oidc_session_files_read_positive_and_respect_token_store() {
    use agere_tui::credentials::oidc::has_stored_oidc_session;

    let _guard = locked_and_keyring_disabled();
    crate::env::remove_var("DEEPSEEK_API_KEY");
    let home = tempfile::tempdir().unwrap();
    crate::env::set_var("AGERE_HOME", home.path());
    assert!(!has_stored_oidc_session());

    // Enabling the rollout flag without a stored session still reads negative.
    crate::env::set_var("AGERE_CLI_OIDC_ENABLED", "1");
    assert!(!has_stored_oidc_session());
    crate::env::remove_var("AGERE_CLI_OIDC_ENABLED");

    // Persisted auth_mechanism=oidc reads positive without hitting keyring.
    std::fs::write(
        home.path().join("auth_mechanism.json"),
        r#"{"version":1,"mechanism":"oidc","source":"explicit"}"#,
    )
    .unwrap();
    assert!(has_stored_oidc_session());
    assert!(!default_key_present());

    // Memory token store never survives restart.
    crate::env::set_var("AGERE_TOKEN_STORE", "memory");
    assert!(!has_stored_oidc_session());
    crate::env::remove_var("AGERE_TOKEN_STORE");

    // Persisted api_key without an API key stays negative even with a leftover
    // token file, in both default and explicit file token-store modes.
    std::fs::write(
        home.path().join("auth_mechanism.json"),
        r#"{"version":1,"mechanism":"api_key","source":"explicit"}"#,
    )
    .unwrap();
    std::fs::write(
        home.path().join("oidc_tokens.json"),
        r#"{"version":1,"entries":{"cli-oidc:v1:tokens":"{}"}}"#,
    )
    .unwrap();
    assert!(!has_stored_oidc_session());
    crate::env::set_var("AGERE_TOKEN_STORE", "file");
    assert!(!has_stored_oidc_session());
    crate::env::remove_var("AGERE_TOKEN_STORE");

    // Removing auth_mechanism.json lets a valid file-backed OIDC token entry read positive,
    // while corrupt/blank/unsupported-version files or unknown AGERE_TOKEN_STORE stay negative.
    std::fs::remove_file(home.path().join("auth_mechanism.json")).unwrap();
    assert!(has_stored_oidc_session());
    crate::env::set_var("AGERE_TOKEN_STORE", "file");
    assert!(has_stored_oidc_session());
    crate::env::set_var("AGERE_TOKEN_STORE", "unknown-backend");
    assert!(!has_stored_oidc_session());
    crate::env::remove_var("AGERE_TOKEN_STORE");
    for invalid_payload in [
        r#"{"version":1,"entries":{}}"#,
        r#"{"version":2,"entries":{"cli-oidc:v1:tokens":"{}"}}"#,
        r#"{"version":1,"entries":{"cli-oidc:v1:tokens":"   "}}"#,
        r#"{"version":1,"entries":{"cli-oidc:v1:tokens":"not-json"}}"#,
        "{corrupt-json",
    ] {
        std::fs::write(home.path().join("oidc_tokens.json"), invalid_payload).unwrap();
        assert!(
            !has_stored_oidc_session(),
            "payload should be rejected: {invalid_payload}"
        );
    }
}
