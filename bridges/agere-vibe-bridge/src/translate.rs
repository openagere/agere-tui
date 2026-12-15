//! Pure bidirectional protocol translator between ATP v1 and Agere Vibe `vibe-app-server`.

use std::collections::HashMap;

use agere_protocol::{
    Branding, CallbackKind, CallbackRequest, Capabilities, CatalogDescriptor, CatalogItem,
};
use serde_json::{json, Value};

/// Translates an incoming ATP client request `(method, params)` to a Vibe JSON-RPC method,
/// or returns an immediate synthetic response when the method is bridge-owned.
pub enum ClientToVibe {
    Forward { method: String, params: Value },
    SyntheticResult(Value),
}

/// Translate an ATP request into a `vibe-app-server` call or bridge response.
pub fn translate_client_request(method: &str, params: &Value) -> ClientToVibe {
    match method {
        "catalogs/list" => ClientToVibe::SyntheticResult(json!({
            "catalogs": [
                CatalogDescriptor {
                    id: "mcp".into(),
                    title: "MCP Servers & Connectors".into(),
                    command: Some("/mcp".into()),
                    searchable: true,
                    ..Default::default()
                },
                CatalogDescriptor {
                    id: "hooks".into(),
                    title: "Hooks".into(),
                    command: Some("/hooks".into()),
                    searchable: true,
                    ..Default::default()
                },
                CatalogDescriptor {
                    id: "loops".into(),
                    title: "Scheduled Loops".into(),
                    command: Some("/loop".into()),
                    searchable: false,
                    ..Default::default()
                }
            ]
        })),
        "catalogs/read" => match params.get("id").and_then(Value::as_str) {
            Some("mcp") => ClientToVibe::Forward {
                method: "mcp_catalog/read".into(),
                params: params.clone(),
            },
            Some("hooks") => ClientToVibe::Forward {
                method: "hooks/list".into(),
                params: params.clone(),
            },
            _ => ClientToVibe::SyntheticResult(json!({ "items": [] })),
        },
        _ => ClientToVibe::Forward {
            method: method.to_owned(),
            params: params.clone(),
        },
    }
}

/// Enrich `vibe-app-server`'s `initialize` response with ATP `Branding` and `Capabilities`.
pub fn translate_initialize_result(mut result: Value) -> Value {
    let branding = Branding {
        product_name: Some("Agere Vibe (via agere-vibe-bridge)".into()),
        short_name: Some("Vibe".into()),
        accent: Some("#FF7000".into()),
        prompt_glyph: Some(">".into()),
        welcome_text: Some("Connected to vibe-app-server through ATP bridge.".into()),
    };
    let capabilities = Capabilities {
        session: true,
        turn: true,
        queue: true,
        history: true,
        approvals: true,
        catalogs: true,
        forms: true,
        panels: true,
        commands: true,
        voice: false,
        sharing: false,
    };
    if let Some(obj) = result.as_object_mut() {
        obj.entry("protocolVersion").or_insert_with(|| json!(1));
        obj.entry("branding")
            .or_insert_with(|| serde_json::to_value(branding).unwrap_or(Value::Null));
        obj.entry("capabilities")
            .or_insert_with(|| serde_json::to_value(capabilities).unwrap_or(Value::Null));
    }
    result
}

/// Convert `mcp_catalog/read` items into generic ATP [`CatalogItem`] records.
pub fn translate_mcp_catalog_result(result: &Value) -> Value {
    let items: Vec<CatalogItem> = result
        .get("servers")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|srv| {
                    let id = srv.get("name").and_then(Value::as_str)?.to_owned();
                    let transport = srv.get("transport").and_then(Value::as_str).map(str::to_owned);
                    Some(CatalogItem {
                        id: id.clone(),
                        title: id,
                        subtitle: transport,
                        group: Some("mcp".into()),
                        ..Default::default()
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    json!({ "items": items })
}

/// Convert a Vibe server-to-client callback notification/request into a unified [`CallbackRequest`].
pub fn translate_vibe_callback(method: &str, params: &Value) -> Option<CallbackRequest> {
    let kind = match method {
        "approval/request" | "session/approval" => CallbackKind::Approval,
        "question/request" | "session/question" => CallbackKind::Question,
        _ => return None,
    };
    let id = params
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or("cb-1")
        .to_owned();
    Some(CallbackRequest {
        id,
        session_id: params
            .get("sessionId")
            .and_then(Value::as_str)
            .map(str::to_owned),
        kind,
        title: params.get("title").and_then(Value::as_str).map(str::to_owned),
        message: params
            .get("message")
            .and_then(Value::as_str)
            .map(str::to_owned),
        payload: params.clone(),
        ..Default::default()
    })
}

/// Translate a single upstream `vibe-app-server` response, request, or notification into ATP v1.
pub fn translate_upstream_message(
    mut msg: Value,
    pending: &mut HashMap<String, (String, Option<String>)>,
) -> Value {
    if let Some(srv_method) = msg.get("method").and_then(Value::as_str) {
        let params = msg.get("params").cloned().unwrap_or_else(|| json!({}));
        if let Some(cb) = translate_vibe_callback(srv_method, &params) {
            msg["method"] = Value::String("callback/request".into());
            msg["params"] = serde_json::to_value(cb).unwrap_or(params);
        }
        return msg;
    }

    if let Some(id_key) = msg.get("id").map(ToString::to_string) {
        if let Some((req_method, catalog_id)) = pending.remove(&id_key) {
            if req_method == "initialize" {
                if let Some(res) = msg.get("result").cloned() {
                    msg["result"] = translate_initialize_result(res);
                }
            } else if req_method == "catalogs/read" && catalog_id.as_deref() == Some("mcp") {
                if let Some(res) = msg.get("result").cloned() {
                    msg["result"] = translate_mcp_catalog_result(&res);
                }
            }
        }
    }
    msg
}

/// `vibe-app-server` reads `VIBE_*`: each `AGERE_*` variable reaches it under that name.
pub fn upstream_env(
    vars: impl IntoIterator<Item = (String, String)>,
) -> Vec<(String, String)> {
    vars.into_iter()
        .filter_map(|(key, value)| {
            key.strip_prefix("AGERE_")
                .map(|rest| (format!("VIBE_{rest}"), value))
        })
        .collect()
}

#[cfg(test)]
mod tests;
