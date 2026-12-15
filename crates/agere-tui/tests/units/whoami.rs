//! The `/whoami` body renderer.

use serde_json::json;

use agere_tui::commands::simple::whoami_text;
use agere_tui::post_ready::AccountReads;

fn reads(account: serde_json::Value) -> AccountReads {
    AccountReads {
        identity: json!({"id": "user-1", "email": "ada@example.com"}),
        account,
        auth: None,
    }
}

#[test]
fn renders_api_key_preview_and_scopes() {
    let text = whoami_text(
        &reads(json!({
            "status": "ready",
            "apiKey": {"preview": "****wxyz", "scope": "workspace", "accessScope": "shared_only"},
        })),
        None,
    );
    assert_eq!(
        text,
        "## Who am I\n\n\
         - **Email**: ada@example.com\n\
         - **API key**: \\*\\*\\*\\*wxyz\n\
         - **Key scope**: workspace\n\
         - **Access scope**: shared\\_only"
    );
}

#[test]
fn omits_access_scope_when_backend_does_not_send_it() {
    let text = whoami_text(
        &reads(json!({
            "status": "ready",
            "apiKey": {"preview": "****wxyz", "scope": "agere", "accessScope": null},
        })),
        None,
    );
    assert!(text.ends_with("- **Key scope**: agere"), "{text}");
}

#[test]
fn omits_api_key_lines_without_api_key() {
    let text = whoami_text(&reads(json!({"status": "unavailable"})), None);
    assert_eq!(text, "## Who am I\n\n- **Email**: ada@example.com");
}

fn auth(sources: serde_json::Value) -> serde_json::Value {
    json!({
        "authKind": "api_key",
        "apiKeyEnvVar": "AGERE_API_KEY",
        "envFilePath": "/nonexistent-home/.agere/.env",
        "sources": sources,
    })
}

#[test]
fn appends_the_credential_source_in_use() {
    let view = auth(json!([
        {"kind": "process_env", "state": "in_use"},
        {"kind": "os_keyring", "state": "available"},
    ]));
    let text = whoami_text(&reads(json!({"status": "unavailable"})), Some(&view));
    assert_eq!(
        text,
        "## Who am I\n\n\
         - **Email**: ada@example.com\n\
         - **Credential source (AGERE\\_API\\_KEY)**: Process environment"
    );
}

#[test]
fn names_the_source_without_an_identity() {
    let view = auth(json!([{"kind": "os_keyring", "state": "in_use"}]));
    let text = whoami_text(&AccountReads::default(), Some(&view));
    assert_eq!(
        text,
        "## Who am I\n\n\
         No Agere account information is available.\n\n\
         - **Credential source (AGERE\\_API\\_KEY)**: OS keyring"
    );
}

#[test]
fn names_the_cli_oidc_session_as_the_source() {
    let view = auth(json!([{"kind": "cli_oidc", "state": "in_use"}]));
    let text = whoami_text(&reads(json!({"status": "unavailable"})), Some(&view));
    assert!(
        text.ends_with("- **Credential source (AGERE\\_API\\_KEY)**: CLI OIDC session"),
        "{text}"
    );
}

#[test]
fn omits_the_source_line_when_none_is_in_use() {
    let view = auth(json!([{"kind": "os_keyring", "state": "available"}]));
    let text = whoami_text(&AccountReads::default(), Some(&view));
    assert!(!text.contains("Credential source"), "{text}");
    let adc = json!({"authKind": "google_adc"});
    assert!(!whoami_text(&AccountReads::default(), Some(&adc)).contains("Credential source"));
}

#[test]
fn ends_with_the_plan_offer_after_the_credential_source() {
    let view = auth(json!([{"kind": "os_keyring", "state": "in_use"}]));
    let text = whoami_text(
        &reads(json!({
            "status": "ready",
            "plan": {"kind": "api", "name": "FREE", "title": "Free"},
            "planOffer": {"kind": "switch_api_key", "url": "https://example.test/key"},
            "apiKey": {"preview": "****wxyz", "scope": "workspace", "accessScope": null},
        })),
        Some(&view),
    );
    assert!(
        text.ends_with(
            "- **Key scope**: workspace\n\
             - **Credential source (AGERE\\_API\\_KEY)**: OS keyring\n\n\
             You have Agere Pro, but this API key (saved `AGERE_API_KEY` from OS keyring) does not use it.\n\n\
             To use your plan, quit and run `agere --setup`, then choose the recommended \
             sign-in option. Or copy your [Agere Pro API key](https://example.test/key), \
             choose **Use an API key** and paste it."
        ),
        "{text}"
    );
}

#[test]
fn warns_about_shell_override_in_whoami_plan_offer() {
    let view = auth(json!([
        {"kind": "process_env", "state": "in_use"},
        {"kind": "os_keyring", "state": "available"},
    ]));
    let text = whoami_text(
        &reads(json!({
            "status": "ready",
            "plan": {"kind": "api", "name": "FREE", "title": "Free"},
            "planOffer": {"kind": "switch_api_key", "url": "https://example.test/key"},
        })),
        Some(&view),
    );
    assert!(
        text.contains("`AGERE_API_KEY` from your shell environment"),
        "{text}"
    );
    assert!(
        text.contains(
            "`AGERE_API_KEY` in your shell environment overrides any saved sign-in or key"
        ),
        "{text}"
    );

    let cached = AccountReads {
        identity: json!({"id": "user-1", "email": "ada@example.com"}),
        account: json!({
            "status": "ready",
            "plan": {"kind": "api", "name": "FREE", "title": "Free"},
            "planOffer": {"kind": "switch_api_key", "url": "https://example.test/key"},
        }),
        auth: Some(view),
    };
    let fallback = whoami_text(&cached, None);
    assert!(
        fallback.contains("- **Credential source (AGERE\\_API\\_KEY)**: Process environment"),
        "{fallback}"
    );
    assert!(
        fallback.contains(
            "`AGERE_API_KEY` in your shell environment overrides any saved sign-in or key"
        ),
        "{fallback}"
    );
}

#[test]
fn a_key_setup_holds_gets_no_shell_advice_in_the_plan_offer() {
    let view = auth(json!([
        {"kind": "process_env", "state": "in_use", "heldBySetup": true},
        {"kind": "os_keyring", "state": "unavailable"},
    ]));
    let text = whoami_text(
        &reads(json!({
            "status": "ready",
            "plan": {"kind": "api", "name": "FREE", "title": "Free"},
            "planOffer": {"kind": "switch_api_key", "url": "https://example.test/key"},
        })),
        Some(&view),
    );
    assert!(
        text.contains(
            "You have Agere Pro, but this API key (`AGERE_API_KEY` kept in memory by setup) \
             does not use it.\n\nTo use your plan, quit and run `agere --setup`"
        ),
        "{text}"
    );
    assert!(!text.contains("shell"), "{text}");
}

#[test]
fn omits_the_plan_offer_without_a_switch_offer() {
    let text = whoami_text(&reads(json!({"status": "ready", "planOffer": null})), None);
    assert!(!text.contains("Agere Pro"), "{text}");
    let upgrade = json!({"status": "ready", "planOffer": {"kind": "upgrade_to_pro", "url": "u"}});
    let text = whoami_text(&reads(upgrade), None);
    assert!(!text.contains("Agere Pro"), "{text}");
}

#[test]
fn shows_the_switch_offer_without_an_identity() {
    let reads = AccountReads {
        identity: serde_json::Value::Null,
        account: json!({"planOffer": {"kind": "switch_api_key", "url": "u"}}),
        auth: None,
    };
    let text = whoami_text(&reads, None);
    assert!(text.starts_with("## Who am I\n\nNo Agere account information is available."));
    assert!(
        text.ends_with("choose **Use an API key** and paste it."),
        "{text}"
    );
}
