//! Custom-domain browser-auth URL resolution.

use agere_tui::setup::auth::rpc::ProviderView;
use agere_tui::setup::wizard::context::{
    OnboardingContext, browser_auth_account_base, browser_auth_requires_origin_rewrite,
    configured_custom_api_base, configured_custom_domain, default_provider, is_valid_custom_domain,
    matches_launch_snapshot, resolve_browser_auth_urls,
};

#[test]
fn an_unchanged_context_matches_the_launch_snapshot() {
    let context = OnboardingContext::default();
    assert!(matches_launch_snapshot(&context, &context.clone()));
}

#[test]
fn a_snapshot_with_sign_in_urls_derived_from_the_console_never_matches() {
    let snapshot = OnboardingContext {
        sign_in_urls_derived: true,
        ..OnboardingContext::default()
    };
    assert!(!matches_launch_snapshot(&snapshot.clone(), &snapshot));
}

#[test]
fn a_custom_domain_or_url_change_leaves_the_launch_snapshot() {
    let snapshot = OnboardingContext::default();

    let mut context = snapshot.clone();
    context.provider.browser_auth_base_url = Some("https://console.example".into());
    assert!(!matches_launch_snapshot(&context, &snapshot));

    let mut context = snapshot.clone();
    context.console_base_url = "https://console.example".into();
    assert!(!matches_launch_snapshot(&context, &snapshot));

    let mut context = snapshot.clone();
    context.agere_base_url = "https://agere.example".into();
    assert!(!matches_launch_snapshot(&context, &snapshot));
}

#[test]
fn browser_auth_urls_default_to_the_browser_base_api() {
    let (base, api) = resolve_browser_auth_urls("connector.example", None);
    assert_eq!(base, "https://connector.example");
    assert_eq!(api, "https://connector.example/api");
}

#[test]
fn browser_auth_urls_honor_the_split_horizon_api_base() {
    let (base, api) = resolve_browser_auth_urls(
        "https://console.example",
        Some("https://connector.internal.example/api/"),
    );
    assert_eq!(base, "https://console.example");
    assert_eq!(api, "https://connector.internal.example/api");
}

#[test]
fn origin_rewrite_is_required_only_across_origins() {
    assert!(browser_auth_requires_origin_rewrite(
        "https://console.example",
        "https://connector.internal.example/api",
    ));
    assert!(!browser_auth_requires_origin_rewrite(
        "https://console.example",
        "https://console.example/api",
    ));
    // An explicit port equals its scheme's default port.
    assert!(!browser_auth_requires_origin_rewrite(
        "https://console.example:443",
        "https://console.example",
    ));
}

#[test]
fn account_base_follows_the_cli_reachable_origin() {
    // Single-host: the browser base keeps its path.
    assert_eq!(
        browser_auth_account_base("https://console.example", None),
        "https://console.example"
    );
    assert_eq!(
        browser_auth_account_base(
            "https://console.example",
            Some("https://console.example/api")
        ),
        "https://console.example"
    );
    // Split horizon: the API base's origin, port included.
    assert_eq!(
        browser_auth_account_base(
            "https://console.example",
            Some("https://connector.internal.example:8443/api")
        ),
        "https://connector.internal.example:8443"
    );
}

#[test]
fn default_setup_is_empty_until_server_seeds_provider() {
    let context = OnboardingContext::default();
    assert!(context.provider.name.is_empty());
    assert!(context.provider.api_base.is_empty());
    assert!(context.provider.api_key_env_var.is_empty());
    assert!(context.provider.browser_auth_base_url.is_none());
    assert!(!context.account_service_ready);
    assert!(!context.supports_browser_sign_in);
    assert!(!context.oidc_enabled);
}

#[test]
fn account_key_link_and_block_reason_follow_account_service_state() {
    let mut context = OnboardingContext {
        agere_base_url: "https://chat.agere.ai".into(),
        ..OnboardingContext::default()
    };
    context.provider.name = "agere".into();
    context.provider.allow_agere_api_key_setup = Some(false);

    assert!(!context.shows_account_key_link());
    let unavailable = context
        .credentials_unavailable_reason()
        .expect("blocked when account is unavailable");
    assert!(unavailable.contains("Account sign-in is unavailable"));
    assert!(!unavailable.contains("OIDC mode requires browser sign-in"));
    assert_eq!(
        context.api_key_setup_blocked_reason(false, false),
        Some(unavailable)
    );
    assert_eq!(context.api_key_setup_blocked_reason(false, true), None);

    context.account_service_ready = true;
    assert!(context.shows_account_key_link());
    assert_eq!(context.credentials_unavailable_reason(), None);
    let oidc = context
        .api_key_setup_blocked_reason(true, false)
        .expect("blocked when account is ready and api key setup is disallowed");
    assert!(oidc.contains("OIDC mode requires browser sign-in"));
}

fn provider(base: &str, api: &str) -> ProviderView {
    ProviderView {
        browser_auth_base_url: Some(base.into()),
        browser_auth_api_base_url: Some(api.into()),
        ..default_provider()
    }
}

#[test]
fn seeds_only_surface_meaningful_configured_values() {
    let default = default_provider();
    assert_eq!(configured_custom_domain(&default), None);
    assert_eq!(configured_custom_api_base(&default), None);

    let custom = provider("https://console.example", "https://console.example/api");
    assert_eq!(
        configured_custom_domain(&custom),
        Some("https://console.example".into())
    );
    // A same-origin API base is the derived default; it would clutter the field.
    assert_eq!(configured_custom_api_base(&custom), None);

    let split = provider(
        "https://console.example",
        "https://connector.internal.example/api",
    );
    assert_eq!(
        configured_custom_api_base(&split),
        Some("https://connector.internal.example/api".into())
    );
}

#[test]
fn custom_domain_validation_accepts_valid_urls() {
    for value in [
        "example.com",
        "https://example.com",
        "http://example.com",
        "sub.domain.example.com",
        "https://custom.example.com/api",
        "http://localhost:8080",
        "localhost",
        "my-company.internal",
        "192.168.1.10",
        "http://[::1]:8080",
    ] {
        assert!(is_valid_custom_domain(value), "{value}");
    }
}

#[test]
fn custom_domain_validation_rejects_invalid_urls() {
    for value in [
        "",
        "https://",
        "https:/",
        "http://",
        "https:// ",
        "example .com",
        "https://exa mple.com",
        "ftp://example.com",
        "http://example.com:notaport",
    ] {
        assert!(!is_valid_custom_domain(value), "{value}");
    }
}
