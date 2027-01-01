//! The answered `ask_user_question` row: the count (or the one answer) folded, one row per answer open.
//! Worded here until the server's display carries a header per answer.

use serde::Deserialize;
use serde_json::Value;
use unicode_width::UnicodeWidthStr;

use super::effect::Header;
use super::proto_questions::{UserQuestion, UserQuestionRequest, UserQuestionResult};
use crate::utils::text::{ellipsize, multi_line, single_line};

/// Widest question shown as a row label when the question has no header.
const LABEL_WIDTH: usize = 40;
/// Widest command/target shown on a collapsed permission-approval header row.
const PERMISSION_TARGET_WIDTH: usize = 72;
/// Maximum context lines shown when an answered permission approval is expanded.
const MAX_PERMISSION_CONTEXT_LINES: usize = 8;

struct Answered {
    header: Option<String>,
    question: String,
    context: String,
    answer: String,
}

impl Answered {
    /// The question's header, else the question cut to `width` columns.
    fn label(&self, width: usize) -> String {
        self.header
            .clone()
            .unwrap_or_else(|| ellipsize(&single_line(&self.question), width))
    }
}

/// The answers paired with their question's header, or `None` when there is nothing answered.
fn answered(input: Option<&Value>, output: Option<&Value>) -> Option<Vec<Answered>> {
    let result = UserQuestionResult::deserialize(output?).ok()?;
    if result.cancelled || result.answers.is_empty() {
        return None;
    }
    let questions = input
        .and_then(|input| UserQuestionRequest::deserialize(input).ok())
        .map(|request| request.questions)
        .unwrap_or_default();
    let answered = result.answers.into_iter().enumerate().map(|(at, answer)| {
        let asked = |question: &&UserQuestion| -> bool { question.question == answer.question };
        let matched = (questions.get(at).filter(asked)).or_else(|| questions.iter().find(asked));
        let header = matched
            .map(|question| single_line(&question.header))
            .filter(|header| !header.is_empty());
        let context = matched
            .map(|question| question.context.clone())
            .unwrap_or_default();
        Answered {
            header,
            question: answer.question,
            context,
            answer: single_line(&answer.answer),
        }
    });
    Some(answered.collect())
}

/// Whether the call has an answer to unfold: false once the user dismissed the questions.
pub fn is_answered(output: Option<&Value>) -> bool {
    answered(None, output).is_some()
}

fn permission_header_message(one: &Answered) -> String {
    let prefix = one
        .header
        .as_deref()
        .and_then(|h| h.split(" · ").next())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let flat_question = single_line(&one.question);
    let target = flat_question
        .split_once('`')
        .and_then(|(_, rest)| rest.rsplit_once('`').map(|(inner, _)| inner))
        .map(str::trim)
        .filter(|s| !s.is_empty());
    match (prefix, target) {
        (Some(prefix), Some(target)) => {
            let short = ellipsize(&single_line(target), PERMISSION_TARGET_WIDTH);
            format!("{prefix} · `{short}` → {}", one.answer)
        }
        (_, Some(target)) => {
            let short = ellipsize(&single_line(target), PERMISSION_TARGET_WIDTH);
            format!("`{short}` → {}", one.answer)
        }
        _ => {
            let short = ellipsize(&flat_question, PERMISSION_TARGET_WIDTH);
            format!("{short} → {}", one.answer)
        }
    }
}

/// `Answered N questions`, or `Answered label → answer` for a single question.
pub fn header(
    input: Option<&Value>,
    output: Option<&Value>,
    is_permission: bool,
) -> Option<Header> {
    let message = match answered(input, output)?.as_slice() {
        [one] if is_permission => permission_header_message(one),
        [one] => format!("{} → {}", one.label(usize::MAX), one.answer),
        many => format!("{} questions", many.len()),
    };
    Some(("Answered", message, ""))
}

/// One aligned `label → answer` row per question; a single question shows its full text instead.
pub fn body(input: Option<&Value>, output: Option<&Value>, is_permission: bool) -> Vec<String> {
    let Some(answered) = answered(input, output) else {
        return Vec::new();
    };
    if let [one] = answered.as_slice() {
        let mut lines: Vec<String> = multi_line(&one.question)
            .lines()
            .map(str::to_owned)
            .collect();
        if is_permission && !one.context.trim().is_empty() {
            let context_lines: Vec<String> = multi_line(&one.context)
                .lines()
                .map(str::trim_end)
                .filter(|line| !line.is_empty())
                .map(str::to_owned)
                .collect();
            if context_lines.len() > MAX_PERMISSION_CONTEXT_LINES {
                lines.extend(context_lines.into_iter().take(MAX_PERMISSION_CONTEXT_LINES));
                lines.push("…".to_owned());
            } else {
                lines.extend(context_lines);
            }
        }
        lines.push(format!("→ {}", one.answer));
        return lines;
    }
    let labels: Vec<String> = answered.iter().map(|a| a.label(LABEL_WIDTH)).collect();
    let width = labels.iter().map(|label| label.width()).max().unwrap_or(0);
    labels
        .iter()
        .zip(&answered)
        .map(|(label, a)| {
            let pad = " ".repeat(width - label.width());
            format!("{label}{pad} → {}", a.answer)
        })
        .collect()
}
