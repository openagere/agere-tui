//! Provider/config resolution for onboarding: seeded from the server's
//! resolved view (`setup/status`), never from raw config.toml — the server
//! owns the read side too.

use crate::setup::auth::rpc::{OidcFlow, ProviderView, SetupStatus};

pub const DEFAULT_CONSOLE_BASE_URL: &str = "";

/// Empty initial provider before `setup/status` supplies the server's active provider.
pub fn default_provider() -> ProviderView {
    ProviderView {
        name: String::new(),
        api_base: String::new(),
        api_key_env_var: String::new(),
        browser_auth_base_url: None,
        browser_auth_api_base_url: None,
        browser_auth_allow_origin_rewrite: false,
        allow_agere_api_key_setup: None,
    }
}

/// What the onboarding wizard needs from the current config.
#[derive(Debug, Clone, PartialEq)]
pub struct OnboardingContext {
    pub provider: ProviderView,
    pub agere_base_url: String,
    pub console_base_url: String,
    pub theme: String,
    /// The server's own browser-sign-in answer (`SetupStatus`), not a
    /// client-side guess: it also weighs the provider's backend.
    pub supports_browser_sign_in: bool,
    pub oidc_enabled: bool,
    /// Server-resolved OIDC flow (`SetupStatus.oidcFlow`), when OIDC is enabled.
    pub oidc_flow: Option<OidcFlow>,
    /// The server-resolved TLS trust flag (ADR 0015).
    pub enable_system_trust_store: bool,
    /// The administrator-pinned console URL (`AGERE_CUSTOM_CONSOLE_URL`), when
    /// the server resolved one: sign-in locks to it and the domain cannot be
    /// modified.
    pub pinned_console_url: Option<String>,
    /// The provider's sign-in URLs come from `console_base_url`, not from
    /// the config (`SetupStatus.signInUrlsDerived`).
    pub sign_in_urls_derived: bool,
    /// The provider's key env var when the shell sets it: it overrides any
    /// key setup saves, so the sign-in target screen warns.
    pub shell_key_override: Option<String>,
    /// Whether the connected server advertised `optionalServices.account == "ready"`.
    pub account_service_ready: bool,
}

impl Default for OnboardingContext {
    fn default() -> Self {
        Self {
            provider: default_provider(),
            agere_base_url: String::new(),
            console_base_url: DEFAULT_CONSOLE_BASE_URL.into(),
            theme: "auto".into(),
            supports_browser_sign_in: false,
            oidc_enabled: false,
            oidc_flow: None,
            enable_system_trust_store: false,
            pinned_console_url: None,
            sign_in_urls_derived: false,
            shell_key_override: None,
            account_service_ready: false,
        }
    }
}

impl OnboardingContext {
    /// OIDC follows the explicit Agere AI target, independently of inference.
    pub fn uses_oidc(&self, default_target: bool) -> bool {
        self.oidc_enabled && default_target && self.pinned_console_url.is_none()
    }

    /// Whether signing in with Agere runs the RFC 8628 device flow.
    pub fn uses_oidc_device_flow(&self) -> bool {
        self.uses_oidc(true) && self.oidc_flow == Some(OidcFlow::Device)
    }

    /// Whether the API key screen should show the account key-generation link.
    pub fn shows_account_key_link(&self) -> bool {
        self.account_service_ready
            && self.provider.name == "agere"
            && !self.agere_base_url.is_empty()
    }

    /// Why API key setup is disallowed for the current provider and server state.
    pub fn api_key_setup_blocked_reason(
        &self,
        account_ready: bool,
        custom_domain: bool,
    ) -> Option<&'static str> {
        if self.provider.allow_agere_api_key_setup != Some(false) || custom_domain {
            return None;
        }
        if !account_ready {
            return Some(
                "Account sign-in is unavailable on this server, and API key setup is disabled for this provider. Configure another provider to continue.",
            );
        }
        Some("OIDC mode requires browser sign-in; disable AGERE_CLI_OIDC_ENABLED to use an API key")
    }

    /// Why no credential setup flow is available when the account service is off.
    pub fn credentials_unavailable_reason(&self) -> Option<&'static str> {
        (!self.account_service_ready)
            .then(|| self.api_key_setup_blocked_reason(false, false))
            .flatten()
    }

    /// Seed from the server's resolved view (`setup/status`); the server
    /// already applied the config layering, so the only client-side
    /// override left is `AGERE_THEME`, applied over the injected schema too
    /// (env wins over config).
    pub fn from_status(status: &SetupStatus) -> Self {
        let theme = std::env::var("AGERE_THEME")
            .ok()
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| status.theme.clone());
        Self {
            provider: status.provider.clone(),
            agere_base_url: status.agere_base_url.clone(),
            console_base_url: status.console_base_url.clone(),
            theme,
            supports_browser_sign_in: status.supports_browser_sign_in,
            oidc_enabled: status.oidc_enabled,
            oidc_flow: status.oidc_flow,
            enable_system_trust_store: status.enable_system_trust_store,
            pinned_console_url: status.pinned_console_url.clone(),
            sign_in_urls_derived: status.sign_in_urls_derived,
            shell_key_override: shell_override_env_var(
                status.active_credential_source.as_deref(),
                &status.provider,
            ),
            account_service_ready: !status.account_service_unavailable,
        }
    }
}

/// The provider's key env var when the shell sets it: `process_env` means
/// the shell key shadows any key the wizard saves for that provider.
pub fn shell_override_env_var(source: Option<&str>, provider: &ProviderView) -> Option<String> {
    (source == Some("process_env")).then(|| provider.api_key_env_var.clone())
}

/// Whether the wizard still holds the launch snapshot: provider, console,
/// and agere URL all equal what the server resolved before the wizard opened,
/// so no on-prem tenant resolution could add information. Sign-in URLs
/// derived from `console_base_url` are not in the config, so a snapshot
/// holding them never matches.
pub fn matches_launch_snapshot(context: &OnboardingContext, snapshot: &OnboardingContext) -> bool {
    !snapshot.sign_in_urls_derived
        && context.provider == snapshot.provider
        && context.console_base_url == snapshot.console_base_url
        && context.agere_base_url == snapshot.agere_base_url
}

/// Validate a custom domain URL: reject a broken scheme separator, upgrade
/// scheme-less input to `https://`, then require an http/https URL with a
/// host (pydantic's `HttpUrl`).
pub fn is_valid_custom_domain(value: &str) -> bool {
    let origin = value.trim();
    if origin.is_empty() {
        return false;
    }
    // `https:/example.com` has no scheme separator but a stray `:/`: it can
    // never become a valid origin, before or after the https upgrade.
    if !origin.contains("://") && origin.contains(":/") {
        return false;
    }
    let normalized = if !origin.contains("://") {
        format!("https://{origin}")
    } else {
        origin.to_owned()
    };
    match url::Url::parse(&normalized) {
        Ok(url) => matches!(url.scheme(), "http" | "https") && url.host().is_some(),
        Err(_) => false,
    }
}

/// Resolve browser auth URLs from a domain plus its optional split-horizon
/// API base: the API base defaults to the browser base's own `/api`.
pub fn resolve_browser_auth_urls(domain: &str, api_base_url: Option<&str>) -> (String, String) {
    let base = normalize_origin(domain);
    let api = match api_base_url {
        Some(url) if !url.trim().is_empty() => normalize_origin(url),
        _ => format!("{base}/api"),
    };
    (base, api)
}

/// Whether the sign-in URLs cross origins.
pub fn browser_auth_requires_origin_rewrite(browser_base_url: &str, api_base_url: &str) -> bool {
    origin_key(browser_base_url) != origin_key(api_base_url)
}

/// The CLI-reachable base for account calls: the API base's origin in a
/// split-horizon setup, the browser base otherwise.
pub fn browser_auth_account_base(browser_base_url: &str, api_base_url: Option<&str>) -> String {
    let browser_base = normalize_origin(browser_base_url);
    let Some(api) = api_base_url else {
        return browser_base;
    };
    if !browser_auth_requires_origin_rewrite(browser_base_url, api) {
        return browser_base;
    }
    let Ok(parsed) = url::Url::parse(&normalize_origin(api)) else {
        return browser_base;
    };
    let host = parsed.host_str().unwrap_or_default();
    match parsed.port() {
        Some(port) => format!("{}://{host}:{port}", parsed.scheme()),
        None => format!("{}://{host}", parsed.scheme()),
    }
}

/// The configured custom domain to seed the input with: a non-default
/// browser auth base. An absent URL is the wizard's "no browser sign-in"
/// state.
pub fn configured_custom_domain(provider: &ProviderView) -> Option<String> {
    let base = provider
        .browser_auth_base_url
        .as_deref()
        .unwrap_or_default();
    if base.is_empty() {
        return None;
    }
    Some(base.to_owned())
}

/// The configured split-horizon API base to seed the input with: only a
/// distinct cross-origin API base.
pub fn configured_custom_api_base(provider: &ProviderView) -> Option<String> {
    let base = provider
        .browser_auth_base_url
        .as_deref()
        .unwrap_or_default();
    let api = provider
        .browser_auth_api_base_url
        .as_deref()
        .unwrap_or_default();
    if base.is_empty() || api.is_empty() {
        return None;
    }
    if !browser_auth_requires_origin_rewrite(base, api) {
        return None;
    }
    Some(api.to_owned())
}

/// Honor the server's sign-in target without guessing its domain.
pub fn configured_custom_target(context: &OnboardingContext) -> Option<String> {
    if context.sign_in_urls_derived {
        configured_custom_domain(&context.provider)
    } else {
        configured_custom_api_base(&context.provider)
    }
}

/// The configured split-horizon API base belonging to the admin-pinned
/// console: the pin fixes the browser sign-in host and must not clobber an
/// API base configured for the same deployment. Only returned when the
/// configured browser base normalizes to the pin.
pub fn pinned_console_api_base(provider: &ProviderView, pin: &str) -> Option<String> {
    let browser_base = provider.browser_auth_base_url.as_deref()?;
    let api_base = provider.browser_auth_api_base_url.as_deref()?;
    (normalize_origin(browser_base) == pin).then(|| api_base.to_owned())
}

/// (scheme, host, normalized port) — the origin identity two URLs share or not.
fn origin_key(value: &str) -> (String, String, Option<u16>) {
    match url::Url::parse(&normalize_origin(value)) {
        Ok(parsed) => {
            let port = parsed.port_or_known_default();
            (
                parsed.scheme().to_owned(),
                parsed.host_str().unwrap_or_default().to_owned(),
                port,
            )
        }
        Err(_) => (String::new(), String::new(), None),
    }
}

/// Normalize an origin: add https:// if missing, strip trailing /.
fn normalize_origin(value: &str) -> String {
    let origin = value.trim();
    let with_scheme = if !origin.contains("://") {
        format!("https://{origin}")
    } else {
        origin.to_owned()
    };
    with_scheme.trim_end_matches('/').to_owned()
}
