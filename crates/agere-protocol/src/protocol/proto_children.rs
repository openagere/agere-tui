//! Child-session wire types (app-server `PublicChildSession` and its status union).

use serde::Deserialize;
use serde_json::Value;

use super::types::TokenUsage;

/// Session status union (app-server `PublicSessionStatus`). Unknown wire tags read
/// as `Unknown`, so a newer server never breaks the client (ADR 0014).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SessionStatus {
    Running,
    Blocked,
    Failed,
    Archived,
    Idle,
    #[default]
    Unknown,
}

impl SessionStatus {
    fn from_union(union: &Value) -> Self {
        match union.get("type").and_then(Value::as_str) {
            Some("running") => Self::Running,
            Some("blocked") => Self::Blocked,
            Some("failed") => Self::Failed,
            Some("archived") => Self::Archived,
            Some("idle") => Self::Idle,
            _ => Self::Unknown,
        }
    }
}

/// The model a child's agent type declares (app-server `PublicChildModel`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChildModel {
    pub display_name: String,
    pub thinking: String,
}

impl ChildModel {
    /// `name[thinking]`, as the banner names the session's model.
    pub fn label(&self) -> String {
        format!("{}[{}]", self.display_name, self.thinking)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ChildProgress {
    #[serde(deserialize_with = "crate::utils::json::lenient")]
    pub tools: Vec<ChildToolActivity>,
    pub completed_steps: u32,
    pub total_steps: u32,
    pub running_tools: u32,
    pub failed_tools: u32,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ChildToolActivity {
    pub number: u32,
    pub kind: ChildToolKind,
    pub status: ChildToolStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChildToolKind {
    Read,
    Edit,
    Delete,
    Move,
    Search,
    Execute,
    Think,
    Fetch,
    SwitchMode,
    #[serde(other)]
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChildToolStatus {
    Pending,
    InProgress,
    Completed,
    Failed,
}

/// A child (subagent) session (app-server `PublicChildSession`). Required fields
/// have no default, so a malformed child fails its own parse.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(from = "WireChildSession")]
pub struct PublicChildSession {
    pub id: String,
    pub name: String,
    pub agent_type: String,
    pub status: SessionStatus,
    /// The error a `failed` status carries; `None` for every other status.
    pub failure: Option<String>,
    /// The turn a `running` or `blocked` status carries, which stopping it names.
    pub active_turn_id: Option<String>,
    /// The model its agent type declares; `None` runs on the session's.
    pub model: Option<ChildModel>,
    pub token_usage: TokenUsage,
    pub context_usage: Option<TokenUsage>,
    pub created_at: i64,
    pub updated_at: i64,
    /// `acp` when the child runs in an external adapter; `None` for a model subagent.
    pub execution_kind: Option<String>,
    /// The adapter's display name, when `execution_kind` is set.
    pub provider_label: Option<String>,
    /// What the child is for: `plan` or `review`.
    pub purpose: Option<String>,
    pub progress: Option<ChildProgress>,
}

/// `PublicChildSession` as sent: `status` is the whole union, split into the tag and its error.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WireChildSession {
    id: String,
    name: String,
    agent_type: String,
    status: Value,
    #[serde(default)]
    model: Option<ChildModel>,
    #[serde(default)]
    token_usage: TokenUsage,
    #[serde(default)]
    context_usage: Option<TokenUsage>,
    created_at: i64,
    updated_at: i64,
    #[serde(default)]
    execution_kind: Option<String>,
    #[serde(default)]
    provider_label: Option<String>,
    #[serde(default)]
    purpose: Option<String>,
    #[serde(default)]
    progress: Value,
}

impl From<WireChildSession> for PublicChildSession {
    fn from(wire: WireChildSession) -> Self {
        let status = SessionStatus::from_union(&wire.status);
        let failure = match status {
            SessionStatus::Failed => wire.status.get("message").and_then(Value::as_str),
            _ => None,
        };
        let active_turn_id = wire.status.get("activeTurnId").and_then(Value::as_str);
        Self {
            failure: failure.map(str::to_owned),
            active_turn_id: active_turn_id.map(str::to_owned),
            id: wire.id,
            name: wire.name,
            agent_type: wire.agent_type,
            status,
            model: wire.model,
            token_usage: wire.token_usage,
            context_usage: wire.context_usage,
            created_at: wire.created_at,
            updated_at: wire.updated_at,
            execution_kind: wire.execution_kind,
            provider_label: wire.provider_label,
            purpose: wire.purpose,
            progress: serde_json::from_value(wire.progress).ok(),
        }
    }
}

impl PublicChildSession {
    /// Tokens shown in the status row: the context usage when present, else 0.
    pub fn context_tokens(&self) -> u64 {
        match &self.context_usage {
            Some(usage) => usage.total_tokens,
            None => 0,
        }
    }
}

/// `session/childSessionUpdated` params (app-server `ChildSessionUpdatedParams`).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChildSessionUpdatedParams {
    pub child_session: PublicChildSession,
}
