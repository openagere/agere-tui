//! Bounded live tool rows, separate from the completed group summary.

use crate::server::EffectEntry;
use crate::transcript::LiveTool;
use crate::ui::{
    markdown::{self, LinkedLines, Sc},
    pulse, theme,
};
use crate::utils::{clean::clean_output, text};
use ratatui::{
    style::Modifier,
    text::{Line, Span},
};
use unicode_width::UnicodeWidthStr;

pub(super) fn push(
    lines: &mut LinkedLines,
    effect: &EffectEntry,
    tool: LiveTool,
    width: u16,
    frame: usize,
    expanded: bool,
) {
    let (name, color) = match effect.kind() {
        Some("file_read") => ("Read", theme::text_primary()),
        Some("file_edit") => ("Edit", theme::warning()),
        Some("file_write") => ("Write", theme::success()),
        Some("file_search") => ("Search", theme::text_accent()),
        Some("web_search" | "web_fetch") => ("Web", theme::text_secondary()),
        Some("subagent") => ("Agent", theme::text_accent()),
        _ => ("Shell", theme::ORANGE),
    };
    let width = usize::from(width);
    let label = text::ellipsize(&format!(" {name}  "), width.saturating_sub(1));
    let indent = pulse::GLYPH.width() + label.width();
    let time = if tool.seconds >= 3 && width >= indent + 14 {
        format!(
            " · {}",
            crate::utils::datetime::elapsed_seconds(tool.seconds)
        )
    } else {
        String::new()
    };
    let available = width.saturating_sub(indent + time.len());
    let (_, message, _) = effect.summary();
    let command = text::single_line(&text::bounded_message(message));
    let command = if !expanded && tool.rows == 1 {
        text::ellipsize(&command, available)
    } else {
        command
    };
    let chars = highlight(&command, name == "Shell");
    let output = effect.output_text().get(..tool.output_end).unwrap_or("");
    let start = if expanded {
        0
    } else {
        output.len().saturating_sub(32 * width)
    };
    let cleaned = clean_output(&output[output.ceil_char_boundary(start)..]);
    let output = cleaned.trim_end();
    let header = if expanded {
        usize::MAX
    } else {
        tool.rows
            .saturating_sub(usize::from(!output.is_empty()))
            .clamp(1, 3)
    };
    let mut rows = if available > 0 {
        markdown::wrap_chars(&chars, available)
    } else {
        Vec::new()
    };
    if rows.is_empty() {
        rows.push(Vec::new());
    }
    if rows.len() > header {
        rows.truncate(header);
        let last = &mut rows[header - 1];
        while !last.is_empty() && markdown::cell_width(last) >= available {
            last.pop();
        }
        last.push(('…', theme::muted_style(), None));
    }
    let remaining = if expanded {
        output.len()
    } else {
        tool.rows.saturating_sub(rows.len()).min(3)
    };
    for (index, row) in rows.into_iter().enumerate() {
        let lead = if index == 0 {
            vec![
                Span::styled(
                    pulse::GLYPH,
                    if tool.finished {
                        if effect.success() {
                            theme::text(theme::success())
                        } else {
                            theme::text(theme::error())
                        }
                    } else {
                        pulse::style(frame)
                    },
                ),
                Span::styled(
                    label.clone(),
                    theme::text(color).add_modifier(Modifier::BOLD),
                ),
            ]
        } else if output.is_empty() {
            vec![Span::raw(" ".repeat(indent))]
        } else {
            vec![Span::styled(
                format!("  │{}", " ".repeat(indent.saturating_sub(3))),
                theme::muted_style(),
            )]
        };
        lines.push_row(lead, &row);
        if index == 0
            && !time.is_empty()
            && let Some(line) = lines.lines_mut().last_mut()
        {
            line.spans
                .push(Span::styled(time.clone(), theme::muted_style()));
        }
    }
    if remaining > 0 && width > 4 {
        output_tail(lines, output, remaining, width - 4);
    }
}

fn output_tail(lines: &mut LinkedLines, output: &str, count: usize, width: usize) {
    let mut tail = Vec::new();
    for line in output.lines().rev().take(count) {
        let rows = text::wrap_hard(&text::expand_tabs(line), width);
        tail.extend(rows.into_iter().rev().take(count - tail.len()));
        if tail.len() == count {
            break;
        }
    }
    while tail.last().is_some_and(|row| row.trim().is_empty()) {
        tail.pop();
    }
    for (i, row) in tail.into_iter().enumerate().rev() {
        let style = if row.trim_start().to_ascii_lowercase().starts_with("error") {
            theme::text(theme::error())
        } else {
            theme::muted_style()
        };
        lines.push(Line::from(vec![
            Span::styled(if i == 0 { "  └ " } else { "  │ " }, theme::muted_style()),
            Span::styled(row, style),
        ]));
    }
}

fn highlight(message: &str, shell: bool) -> Vec<Sc> {
    let mut command = true;
    let mut word = true;
    let mut quote = None;
    let mut style = theme::text(theme::foreground());
    message
        .chars()
        .map(|ch| {
            if shell {
                if let Some(q) = quote {
                    if q == ch {
                        quote = None;
                    }
                } else if matches!(ch, '\'' | '"') {
                    quote = Some(ch);
                    style = theme::text(theme::success());
                } else if "|&;<>".contains(ch) {
                    style = theme::text(theme::warning());
                    command = true;
                } else if word && !ch.is_whitespace() {
                    style = theme::text(if command {
                        theme::text_secondary()
                    } else if ch == '-' {
                        theme::text_accent()
                    } else {
                        theme::foreground()
                    });
                    command = false;
                }
                word = ch.is_whitespace() || "|&;<>".contains(ch);
            }
            (ch, style, None)
        })
        .collect()
}
