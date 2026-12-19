//! `/btw` side questions: `session/sideQuestion` and its streamed answer.

use serde::{Deserialize, Serialize};

/// One answered exchange of a thread, sent back so the next question has its context.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SideQuestionPrevious {
    pub question: String,
    pub answer: String,
}

/// `session/sideQuestion` params: a question asked from the conversation, never added to it.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSideQuestionParams {
    pub session_id: String,
    pub question: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub previous: Vec<SideQuestionPrevious>,
    /// Names the request on the wire, so its streamed answer (`session/sideQuestion/delta`) finds it.
    pub request_id: String,
}

/// `session/sideQuestion` result.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SessionSideQuestionResponse {
    pub answer: Option<String>,
}

/// `session/sideQuestion/delta` params: `text` is the whole answer as written so far.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SessionSideQuestionDeltaParams {
    pub session_id: String,
    pub request_id: String,
    pub text: String,
}
