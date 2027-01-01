//! The wizard's `setup/submit-choices` payload (credentials plus the
//! post-exit `/theme` write): the full provider and base-URL choices on
//! every completion — the server judges drift — and the theme whenever one
//! was selected, never when none was.

use serde_json::json;

use agere_tui::setup::wizard::OnboardingState;
use agere_tui::setup::wizard::submit;

fn custom_domain_state() -> OnboardingState {
    let mut state = OnboardingState::default();
    state.context.provider.name = "example".into();
    state.context.provider.api_key_env_var = "EXAMPLE_API_KEY".into();
    state.context.provider.api_base = "https://api.globalaegis.net/v1".into();
    state.context.provider.browser_auth_base_url = Some("https://console.globalaegis.net".into());
    state.context.provider.browser_auth_api_base_url =
        Some("https://console.globalaegis.net/api".into());
    state.context.provider.browser_auth_allow_origin_rewrite = true;
    state.context.console_base_url = "https://console.globalaegis.net".into();
    state
}

#[test]
fn the_provider_view_rides_the_wire_as_the_six_field_camelcase_frame() {
    let state = custom_domain_state();
    let choices = submit::choices(&state);
    let provider = choices.provider.expect("provider on every completion");
    // The app-server merges the view onto the full resolved provider, so
    // `backend` and friends never ride the wire. The wire is camelCase.
    assert_eq!(
        json!({
            "name": "example",
            "apiBase": "https://api.globalaegis.net/v1",
            "apiKeyEnvVar": "EXAMPLE_API_KEY",
            "browserAuthBaseUrl": "https://console.globalaegis.net",
            "browserAuthApiBaseUrl": "https://console.globalaegis.net/api",
            "browserAuthAllowOriginRewrite": true,
        }),
        serde_json::to_value(&provider).expect("view serializes")
    );
    assert_eq!(
        choices.console_base_url.as_deref(),
        Some("https://console.globalaegis.net")
    );
    assert_eq!(choices.agere_base_url.as_deref(), Some(""));
    assert_eq!(choices.theme, None);
}

#[test]
fn the_base_urls_always_submit_with_the_provider() {
    let mut state = OnboardingState::default();
    state.context.agere_base_url = "https://agere.globalaegis.net".into();
    let choices = submit::choices(&state);
    assert!(
        choices.provider.is_some(),
        "the provider rides every submit"
    );
    assert_eq!(
        choices.agere_base_url.as_deref(),
        Some("https://agere.globalaegis.net")
    );
    assert_eq!(choices.console_base_url.as_deref(), Some(""));
}

#[test]
fn a_theme_is_submitted_whenever_one_was_selected() {
    // A completed onboarding that selected a theme persists /theme — even
    // the seeded value, not only a moved selection.
    let mut state = OnboardingState {
        theme_selected: true,
        ..OnboardingState::default()
    };
    assert_eq!(submit::choices(&state).theme, Some("auto".into()));
    state.theme_index = 1;
    assert_eq!(
        submit::choices(&state).theme,
        Some(agere_tui::theme_picker::options()[1].to_owned())
    );
}
