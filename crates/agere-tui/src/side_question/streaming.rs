//! A `/btw` answer streamed in: each notification carries the whole of it so far.

use crate::app::App;

/// Names a question's request on the wire, so its streamed answer finds it.
const REQUEST_PREFIX: &str = "btw-";

pub(super) fn request_id(request: u64) -> String {
    format!("{REQUEST_PREFIX}{request}")
}

/// Show the answer to a question as the server writes it: `text` is the whole of it so far.
pub fn stream(app: &mut App, params: &serde_json::Value) {
    let Ok(delta) =
        <crate::server::SessionSideQuestionDeltaParams as serde::Deserialize>::deserialize(params)
    else {
        return;
    };
    let Some(request) = delta
        .request_id
        .strip_prefix(REQUEST_PREFIX)
        .and_then(|id| id.parse::<u64>().ok())
    else {
        return;
    };
    let text = delta.text.as_str();
    let state = &mut app.side_question;
    let Some(index) = state.waiting_on(request) else {
        return;
    };
    let Some(exchange) = state.threads[index].exchanges.last_mut() else {
        return;
    };
    exchange.streamed = text.to_owned();
    if !state.open || state.current != index {
        return;
    }
    // Only the growing answer is rewritten: the rest of the thread keeps its laid-out rows.
    let number = state.threads[index].exchanges.len() - 1;
    let exchange = &state.threads[index].exchanges[number];
    let transcript = &mut app.view.transcript;
    transcript.aside(|transcript| super::chat::write_answer(transcript, index, number, exchange));
}
