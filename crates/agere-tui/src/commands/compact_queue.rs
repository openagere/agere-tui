//! A `/compact` typed during a turn: it waits in the waiting list, and holds the prompts typed after it until it ends.

use std::sync::Arc;

use super::compact::start_compact;
use super::gate::goal_running;
use super::waiting::{self, Waiting};
use crate::app::{App, Severity, Status};
use crate::message_queue::{self, CompactBarrier, QueueItem};
use crate::server::Client;
use crate::transcript::local;

/// Transcript id of the queued `/compact` row.
const QUEUED_ROW: &str = "rs-queued-compact";

/// Queue `/compact` behind the running turn and the prompts queued before it; false when it cannot wait.
pub fn queue(app: &mut App, value: &str) -> bool {
    let busy = matches!(app.session.status, Status::Generating { .. }) || !app.queue.is_empty();
    // Behind a waiting command, its barrier would hold the prompts that command waits for.
    let blocked = app.queue.paused
        || waiting::next_command(app).is_some()
        || holds_prompts(app)
        || message_queue::mutation_in_flight(app)
        || goal_running(app);
    if !busy || blocked || crate::operation::compacting(app) {
        return false;
    }
    if !waiting::push(
        app,
        Waiting::Compact {
            command: value.to_owned(),
            kept: false,
        },
    ) {
        return false;
    }
    app.queue.compact = Some(CompactBarrier::Queued(value.to_owned()));
    local::add_pending_prompt(&mut app.view.transcript, QUEUED_ROW, value);
    true
}

/// Whether a new prompt waits behind the queued `/compact` or the compaction it started.
pub fn holds_prompts(app: &App) -> bool {
    waiting::has_compact(app) || crate::operation::holds_prompts(app)
}

/// Whether a `/compact` waits, for the queue ahead of it or for the turn an interrupt keeps it through, so Ctrl+C can cancel it.
pub fn is_queued(app: &App) -> bool {
    waiting::has_compact(app)
}

/// Whether `item` waits behind the barrier: never sent and not merged into an accepted prompt.
pub fn is_held(app: &App, item: &QueueItem) -> bool {
    !item.ever_sent && item.queue_item_id.is_none() && holds_prompts(app)
}

/// Whether the queued `/compact` waits for the session to go idle: not kept through an interrupt still in flight.
fn waits_for_idle(app: &App) -> bool {
    waiting::has_compact(app) && !kept_through_interrupt(app)
}

/// Keep the queued `/compact` through the interrupt of the started turn, until that turn ends.
pub(super) fn keep_through_interrupt(app: &mut App) {
    waiting::keep_compact(app, true);
}

/// Whether the `/compact` waits for the turn an interrupt sent to run something now.
pub fn kept_through_interrupt(app: &App) -> bool {
    waiting::compact_kept(app)
}

/// A turn ended: the `/compact` kept through an interrupt waits again like any queued one; true when there was one.
pub fn requeue(app: &mut App) -> bool {
    waiting::keep_compact(app, false)
}

/// Whether the queued `/compact` can start: no turn runs or is about to start on either side, no prompt typed before it waits,
/// and no interrupted turn it was kept through is still to end.
pub(super) fn can_start(app: &App) -> bool {
    matches!(app.session.status, Status::Ready)
        && app.operation.is_none()
        && app.session.active_turn_id.is_none()
        && !app.session.take_back_sent
        && !app.queue.paused
        && app.queue.cancelled.is_none()
        && !kept_through_interrupt(app)
        && app.queue.items.iter().all(|item| is_held(app, item))
}

/// Start the queued `/compact` the waiting list took; a goal running by then drops it.
pub(super) fn start(app: &mut App, client: &Arc<Client>, value: &str) {
    app.view.transcript.remove(QUEUED_ROW);
    if goal_running(app) {
        return dropped(app, client, Some("a goal is running"));
    }
    app.queue.compact = Some(CompactBarrier::Running);
    start_compact(app, client, value, true);
    release(app, client);
}

/// End the barrier once its compaction settled, then send the prompts that waited for it.
pub fn release(app: &mut App, client: &Arc<Client>) {
    if holds_prompts(app) {
        return;
    }
    app.queue.compact = None;
    message_queue::flush_pending(app, client);
}

/// Drop the queued `/compact` and send the prompts that waited for it; a `reason` tells the user why.
/// One kept through an interrupt stays.
pub fn drop_queued(app: &mut App, client: &Arc<Client>, reason: Option<&str>) {
    if waits_for_idle(app) && waiting::take_compact(app) {
        app.queue.compact = None;
        app.view.transcript.remove(QUEUED_ROW);
        dropped(app, client, reason);
    }
}

fn dropped(app: &mut App, client: &Arc<Client>, reason: Option<&str>) {
    if let Some(reason) = reason {
        let text = format!("The queued /compact was dropped: {reason}.");
        crate::ui::notice::show_sticky(app, Severity::Warning, &text);
    }
    release(app, client);
}

/// Drop the queued `/compact` when no prompt waiting for it is newer; true when it did.
pub fn cancel_queued(app: &mut App) -> bool {
    let newer = app
        .queue
        .items
        .last()
        .is_some_and(|item| is_held(app, item));
    if newer || !waiting::take_compact(app) {
        return false;
    }
    app.queue.compact = None;
    app.view.transcript.remove(QUEUED_ROW);
    true
}

/// A replaced session takes its queue, and the queued `/compact` with it.
pub fn forget(app: &mut App) {
    if waiting::take_compact(app) {
        app.view.transcript.remove(QUEUED_ROW);
    }
}
