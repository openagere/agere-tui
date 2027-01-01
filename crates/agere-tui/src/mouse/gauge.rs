//! The footer gauges as click targets: each toggles the app it opens.

use std::sync::Arc;

use crate::app::App;
use crate::server::Client;

/// A footer gauge whose click toggles the app it opens.
#[derive(Clone, Copy)]
pub(super) enum Gauge {
    Context,
    Usage,
}

impl Gauge {
    pub(super) const ALL: [Gauge; 2] = [Gauge::Context, Gauge::Usage];

    pub(super) fn at(self, app: &App, at: (u16, u16)) -> bool {
        let area = match self {
            Gauge::Usage => app.view.footer_usage_area,
            Gauge::Context => app.view.footer_tokens_area,
        };
        crate::ui::bottom_bar::token_area(app, at) == Some(area)
    }

    pub(super) fn toggle(self, app: &mut App, client: &Arc<Client>) {
        match self {
            _ if app.context_app.open
                && matches!(self, Gauge::Usage) == app.context_app.usage.is_some() =>
            {
                crate::context_app::close(app)
            }
            Gauge::Usage => {
                crate::context_app::open_usage(app);
                crate::telemetry::slash_command_clicked(app, "/usage", "footer");
            }
            Gauge::Context => {
                crate::context_app::open(app, client);
                crate::telemetry::slash_command_clicked(app, "/context", "footer");
            }
        }
    }
}
