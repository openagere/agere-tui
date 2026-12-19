//! Footer mouse: a drag selects its text, even on a button; a click on a button acts on release.

use std::sync::Arc;

use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

use super::gauge::Gauge;
use crate::app::App;
use crate::selection::{self, Release};
use crate::server::Client;
use crate::ui::bottom_bar::BarLinkAction;

pub(super) fn event(app: &mut App, client: &Arc<Client>, event: MouseEvent) {
    let at = (event.column, event.row);
    match event.kind {
        MouseEventKind::Down(MouseButton::Left) => {
            // Honor a copy armed by the previous release before this press drops
            // it; the text was cached at paint time, so no buffer is read.
            crate::ui::bottom_bar::honor_pending_copy(app);
            app.overlays.notice = None;
            // A press on a clickable item is a button press: no text selection, no click chain.
            if crate::ui::bottom_bar::clickable_at(app, at) {
                selection::cancel_drag(app);
                app.selection.chain = Default::default();
                app.selection.press = Some(at);
            } else {
                selection::bottom_bar::press(app, at);
            }
        }
        MouseEventKind::Drag(MouseButton::Left) => selection::bottom_bar::drag(app, at),
        MouseEventKind::Up(MouseButton::Left) => {
            // The press cell and drag flag are cleared by release; read them first.
            let pressed = app.selection.press;
            let dragged = app.selection.dragged;
            let release = selection::release(app);
            // A press and release on the path copies it; on the sessions button it opens Sessions like Left.
            if !matches!(release, Release::Selected) {
                let action = crate::ui::bottom_bar::link_at(app, at)
                    .filter(|link| pressed.is_some_and(|press| link.area.contains(press.into())))
                    .map(|link| link.action.clone());
                match action {
                    Some(BarLinkAction::CopyPath(path)) => crate::ui::notice::copied(app, &path),
                    Some(BarLinkAction::OpenSessions) => {
                        crate::sessions_page::open(
                            app,
                            client,
                            crate::sessions_page::Trigger::Footer,
                        );
                        // A session switch in flight keeps the page shut: nothing to record.
                        if app.sessions_page.open {
                            crate::telemetry::slash_command_clicked(app, "/sessions", "footer");
                        }
                    }
                    // A drag that ends back on the model or the mode is no click.
                    Some(BarLinkAction::OpenModel) if !dragged => {
                        crate::model_picker::open(app, client);
                        crate::telemetry::slash_command_clicked(app, "/model", "footer");
                    }
                    Some(BarLinkAction::OpenMode) if !dragged => crate::mode_picker::open(app),
                    _ => {}
                }
            }
            // A plain click on a gauge toggles the app it opens, a side-channel
            // read that also works while a turn generates.
            let gauge = Gauge::ALL.into_iter().find(|gauge| {
                pressed.is_some_and(|press| gauge.at(app, press)) && gauge.at(app, at)
            });
            if let Some(gauge) = gauge.filter(|_| matches!(release, Release::Nothing) && !dragged) {
                gauge.toggle(app, client);
            }
        }
        _ => {}
    }
}
