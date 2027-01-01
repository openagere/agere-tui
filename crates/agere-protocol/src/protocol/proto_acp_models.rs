//! App-server wire types for `acp/models/read` and `acp/models/update` (ADR 0014).

use serde::Deserialize;

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AcpThinkingLevelOptionView {
    pub value: String,
    pub name: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AcpModelOptionView {
    pub value: String,
    pub name: String,
    pub description: Option<String>,
    pub default_thought_level: Option<String>,
    #[serde(deserialize_with = "crate::utils::json::lenient")]
    pub thought_levels: Vec<AcpThinkingLevelOptionView>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AcpModelsReadResponse {
    pub adapter: String,
    pub provider_label: String,
    pub current_model: Option<String>,
    pub current_thought_level: Option<String>,
    pub default_model: Option<String>,
    #[serde(deserialize_with = "crate::utils::json::lenient")]
    pub models: Vec<AcpModelOptionView>,
    pub cached: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AcpModelsUpdateResponse {
    pub adapter: String,
    pub provider_label: String,
    pub model: Option<String>,
    pub thought_level: Option<String>,
    pub summary: String,
    pub message: String,
}
