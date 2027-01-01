//! ADR 0015: the narrator's speech client builds under both trust policies.

use agere_tui::tts::build_http_client;
use agere_tui::utils::tls::configure_tls_trust;

#[test]
fn speech_client_builds_with_bundled_and_system_roots() {
    for oidc in [false, true] {
        configure_tls_trust(true);
        assert!(build_http_client(oidc).is_ok());
        configure_tls_trust(false);
        assert!(build_http_client(oidc).is_ok());
    }
}
