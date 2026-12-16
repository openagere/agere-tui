//! Startup banner mounts: untrusted-config warning and plan offers.

use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::app::App;
use crate::commands::CommandEvent;
use crate::server::{Client, WorkspaceUntrustedConfigResponse, method};
use crate::utils::cache_store;

const UNTRUSTED_WARNING_SECTION: &str = "untrusted_config_warning";
const UNTRUSTED_WARNING_KEY: &str = "dirs";

/// Mount the post-ready banners once the session history is loaded.
pub fn mount(app: &mut App, runtime: &Value, client: &Arc<Client>) {
    app.session.runtime = runtime.clone();
    fetch_untrusted_config(app, client);
}

/// True when a prompt or command is already waiting to run.
pub(crate) fn submission_waiting(app: &App) -> bool {
    app.session
        .initial_prompt
        .as_deref()
        .is_some_and(|prompt| !prompt.is_empty())
        || !app.queue.is_empty()
        || app.pending_command.is_some()
        || app.session.pending_shell.is_some()
}

mod plan_offer;

pub use plan_offer::{PLAN_OFFER_TITLE, PlanOffer, plan_offer};

fn active_offer(app: &App) -> Option<PlanOffer> {
    let reads = app.whoami.hit(crate::usage_gauge::account_model(app))?;
    plan_offer(&reads.account, reads.auth.as_ref())
}

/// The switch offer of the active model's account read, shown under the banner.
pub fn switch_key_offer(app: &App) -> Option<String> {
    active_offer(app)
        .filter(|offer| offer.switch_key)
        .map(|offer| offer.text)
}

fn fetch_untrusted_config(app: &mut App, client: &Arc<Client>) {
    let (Some(cwd), Some(tx)) = (app.session.cwd.clone(), app.command_tx.clone()) else {
        return;
    };
    let client = client.clone();
    crate::work::spawn(async move {
        let response = client
            .request(
                method::WORKSPACE_TRUST_UNTRUSTED_CONFIG,
                json!({ "cwd": cwd }),
            )
            .await;
        let warning = response
            .ok()
            .and_then(|response| untrusted_warning(&response));
        let _ = tx.try_send(CommandEvent::UntrustedConfig(warning));
    });
}

/// The untrusted-config warning's gate and body: warn once per folder,
/// still surfacing new ones, then record the folders as acknowledged.
pub fn untrusted_warning(response: &Value) -> Option<String> {
    let parsed = WorkspaceUntrustedConfigResponse::deserialize(response).ok()?;
    if parsed.dirs.is_empty() {
        return None;
    }
    let acknowledged =
        cache_store::read_string_list(UNTRUSTED_WARNING_SECTION, UNTRUSTED_WARNING_KEY)
            .unwrap_or_default();
    if parsed.dirs.iter().all(|dir| acknowledged.contains(dir)) {
        return None;
    }
    let mut dirs = acknowledged;
    dirs.extend(parsed.dirs.iter().cloned());
    dirs.sort();
    dirs.dedup();
    cache_store::write_string_list(UNTRUSTED_WARNING_SECTION, UNTRUSTED_WARNING_KEY, &dirs);
    Some(warning_text(&parsed.dirs, &parsed.settings_path))
}

fn warning_text(dirs: &[String], settings_path: &str) -> String {
    let folders = dirs
        .iter()
        .map(|dir| format!("  • {dir}"))
        .collect::<Vec<_>>()
        .join("\n");
    format!(
        "⚠ Untrusted local config folders are being ignored:\n\n{folders}\n\nIf you want them loaded, remove them from \"untrusted\" in {settings_path}, or ask Agere to do it."
    )
}

#[cfg(test)]
mod tests;
