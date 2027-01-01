//! The default Agere `setup/status` a fresh install resolves to — one
//! typed fixture shared by the wizard tests and the fake server's wire
//! answer. Included per test binary via `#[path]`.

use agere_tui::setup::auth::rpc::{ProviderView, SetupStatus};

/// The server's resolved default view; `serde_json::to_value` of it is the
/// camelCase wire frame (pinned by `tests/units/setup_wire.rs`).
pub(crate) fn default_status() -> SetupStatus {
    SetupStatus {
        provider: ProviderView {
            name: "agere".into(),
            api_base: "https://api.agere.ai/v1".into(),
            api_key_env_var: "AGERE_API_KEY".into(),
            browser_auth_base_url: Some("https://console.agere.ai".into()),
            browser_auth_api_base_url: Some("https://console.agere.ai/api".into()),
            browser_auth_allow_origin_rewrite: false,
            allow_agere_api_key_setup: None,
        },
        console_base_url: "https://console.agere.ai".into(),
        agere_base_url: "https://chat.agere.ai".into(),
        theme: "auto".into(),
        supports_browser_sign_in: true,
        has_api_key: false,
        oidc_enabled: false,
        oidc_flow: None,
        allow_agere_api_key_setup: None,
        enable_system_trust_store: false,
        pinned_console_url: None,
        sign_in_urls_derived: false,
        agere_provider: None,
        agere_sign_in_urls_derived: false,
        active_credential_source: None,
        agere_active_credential_source: None,
        account_service_unavailable: false,
    }
}
