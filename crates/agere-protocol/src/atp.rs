//! Vendor-neutral ATP v1 wire types: branding, capabilities, hello handshake, sharing, and declarative UI primitives.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Server-provided branding tokens for white-label TUI rendering.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Branding {
    pub product_name: Option<String>,
    pub short_name: Option<String>,
    pub accent: Option<String>,
    pub prompt_glyph: Option<String>,
    pub welcome_text: Option<String>,
}

/// Capability flags negotiated during `initialize`. Unadvertised surfaces stay hidden.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Capabilities {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub optional_services: Option<std::collections::BTreeMap<String, String>>,
    pub session: bool,
    pub turn: bool,
    pub queue: bool,
    pub history: bool,
    pub approvals: bool,
    pub catalogs: bool,
    pub forms: bool,
    pub panels: bool,
    pub commands: bool,
    pub voice: bool,
    pub sharing: bool,
}

impl Capabilities {
    /// Only an explicit ready state enables an optional service.
    pub fn service_ready(&self, name: &str) -> bool {
        (name != "voice" || self.voice)
            && self
                .optional_services
                .as_ref()
                .and_then(|services| services.get(name))
                .is_some_and(|state| state == "ready")
    }
}

/// Session write-ownership role on a shared connection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SharingRole {
    #[default]
    Holder,
    Observer,
}

/// Connection topology mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SharingMode {
    #[default]
    Private,
    Local,
    Remote,
}

/// Intent carried by an `atpHello` v1 handshake frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HelloIntent {
    #[default]
    Connect,
    Status,
    Stop,
}

/// Transport authentication scheme for `atpHello` v1.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthScheme {
    #[default]
    None,
    Peer,
    Token,
    Bearer,
    Mtls,
    #[serde(other)]
    Unknown,
}

/// Auth credential envelope sent in `atpHello` v1.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct HelloAuth {
    pub scheme: AuthScheme,
    pub token: Option<String>,
}

/// Client-to-server `atpHello` v1 handshake frame.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AtpHelloRequest {
    pub atp_hello: u32,
    pub agent_id: String,
    pub build: String,
    pub intent: HelloIntent,
    pub client_pid: Option<u32>,
    pub auth: HelloAuth,
    pub hold_token: Option<String>,
}

/// Server-to-client `atpHello` v1 handshake response.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AtpHelloResponse {
    pub atp_hello: u32,
    pub ok: bool,
    pub build: Option<String>,
    pub pid: Option<u32>,
    pub channel: Option<String>,
    pub error: Option<String>,
    pub protocol_versions: Vec<u32>,
}

/// Server-advertised dynamic slash command.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CommandDescriptor {
    pub name: String,
    pub aliases: Vec<String>,
    pub description: String,
    pub arguments: Option<String>,
    pub access: Option<String>,
}

/// Descriptor for a generic server-owned catalog overlay.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CatalogDescriptor {
    pub id: String,
    pub title: String,
    pub command: Option<String>,
    pub searchable: bool,
    pub groups: Vec<String>,
    pub empty_text: Option<String>,
}

/// Action available on a [`CatalogItem`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CatalogAction {
    pub id: String,
    pub label: String,
    pub key: Option<String>,
    pub kind: Option<String>,
    pub confirm: Option<String>,
    pub form: Option<FormSchema>,
}

/// One item in a generic catalog list.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CatalogItem {
    pub id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub group: Option<String>,
    pub badges: Vec<String>,
    pub detail_markdown: Option<String>,
    pub actions: Vec<CatalogAction>,
}

/// One field inside a declarative [`FormSchema`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FormField {
    pub name: String,
    pub label: String,
    pub kind: String,
    pub required: bool,
    pub secret: bool,
    pub multiline: bool,
    pub help: Option<String>,
    pub default_value: Option<Value>,
    pub options: Vec<String>,
}

/// Declarative form rendered by callbacks, `/config`, and onboarding.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FormSchema {
    pub title: Option<String>,
    pub description: Option<String>,
    pub fields: Vec<FormField>,
}

/// Slot where a server-driven [`PanelUpdate`] renders.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PanelSlot {
    #[default]
    StatusLeft,
    StatusRight,
    Sidebar,
    AboveInput,
    Tab,
    #[serde(other)]
    Unknown,
}

/// Server-pushed declarative panel content.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PanelUpdate {
    pub id: String,
    pub slot: PanelSlot,
    pub title: Option<String>,
    pub markdown: Option<String>,
    pub items: Vec<String>,
}

/// Severity of a server-pushed [`NoticePayload`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoticeLevel {
    #[default]
    Info,
    Warn,
    Error,
    #[serde(other)]
    Unknown,
}

/// Transient server notification banner.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct NoticePayload {
    pub id: Option<String>,
    pub level: NoticeLevel,
    pub message: String,
    pub markdown: Option<String>,
    pub ttl_ms: Option<u64>,
}

/// Kind of unified `callback/request`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CallbackKind {
    #[default]
    Approval,
    Question,
    Confirm,
    Input,
    Form,
    OpenUrl,
    #[serde(other)]
    Unknown,
}

/// Unified server-to-client interactive callback request.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CallbackRequest {
    pub id: String,
    pub session_id: Option<String>,
    pub kind: CallbackKind,
    pub title: Option<String>,
    pub message: Option<String>,
    pub url: Option<String>,
    pub form: Option<FormSchema>,
    pub payload: Value,
}

#[cfg(test)]
mod tests;
