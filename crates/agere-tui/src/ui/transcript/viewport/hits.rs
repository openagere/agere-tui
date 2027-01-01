//! Hit-map rows a painted entry adds: its groups' header rows, its chrome columns and its groups' outlines.

use std::ops::Range;

use ratatui::buffer::Buffer;

use super::entry;
use crate::selection::RowChrome;
use crate::transcript::TranscriptEntry;
use crate::ui::markdown;
use crate::ui::transcript::Outline;

/// Register the header row a group `key` paints after `gap` rows at `y`, returning where its content starts.
pub(super) fn push_header(
    hitmap: &mut Vec<(u16, u16, Option<u16>, String)>,
    y: i32,
    bounds: &Range<i32>,
    key: Option<&String>,
    gap: i32,
) -> i32 {
    let Some(key) = key else {
        return y;
    };
    let row = y + gap;
    let (top, bottom) = (row.max(bounds.start), (row + 1).min(bounds.end));
    if bottom > top {
        hitmap.push((top as u16, bottom as u16, None, key.clone()));
    }
    row + 1
}

/// Register the chrome and the outlines of an entry's rows `(rail, content, bottom)`, its columns starting at `left`.
pub(super) fn push_edges(
    (chrome, outlines): (&mut Vec<RowChrome>, &mut Vec<Outline>),
    rows: (i32, i32, i32),
    left: u16,
    expansion: &entry::ExpansionView<'_>,
    value: &TranscriptEntry<'_>,
) {
    let railed = expansion.details.is_some_and(|step| step.expanded);
    let visible = expansion.content_visible();
    let own = visible.then(|| entry::chrome(value, expansion.entry));
    // A /btw thread's `│` rail is chrome like a `Worked for` one: a selection leaves it out.
    let side = crate::side_question::in_thread(value.id);
    push_chrome(chrome, rows, railed || side, own.unwrap_or_default());
    let rail = (expansion.details)
        .filter(|_| railed)
        .map(|step| step.details.key.as_str());
    let group_key = (value.group.as_ref())
        .filter(|_| visible && expansion.group.open())
        .map(|group| {
            if expansion.group.failures_only() {
                group.failures_key()
            } else {
                group.key.clone()
            }
        });
    push_outlines(outlines, rows, left, (rail, group_key.as_deref()));
    if let Some(key) = crate::side_question::rail_key(value.id) {
        push_outlines(outlines, rows, left, (Some(key.as_str()), None));
    }
}

/// Register the chrome of rows `(rail, content, bottom)`: a `Worked for` rail, then the entry's own columns.
pub(in crate::ui::transcript) fn push_chrome(
    chrome: &mut Vec<RowChrome>,
    (rail, content, bottom): (i32, i32, i32),
    railed: bool,
    (border, gutter): (u16, u16),
) {
    let indent = if railed { entry::DETAILS_INDENT } else { 0 };
    if railed && rail < content {
        chrome.push((rail as u16, content as u16, indent, 0, 0));
    }
    if indent > 0 || border > 0 || gutter > 0 {
        chrome.push((content as u16, bottom as u16, indent, border, gutter));
    }
}

/// Paint the hover style on the links under the pointer.
pub(super) fn hover(
    buffer: &mut Buffer,
    links: &[markdown::Link],
    mouse_position: Option<(u16, u16)>,
) {
    let Some(position) = mouse_position else {
        return;
    };
    for link in links.iter().filter(|link| link.contains(position)) {
        link.paint_hover(buffer);
    }
}

/// Register the outline glyph columns of rows `(rail, content, bottom)`: an open `Worked for` rail, then an open tool group's border.
fn push_outlines(
    outlines: &mut Vec<Outline>,
    (rail, content, bottom): (i32, i32, i32),
    mut left: u16,
    (details, group): (Option<&str>, Option<&str>),
) {
    let mut push = |top: i32, left: u16, key: &str| {
        if bottom > top {
            let (rows, columns) = (top as u16..bottom as u16, left..left + 1);
            let key = key.to_owned();
            outlines.push(Outline {
                rows,
                columns,
                key,
                header: false,
            });
        }
    };
    if let Some(key) = details {
        push(rail, left, key);
        left += entry::DETAILS_INDENT;
    }
    if let Some(key) = group {
        push(content, left, key);
    }
}
