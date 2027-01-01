//! Native bottom picker for ACP adapter model and thinking-level selection.

use std::sync::Arc;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseEvent};
use serde_json::json;

use crate::app::{App, Severity};
use crate::option_list::{OptionList, SingleAction};
use crate::search_field::{self, Press};
use crate::selection::RegionId;
use crate::server::{
    AcpModelOptionView, AcpModelsReadResponse, AcpModelsUpdateResponse, Client, method,
};
use crate::transcript::local;
use crate::utils::fuzzy;

/// Bound on models retained in the picker (ADR 0016).
const MAX_MODELS: usize = 256;
/// Bound on thinking-level options per model (ADR 0016).
const MAX_LEVELS: usize = 32;
/// Minimum options required before showing a thinking-level choice.
const MIN_OPTIONS: usize = 2;

/// Current step in the two-level ACP model picker.
#[derive(Debug, Default)]
pub enum AcpModelStep {
    #[default]
    Models,
    Thinking {
        model_index: usize,
        list: OptionList<SingleAction>,
    },
}

/// State of the native ACP model picker bottom-app.
#[derive(Default)]
pub struct AcpModelPicker {
    pub open: bool,
    pub command: String,
    pub provider_label: String,
    pub loading: bool,
    pub error: Option<String>,
    pub models: Vec<AcpModelOptionView>,
    pub current_model: Option<String>,
    pub current_thought_level: Option<String>,
    pub default_model: Option<String>,
    pub list: OptionList<SingleAction>,
    pub search: search_field::Search,
    pub step: AcpModelStep,
    pub generation: u64,
}

/// Async server answers applied on the main thread.
pub enum Event {
    Loaded {
        generation: u64,
        response: AcpModelsReadResponse,
        fetched_live: bool,
    },
    LoadFailed {
        generation: u64,
        error: String,
    },
    Updated {
        summary: String,
    },
    UpdateFailed {
        error: String,
    },
}

/// Parsed `/<plugin-command> model [refresh | reset | <query>]`, when the server advertises `model`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelCommand {
    Open { command: String, refresh: bool },
    Reset { command: String },
    Select { command: String, query: String },
}

/// Match a submitted `/<cmd> model ...` against plugin commands that declare a `model` subcommand.
pub fn parse_command(app: &App, text: &str) -> Option<ModelCommand> {
    let trimmed = text.trim().strip_prefix('/')?;
    let mut parts = trimmed.splitn(3, char::is_whitespace);
    let cmd_name = parts.next()?.trim();
    let sub = parts.next()?.trim();
    if sub != "model" {
        return None;
    }
    let has_model = app
        .completion
        .plugin_commands
        .iter()
        .any(|cmd| cmd.name == cmd_name && cmd.subcommands.iter().any(|s| s.name == "model"));
    if !has_model {
        return None;
    }
    let arg = parts.next().map(str::trim).filter(|s| !s.is_empty());
    let command = cmd_name.to_owned();
    Some(match arg {
        None => ModelCommand::Open {
            command,
            refresh: false,
        },
        Some("refresh") => ModelCommand::Open {
            command,
            refresh: true,
        },
        Some("reset") => ModelCommand::Reset { command },
        Some(query) => ModelCommand::Select {
            command,
            query: query.to_owned(),
        },
    })
}

/// Open the picker immediately and load cached choices first (or refresh live when requested).
pub fn open(app: &mut App, client: &Arc<Client>, command: String, refresh: bool) {
    let label = app
        .completion
        .plugin_commands
        .iter()
        .find(|cmd| cmd.name == command)
        .map(|cmd| cmd.name.to_uppercase())
        .unwrap_or_else(|| command.to_uppercase());
    let generation = app.acp_model_picker.generation.wrapping_add(1);
    app.acp_model_picker = AcpModelPicker {
        open: true,
        command: command.clone(),
        provider_label: label,
        loading: true,
        generation,
        ..AcpModelPicker::default()
    };
    spawn_read(app, client, command, generation, refresh, !refresh);
}

/// Trigger a live catalog refresh while the picker stays open.
pub fn refresh(app: &mut App, client: &Arc<Client>) {
    if app.acp_model_picker.command.is_empty() {
        return;
    }
    let generation = app.acp_model_picker.generation.wrapping_add(1);
    app.acp_model_picker.generation = generation;
    app.acp_model_picker.loading = true;
    app.acp_model_picker.error = None;
    let command = app.acp_model_picker.command.clone();
    spawn_read(app, client, command, generation, true, false);
}

/// Reset saved preferences for `command` without opening the picker.
pub fn reset(app: &mut App, client: &Arc<Client>, command: String) {
    spawn_update(
        app,
        client,
        json!({
            "command": command,
            "reset": true,
        }),
    );
}

/// Directly switch to a model matching `query` without opening the picker.
pub fn select_direct(app: &mut App, client: &Arc<Client>, command: String, query: String) {
    spawn_update(
        app,
        client,
        json!({
            "command": command,
            "query": query,
        }),
    );
}

fn spawn_read(
    app: &App,
    client: &Arc<Client>,
    command: String,
    generation: u64,
    refresh: bool,
    cache_only: bool,
) {
    let Some(session_id) = app.session.session_id.clone() else {
        return;
    };
    let client = client.clone();
    crate::ui_event::spawn(app, async move {
        let params = json!({
            "sessionId": session_id,
            "command": command,
            "refresh": refresh,
            "cacheOnly": cache_only,
        });
        match client.request(method::ACP_MODELS_READ, params).await {
            Ok(value) => {
                let response: AcpModelsReadResponse = crate::utils::json::read(&value);
                Event::Loaded {
                    generation,
                    response,
                    fetched_live: refresh || !cache_only,
                }
            }
            Err(error) => Event::LoadFailed {
                generation,
                error: error.to_string(),
            },
        }
    });
}

fn spawn_update(app: &App, client: &Arc<Client>, mut params: serde_json::Value) {
    let Some(session_id) = app.session.session_id.clone() else {
        return;
    };
    if let Some(obj) = params.as_object_mut() {
        obj.insert(
            "sessionId".to_owned(),
            serde_json::Value::String(session_id),
        );
    }
    let client = client.clone();
    crate::ui_event::spawn(app, async move {
        match client.request(method::ACP_MODELS_UPDATE, params).await {
            Ok(value) => {
                let response: AcpModelsUpdateResponse = crate::utils::json::read(&value);
                let summary = if response.summary.is_empty() {
                    format!("{} settings updated.", response.provider_label)
                } else {
                    response.summary
                };
                Event::Updated { summary }
            }
            Err(error) => Event::UpdateFailed {
                error: error.to_string(),
            },
        }
    });
}

/// Apply one server answer, spawning a single live refresh after an empty cache read.
pub fn apply_event(app: &mut App, client: &Arc<Client>, event: Event) {
    match event {
        Event::Loaded {
            generation,
            response,
            fetched_live,
        } => {
            if generation != app.acp_model_picker.generation || !app.acp_model_picker.open {
                return;
            }
            if !response.provider_label.is_empty() {
                app.acp_model_picker.provider_label = response.provider_label;
            }
            app.acp_model_picker.current_model = response.current_model;
            app.acp_model_picker.current_thought_level = response.current_thought_level;
            app.acp_model_picker.default_model = response.default_model;
            if let Some(error) = response.error {
                app.acp_model_picker.loading = false;
                app.acp_model_picker.error = Some(error);
                return;
            }
            if response.models.is_empty() && !fetched_live {
                let command = app.acp_model_picker.command.clone();
                spawn_read(app, client, command, generation, true, false);
                return;
            }
            let mut models = response.models;
            models.truncate(MAX_MODELS);
            for model in &mut models {
                model.thought_levels.truncate(MAX_LEVELS);
            }
            app.acp_model_picker.loading = false;
            app.acp_model_picker.error = if models.is_empty() {
                Some(format!(
                    "{} did not advertise any selectable models.",
                    app.acp_model_picker.provider_label
                ))
            } else {
                None
            };
            app.acp_model_picker.models = models;
            let active = active_model_value(&app.acp_model_picker);
            let initial = app
                .acp_model_picker
                .models
                .iter()
                .position(|m| active.is_some_and(|v| m.value == v))
                .unwrap_or(0);
            app.acp_model_picker.list = OptionList::new(initial);
            app.acp_model_picker.step = AcpModelStep::Models;
        }
        Event::LoadFailed { generation, error } => {
            if generation != app.acp_model_picker.generation || !app.acp_model_picker.open {
                return;
            }
            app.acp_model_picker.loading = false;
            app.acp_model_picker.error = Some(error);
        }
        Event::Updated { summary } => {
            let id = crate::commands::submission::new_message_id();
            local::add_status(&mut app.view.transcript, &id, &summary);
        }
        Event::UpdateFailed { error } => {
            crate::notices::inline(app, Severity::Error, &error);
        }
    }
}

/// Active model value: saved override, else adapter default.
pub fn active_model_value(picker: &AcpModelPicker) -> Option<&str> {
    picker
        .current_model
        .as_deref()
        .or(picker.default_model.as_deref())
}

/// Indices into `models` matching the current search query.
pub fn filtered_indices(picker: &AcpModelPicker) -> Vec<usize> {
    let query = picker.search.query.trim().to_lowercase();
    if query.is_empty() {
        return (0..picker.models.len()).collect();
    }
    let mut scored: Vec<(i64, usize)> = picker
        .models
        .iter()
        .enumerate()
        .filter_map(|(idx, model)| {
            let name_score = fuzzy::score(&query, &model.name.to_lowercase());
            let value_score = fuzzy::score(&query, &model.value.to_lowercase());
            name_score.max(value_score).map(|score| (score, idx))
        })
        .collect();
    scored.sort_by(|(a, ai), (b, bi)| {
        b.cmp(a)
            .then_with(|| picker.models[*ai].name.cmp(&picker.models[*bi].name))
    });
    scored.into_iter().map(|(_, idx)| idx).collect()
}

/// Move the active step's highlight up or down with wrapping.
pub fn navigate(app: &mut App, down: bool) {
    match &mut app.acp_model_picker.step {
        AcpModelStep::Models => {
            let len = filtered_indices(&app.acp_model_picker).len();
            app.acp_model_picker.list.step(down, len, true, |_| true);
        }
        AcpModelStep::Thinking { model_index, list } => {
            let len = app
                .acp_model_picker
                .models
                .get(*model_index)
                .map_or(0, |m| m.thought_levels.len());
            list.step(down, len, true, |_| true);
        }
    }
}

/// Esc returns from thinking levels to models, or closes the picker from models.
pub fn cancel(app: &mut App) {
    match app.acp_model_picker.step {
        AcpModelStep::Thinking { .. } => {
            app.acp_model_picker.step = AcpModelStep::Models;
        }
        AcpModelStep::Models => {
            app.acp_model_picker.open = false;
            app.acp_model_picker.search = search_field::Search::default();
            app.acp_model_picker.generation = app.acp_model_picker.generation.wrapping_add(1);
        }
    }
}

/// Confirm the highlighted model (opening thinking levels immediately when >= 2 exist) or level.
pub fn select(app: &mut App, client: &Arc<Client>) {
    match &app.acp_model_picker.step {
        AcpModelStep::Models => {
            let indices = filtered_indices(&app.acp_model_picker);
            let Some(&model_index) = indices.get(app.acp_model_picker.list.selected()) else {
                return;
            };
            let Some(model) = app.acp_model_picker.models.get(model_index) else {
                return;
            };
            if model.thought_levels.len() >= MIN_OPTIONS {
                let current_for_model = if app.acp_model_picker.current_model.as_deref()
                    == Some(model.value.as_str())
                {
                    app.acp_model_picker
                        .current_thought_level
                        .as_deref()
                        .or(model.default_thought_level.as_deref())
                } else {
                    model.default_thought_level.as_deref()
                };
                let selected = model
                    .thought_levels
                    .iter()
                    .position(|lvl| current_for_model.is_some_and(|v| lvl.value == v))
                    .unwrap_or(0);
                app.acp_model_picker.step = AcpModelStep::Thinking {
                    model_index,
                    list: OptionList::new(selected),
                };
                return;
            }
            let command = app.acp_model_picker.command.clone();
            let value = model.value.clone();
            close(app);
            spawn_update(
                app,
                client,
                json!({
                    "command": command,
                    "model": value,
                    "thoughtLevel": serde_json::Value::Null,
                }),
            );
        }
        AcpModelStep::Thinking { model_index, list } => {
            let Some(model) = app.acp_model_picker.models.get(*model_index) else {
                return;
            };
            let Some(level) = model.thought_levels.get(list.selected()) else {
                return;
            };
            let command = app.acp_model_picker.command.clone();
            let model_value = model.value.clone();
            let level_value = level.value.clone();
            close(app);
            spawn_update(
                app,
                client,
                json!({
                    "command": command,
                    "model": model_value,
                    "thoughtLevel": level_value,
                }),
            );
        }
    }
}

fn close(app: &mut App) {
    app.acp_model_picker.open = false;
    app.acp_model_picker.search = search_field::Search::default();
    app.acp_model_picker.step = AcpModelStep::Models;
    app.acp_model_picker.generation = app.acp_model_picker.generation.wrapping_add(1);
}

/// Active option list for mouse scrolling and clicking.
pub fn active_list_mut(picker: &mut AcpModelPicker) -> &mut OptionList<SingleAction> {
    match &mut picker.step {
        AcpModelStep::Models => &mut picker.list,
        AcpModelStep::Thinking { list, .. } => list,
    }
}

/// Handle a keypress while the ACP model picker is focused.
pub fn handle_key(app: &mut App, client: &Arc<Client>, key: KeyEvent) {
    if matches!(app.acp_model_picker.step, AcpModelStep::Thinking { .. }) {
        match key.code {
            KeyCode::Esc => cancel(app),
            KeyCode::Up | KeyCode::Char('k') if plain_key(key) => navigate(app, false),
            KeyCode::Down | KeyCode::Char('j') if plain_key(key) => navigate(app, true),
            KeyCode::Enter => select(app, client),
            _ => {}
        }
        return;
    }
    if search_field::handle_key(&mut app.acp_model_picker.search, &key)
        .handled(|| app.acp_model_picker.list.select(0))
    {
        return;
    }
    match key.code {
        KeyCode::Up | KeyCode::Char('k') if plain_key(key) => navigate(app, false),
        KeyCode::Down | KeyCode::Char('j') if plain_key(key) => navigate(app, true),
        KeyCode::Char('r') if plain_key(key) && !app.acp_model_picker.search.focused => {
            refresh(app, client);
        }
        KeyCode::Enter => select(app, client),
        KeyCode::Esc => cancel(app),
        _ => {}
    }
}

fn plain_key(key: KeyEvent) -> bool {
    key.modifiers
        .intersection(KeyModifiers::CONTROL | KeyModifiers::ALT | KeyModifiers::SUPER)
        .is_empty()
}

/// Route bracketed paste into the search field while browsing models.
pub fn paste_search(app: &mut App, text: &str) {
    if !matches!(app.acp_model_picker.step, AcpModelStep::Models) {
        return;
    }
    if search_field::paste(&mut app.acp_model_picker.search, text) {
        app.acp_model_picker.list.select(0);
    }
}

/// Route mouse clicks, drags, and search-field focus inside the picker.
pub fn mouse(app: &mut App, event: MouseEvent, client: &Arc<Client>) {
    let at = (event.column, event.row);
    let click = crate::mouse::option_gesture(app, event, RegionId::BottomApp, |app| {
        active_list_mut(&mut app.acp_model_picker)
    });
    if matches!(app.acp_model_picker.step, AcpModelStep::Models) {
        let on_option = app.acp_model_picker.list.index_at(at).is_some();
        if search_field::press(&mut app.acp_model_picker.search, &event, true, on_option)
            == Press::Field
        {
            app.acp_model_picker.search.focused = true;
            app.acp_model_picker.list.reset_viewport();
            return;
        }
    }
    if click.is_some() {
        select(app, client);
    }
}
