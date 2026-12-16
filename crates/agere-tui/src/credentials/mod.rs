//! The client-side read-only credential read model:
//! env, dotenv, and OS keyring reads. Writes stay server-side through
//! setup/store-credential — no set/delete surface lives here.

pub use agere_client::credentials::dotenv;
pub mod keyring;
pub mod manifest;
pub mod oidc;

/// Credential carried by client-owned first-party requests (audio/TTS).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RequestCredential {
    ApiKey(String),
    Oidc,
}

/// Resolve the request credential for `env_key` on an initialized connection:
/// when `env_key == "AGERE_API_KEY"`, follows the server-bound auth
/// mechanism on `client` (falling back to the rollout flag only for older
/// servers that omit `cliAuthMechanism`), then reads process env and keyring.
pub fn resolve_request_credential(
    env_key: &str,
    client: Option<&crate::server::Client>,
) -> Option<RequestCredential> {
    if env_key == "AGERE_API_KEY" && oidc::uses_oidc_for_client(client) {
        // Optimistic: the server's handshake decides whether a session is stored.
        return Some(RequestCredential::Oidc);
    }
    resolve_local_api_key(env_key).map(RequestCredential::ApiKey)
}

/// A non-empty process env value first (empty reads as absent), then the OS
/// keyring: `ai.agere.app`, then the legacy `agere` service (the server
/// migrates legacy entries; the client only reads).
pub fn resolve_api_key(env_key: &str) -> Option<String> {
    resolve_local_api_key(env_key)
}

/// Resolve an API key directly from process env and the OS keyring, without
/// consulting OIDC mode.
pub fn resolve_local_api_key(env_key: &str) -> Option<String> {
    if env_key.is_empty() {
        return None;
    }
    if let Some(value) = std::env::var_os(env_key).filter(|value| !value.is_empty()) {
        // A present value is present even when it is not UTF-8.
        return Some(value.to_string_lossy().into_owned());
    }
    keyring::get_api_key_from_keyring(env_key)
}

/// [`resolve_local_api_key`] reading the keyring services `services` names,
/// or the defaults when `None`.
fn resolve_manifest_api_key(env_key: &str, services: Option<&[String]>) -> Option<String> {
    if let Some(value) = std::env::var_os(env_key).filter(|value| !value.is_empty()) {
        return Some(value.to_string_lossy().into_owned());
    }
    match services {
        Some(services) => keyring::get_api_key_from_services(env_key, services),
        None => keyring::get_api_key_from_keyring(env_key),
    }
}

/// Whether the active provider's key resolves: the cheap pre-spawn probe
/// that lets a normal launch skip the pre-session `setup/status` and overlap
/// the child boot with the first draw, while a negative one opens the
/// onboarding welcome at once. The credentials manifest names the variable
/// and the keyring services (see [`manifest`]); with no usable manifest,
/// `AGERE_API_KEY` or a stored OIDC session decides. A positive probe never
/// decides the key IS valid: it only skips the pre-session check and defers
/// to the session handshake's typed missing-key verdict — the universal
/// backstop that session start, resume, continue, and fork all raise
/// server-side. A negative one is corrected by the pre-session
/// `setup/status` before any choice is asked.
pub fn default_key_present() -> bool {
    key_present_with(manifest::load().as_ref())
}

/// [`default_key_present`] with the manifest `manifest` (`None`: no usable one).
pub fn key_present_with(manifest: Option<&manifest::Manifest>) -> bool {
    let key_present = match manifest {
        Some(manifest) if manifest.needs_no_key() => true,
        Some(manifest) => resolve_manifest_api_key(
            &manifest.api_key_env_var,
            manifest.keyring_services.as_deref(),
        )
        .is_some(),
        None => resolve_local_api_key("AGERE_API_KEY").is_some() || oidc::has_stored_oidc_session(),
    };
    if key_present {
        return true;
    }
    // When AGERE_ACTIVE_MODEL is set, the active provider may not need a key
    // (e.g. local). Be optimistic: draw first, let the handshake's typed
    // MissingApiKey verdict be the universal backstop.
    if std::env::var_os("AGERE_ACTIVE_MODEL").is_some_and(|v| !v.is_empty()) {
        return true;
    }
    false
}
