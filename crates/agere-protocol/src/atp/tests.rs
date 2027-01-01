//! Unit tests for ATP v1 wire types and unknown-field resilience.

use serde_json::json;

use super::*;

#[test]
fn atp_hello_round_trips_and_ignores_unknown_fields() {
    let req = AtpHelloRequest {
        atp_hello: 1,
        agent_id: "demo-agent".into(),
        build: "1.0.0".into(),
        intent: HelloIntent::Connect,
        client_pid: Some(4242),
        auth: HelloAuth {
            scheme: AuthScheme::Bearer,
            token: Some("tok".into()),
        },
        hold_token: None,
    };
    let wire = serde_json::to_value(&req).unwrap();
    let parsed: AtpHelloRequest = serde_json::from_value(wire).unwrap();
    assert_eq!(parsed, req);

    let future_resp = json!({
        "atpHello": 1,
        "ok": true,
        "protocolVersions": [1, 2],
        "futureField": "ignored"
    });
    let resp: AtpHelloResponse = serde_json::from_value(future_resp).unwrap();
    assert!(resp.ok);
    assert_eq!(resp.protocol_versions, vec![1, 2]);
}

#[test]
fn unknown_enum_variants_fallback_cleanly() {
    let auth: HelloAuth = serde_json::from_value(json!({"scheme": "future_kerberos"})).unwrap();
    assert_eq!(auth.scheme, AuthScheme::Unknown);

    let cb: CallbackRequest = serde_json::from_value(json!({
        "id": "cb-1",
        "kind": "future_widget",
        "title": "Prompt"
    }))
    .unwrap();
    assert_eq!(cb.kind, CallbackKind::Unknown);

    let panel: PanelUpdate = serde_json::from_value(json!({
        "id": "p-1",
        "slot": "floating_drawer"
    }))
    .unwrap();
    assert_eq!(panel.slot, PanelSlot::Unknown);
}

#[test]
fn declarative_primitives_and_capabilities_round_trip() {
    let caps = Capabilities {
        session: true,
        turn: true,
        catalogs: true,
        forms: true,
        sharing: true,
        ..Default::default()
    };
    let decoded: Capabilities =
        serde_json::from_value(serde_json::to_value(&caps).unwrap()).unwrap();
    assert_eq!(decoded, caps);

    let catalog = CatalogDescriptor {
        id: "tools".into(),
        title: "Tools".into(),
        searchable: true,
        ..Default::default()
    };
    let catalog_dec: CatalogDescriptor =
        serde_json::from_value(serde_json::to_value(&catalog).unwrap()).unwrap();
    assert_eq!(catalog_dec, catalog);
}

#[test]
fn optional_services_require_an_explicit_ready_state() {
    for value in [
        json!({}),
        json!({"optionalServices": null}),
        json!({"optionalServices": {}}),
    ] {
        let caps: Capabilities = serde_json::from_value(value).unwrap();
        assert!(!caps.service_ready("account"));
    }
    let caps: Capabilities = serde_json::from_value(json!({
        "voice": true,
        "optionalServices": {"account": "disabled", "voice": "ready", "sync": "future"}
    }))
    .unwrap();
    assert!(caps.service_ready("voice"));
    assert!(!caps.service_ready("account"));
    assert!(!caps.service_ready("sync"));
    assert!(!caps.service_ready("feedback"));
    assert!(
        !Capabilities {
            voice: false,
            ..caps
        }
        .service_ready("voice")
    );
}
