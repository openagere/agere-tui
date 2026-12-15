use serde_json::json;

use super::*;

#[test]
fn translates_catalogs_list_and_read() {
    match translate_client_request("catalogs/list", &json!({})) {
        ClientToVibe::SyntheticResult(val) => {
            let catalogs = val["catalogs"].as_array().unwrap();
            assert!(catalogs.iter().any(|c| c["id"] == "mcp"));
            assert!(catalogs.iter().any(|c| c["id"] == "hooks"));
        }
        ClientToVibe::Forward { .. } => panic!("expected synthetic catalogs/list"),
    }

    match translate_client_request("catalogs/read", &json!({ "id": "mcp" })) {
        ClientToVibe::Forward { method, .. } => assert_eq!(method, "mcp_catalog/read"),
        ClientToVibe::SyntheticResult(_) => panic!("expected forward to mcp_catalog/read"),
    }
}

#[test]
fn enriches_initialize_and_maps_mcp_and_callbacks() {
    let init = translate_initialize_result(json!({ "serverInfo": { "name": "vibe" } }));
    assert_eq!(init["branding"]["shortName"], "Vibe");
    assert_eq!(init["capabilities"]["catalogs"], true);

    let mcp = translate_mcp_catalog_result(&json!({
        "servers": [{ "name": "github", "transport": "stdio" }]
    }));
    assert_eq!(mcp["items"][0]["id"], "github");
    assert_eq!(mcp["items"][0]["subtitle"], "stdio");

    let cb = translate_vibe_callback(
        "approval/request",
        &json!({ "id": "a-1", "sessionId": "s-1", "title": "Run shell?" }),
    )
    .unwrap();
    assert_eq!(cb.kind, CallbackKind::Approval);
    assert_eq!(cb.session_id.as_deref(), Some("s-1"));
}

#[test]
fn translates_upstream_responses_and_callbacks() {
    let mut pending = HashMap::new();
    pending.insert("1".into(), ("initialize".into(), None));
    pending.insert("2".into(), ("catalogs/read".into(), Some("mcp".into())));

    let init = translate_upstream_message(
        json!({ "jsonrpc": "2.0", "id": 1, "result": { "serverInfo": { "name": "vibe" } } }),
        &mut pending,
    );
    assert_eq!(init["result"]["branding"]["shortName"], "Vibe");

    let mcp = translate_upstream_message(
        json!({
            "jsonrpc": "2.0",
            "id": 2,
            "result": { "servers": [{ "name": "github", "transport": "stdio" }] }
        }),
        &mut pending,
    );
    assert_eq!(mcp["result"]["items"][0]["id"], "github");
    assert!(pending.is_empty());

    let cb = translate_upstream_message(
        json!({
            "jsonrpc": "2.0",
            "id": 99,
            "method": "approval/request",
            "params": { "id": "a-2", "sessionId": "s-1", "title": "Write file?" }
        }),
        &mut pending,
    );
    assert_eq!(cb["method"], "callback/request");
    assert_eq!(cb["id"], 99);
    assert_eq!(cb["params"]["kind"], "approval");
    assert_eq!(cb["params"]["id"], "a-2");
}

#[test]
fn agere_variables_reach_the_upstream_under_vibe_names() {
    let env = upstream_env([
        ("AGERE_HOME".to_owned(), "/h".to_owned()),
        ("PATH".to_owned(), "/bin".to_owned()),
    ]);
    assert_eq!(env, vec![("VIBE_HOME".to_owned(), "/h".to_owned())]);
}
