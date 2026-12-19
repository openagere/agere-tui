//! The loading line's spans: spinner, label, elapsed time, hints and notes.

use std::time::Duration;

use ratatui::style::{Modifier, Style};
use ratatui::text::Span;

use super::{failure, hint};
use crate::app::{App, Status};
use crate::hints::Hint;
use crate::utils::datetime::elapsed_seconds;

/// The loading line's spans drawn at `width`; `None` when there is nothing to show or a startup failure shows instead.
pub(super) fn spans(app: &App, width: u16) -> Option<Vec<Span<'static>>> {
    let full = build(app, Some(width), true)?;
    if app.view.loading.egg.is_none() {
        return Some(full);
    }
    let rows = super::wrap::rows(full.clone(), width);
    let clipped = rows
        .first()
        .is_some_and(|row| row.width() > usize::from(width));
    if rows.len() == 1 && !clipped {
        return Some(full);
    }
    let plain = build(app, Some(width), false);
    // An easter egg never costs the line a row nor gets cut: the plain label shows instead.
    match plain {
        Some(plain) if clipped || rows.len() > super::wrap::rows(plain.clone(), width).len() => {
            Some(plain)
        }
        _ => Some(full),
    }
}

/// The spans with the plain label, which layout measures so an easter egg only fills room already free; its natural form without `width`.
pub(super) fn measured(app: &App, width: Option<u16>) -> Option<Vec<Span<'static>>> {
    build(app, width, false)
}

fn build(app: &App, width: Option<u16>, show_egg: bool) -> Option<Vec<Span<'static>>> {
    // The main loading row is hidden while a subagent is viewed, which
    // shows the subagent's own status instead (Running / Waiting for input).
    if let Some(child) = app.subagents.viewed_child() {
        let status = crate::subagents::subagent_loading_status(child.status)?;
        let mut spans = app.view.loading.spans(status, width.unwrap_or(u16::MAX));
        let hints = hint::running(app);
        if !hints.is_empty() {
            spans.push(Span::raw(" "));
            hint::push(&mut spans, String::new(), &hints);
        }
        return Some(spans);
    }
    if failure::rows(app, width.unwrap_or(0)) > 0 {
        return None;
    }
    // Queue mode's own keys replace every other hint for exactly as long as it lasts.
    let queue_hints = crate::input::composer_reachable(app)
        .then(|| crate::message_queue::mode_hints(app))
        .flatten();
    if !app.view.command_loading
        && !matches!(
            app.session.status,
            Status::Starting | Status::Generating { .. }
        )
    {
        let hints = queue_hints?;
        let mut spans = Vec::new();
        hint::push(&mut spans, String::new(), hints);
        return Some(spans);
    }
    let anim = &app.view.loading;
    // An agent that only waits for its background work names what it waits for on
    // the spinner; a program's sleep keeps the plain label.
    let waiting = crate::background_work::only_waiting(app);
    let wait_label = waiting.then(|| {
        app.session.wait_target.as_deref().map_or_else(
            || anim.label().to_owned(),
            |target| format!("Waiting for {target}"),
        )
    });
    let label = match (&wait_label, show_egg) {
        (Some(waiting), _) => waiting.as_str(),
        (None, true) => anim.shown(),
        (None, false) => anim.label(),
    };
    let available = width.filter(|&w| w > 0).unwrap_or(u16::MAX);
    let limit = if waiting || (show_egg && anim.egg.is_some()) {
        u16::MAX
    } else {
        available
    };
    let mut spans = anim.spans(label, limit);

    // Background slash commands have no timer or controls; manual shell commands do.
    // Startup offers no turn interruption; the queue header carries its cancellation.
    let background = app.view.command_loading && app.session.shell_operation_id.is_none();
    if background || app.session.status == Status::Starting {
        let hints = queue_hints.map(<[_]>::to_vec).unwrap_or_default();
        hint::push(&mut spans, String::new(), &hints);
        return Some(spans);
    }

    // Status is always `Generating` here (draw returned above otherwise).
    let elapsed = match (app.session.shell_started_at, app.session.status) {
        (Some(since), _) => anim.elapsed(since),
        (None, Status::Generating { since }) => anim.elapsed(since),
        _ => Duration::default(),
    };
    let hints = queue_hints.map_or_else(|| hint::running(app), <[_]>::to_vec);
    let timer = format!("{} ", elapsed_seconds(elapsed.as_secs()));
    hint::push(&mut spans, timer.clone(), &hints);
    // A callback is waiting for the user to stop typing.
    let note = (crate::question_app::waiting(app)
        || (app.approval.active.is_none() && app.approval.has_pending()))
    .then(|| {
        Span::styled(
            " typing detected, waiting…",
            Style::default().add_modifier(Modifier::DIM | Modifier::ITALIC),
        )
    });
    spans.extend(note.clone());
    match (waiting, width) {
        (true, Some(width)) => Some(shrink(
            spans,
            anim.spans("Waiting", available),
            &timer,
            &hints,
            note,
            width,
        )),
        (false, Some(width)) => {
            fit_bars(&mut spans, width);
            Some(spans)
        }
        _ => Some(spans),
    }
}

/// Shorten the wave before wrapping a timer or dropping a hint.
fn fit_bars(spans: &mut Vec<Span<'static>>, width: u16) -> bool {
    let excess = super::spans_width(spans).saturating_sub(width) as usize;
    if excess == 0 {
        return true;
    }
    let bars = spans.iter().take_while(|s| s.content != " ").count();
    if bars < excess + 2 {
        return false;
    }
    // Sample the whole wave so both endpoints survive on narrow rows.
    let remaining = bars - excess;
    for i in 0..remaining {
        spans.swap(i, i * (bars - 1) / (remaining - 1));
    }
    spans.drain(remaining..bars);
    true
}

/// A waiting line too wide for `width` first reads `Waiting`, then drops its typing note, its hints, then its timer: it never wraps.
fn shrink(
    full: Vec<Span<'static>>,
    short: Vec<Span<'static>>,
    timer: &str,
    hints: &[Hint],
    note: Option<Span<'static>>,
    width: u16,
) -> Vec<Span<'static>> {
    let with = |hints: &[Hint], note: Option<Span<'static>>| {
        let mut spans = short.clone();
        hint::push(&mut spans, timer.to_owned(), hints);
        spans.extend(note);
        spans
    };
    [full, with(hints, note), with(hints, None), with(&[], None)]
        .into_iter()
        .find_map(|mut line| fit_bars(&mut line, width).then_some(line))
        .unwrap_or(short)
}
