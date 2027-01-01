//! Wizard seeding from the server's resolved view (`setup/status`): the
//! server owns the config read; the client keeps only the `AGERE_THEME`
//! override (env wins over config), and the browser-sign-in answer comes
//! off the wire, not a URL-presence guess.

#[path = "../onboarding_common/status.rs"]
pub(crate) mod status;

use agere_tui::setup::auth::rpc::{ProviderView, SetupStatus};
use agere_tui::setup::wizard::context::matches_launch_snapshot;
use agere_tui::setup::wizard::{self, Action, OnboardingState, Screen, screens};

use super::onboarding_screens::keys::{down, enter, esc};

fn status() -> SetupStatus {
    // The shared agere default, with the theme the seeding test varies.
    SetupStatus {
        theme: "ansi-dark".into(),
        ..status::default_status()
    }
}

#[test]
fn seeding_adopts_the_server_view() {
    let mut wizard = OnboardingState::default();
    wizard::seed(&mut wizard, &status());
    assert_eq!(wizard.context.provider.name, "agere");
    assert_eq!(wizard.context.provider.api_base, "https://api.agere.ai/v1");
    assert_eq!(wizard.context.theme, "ansi-dark");
    assert_eq!(wizard.context.console_base_url, "https://console.agere.ai");
    // The server's browser-sign-in answer is adopted as-is.
    assert!(wizard.context.supports_browser_sign_in);
    // The theme index follows the server's theme.
    assert_eq!(
        wizard.theme_index,
        agere_tui::theme_picker::options()
            .iter()
            .position(|theme| *theme == "ansi-dark")
            .expect("ansi-dark theme")
    );
}

#[test]
fn a_provider_without_auth_urls_maps_to_the_wizard_empty_state() {
    let status = SetupStatus {
        provider: ProviderView {
            name: "llamacpp".into(),
            api_base: "http://127.0.0.1:8080/v1".into(),
            api_key_env_var: String::new(),
            browser_auth_base_url: None,
            browser_auth_api_base_url: None,
            browser_auth_allow_origin_rewrite: false,
            allow_agere_api_key_setup: None,
        },
        theme: "auto".into(),
        supports_browser_sign_in: false,
        ..status()
    };
    let mut wizard = OnboardingState::default();
    wizard::seed(&mut wizard, &status);
    assert!(wizard.context.provider.browser_auth_base_url.is_none());
    assert!(!wizard.context.supports_browser_sign_in);
}

#[test]
fn a_shell_key_in_use_arms_the_override_warning() {
    let mut wizard = OnboardingState::default();
    wizard::seed(
        &mut wizard,
        &SetupStatus {
            active_credential_source: Some("process_env".into()),
            ..status()
        },
    );
    assert_eq!(
        wizard.context.shell_key_override.as_deref(),
        Some("AGERE_API_KEY")
    );

    for source in [None, Some("agere_home_env_file"), Some("os_keyring")] {
        let mut wizard = OnboardingState::default();
        wizard::seed(
            &mut wizard,
            &SetupStatus {
                active_credential_source: source.map(str::to_owned),
                ..status()
            },
        );
        assert_eq!(wizard.context.shell_key_override, None, "{source:?}");
    }
}

fn configured_console_status() -> SetupStatus {
    SetupStatus {
        provider: ProviderView {
            browser_auth_base_url: Some("https://console.acme.internal".into()),
            browser_auth_api_base_url: Some("https://console.acme.internal/api".into()),
            ..status().provider
        },
        console_base_url: "https://console.acme.internal".into(),
        sign_in_urls_derived: true,
        ..status()
    }
}

/// Seed, then take *Launch browser* to the sign-in target screen.
fn at_sign_in_target(status: &SetupStatus) -> OnboardingState {
    let mut wizard = OnboardingState::default();
    wizard::seed(&mut wizard, status);
    wizard.screen = Screen::AuthMethod;
    screens::handle_key(&mut wizard, enter());
    assert_eq!(wizard.screen, Screen::SignInTarget);
    wizard
}

#[test]
fn a_configured_custom_domain_preselects_other() {
    assert_eq!(
        at_sign_in_target(&configured_console_status()).sign_in_target_selected,
        1
    );
}

#[test]
fn a_provider_origin_does_not_prefill_the_custom_domain() {
    let mut wizard = at_sign_in_target(&status());
    assert_eq!(wizard.sign_in_target_selected, 0);
    screens::handle_key(&mut wizard, down());
    screens::handle_key(&mut wizard, enter());
    assert_eq!(wizard.screen, Screen::CustomDomain);
    assert!(wizard.custom_domain.value.is_empty());
}

#[test]
fn reentering_the_sign_in_target_preselects_again() {
    let mut wizard = at_sign_in_target(&configured_console_status());
    screens::handle_key(&mut wizard, down());
    assert_eq!(wizard.sign_in_target_selected, 0);
    screens::handle_key(&mut wizard, esc());
    assert_eq!(wizard.screen, Screen::AuthMethod);
    screens::handle_key(&mut wizard, enter());
    assert_eq!(wizard.sign_in_target_selected, 1);
}

#[test]
fn confirming_the_derived_console_still_resolves_the_tenant() {
    let mut wizard = at_sign_in_target(&configured_console_status());
    screens::handle_key(&mut wizard, enter());
    assert_eq!(wizard.screen, Screen::CustomDomain);
    assert!(matches!(
        screens::handle_key(&mut wizard, enter()),
        Some(Action::StartBrowserSignIn)
    ));
    // The prefilled console keeps the seeded provider, yet its sign-in URLs
    // are not in the config: completion must still fetch /whoami.
    assert_eq!(wizard.context.provider, wizard.config.provider);
    assert!(!matches_launch_snapshot(&wizard.context, &wizard.config));
}
