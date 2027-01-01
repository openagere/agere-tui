//! Native ACP model picker: command routing, two-step thinking transition, search, and cache fallback.

use std::sync::Arc;

use agere_tui::acp_model_picker::{self, AcpModelStep, Event, ModelCommand};
use agere_tui::app::App;
use agere_tui::event_handler::apply_runtime_value;
use agere_tui::focus::Focus;
use agere_tui::server::{
    AcpModelOptionView, AcpModelsReadResponse, AcpThinkingLevelOptionView, Client,
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use serde_json::json;

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn app_with_agy() -> App {
    let mut app = App::default();
    let runtime = json!({"runtime":{"pluginCommands":[{
        "name": "agy",
        "description": "Plan with AGY",
        "commandId": "agy:agy",
        "revision": "r1",
        "subcommands": [
            {"name": "model", "description": "Choose model", "inputHint": "[refresh | reset | <model>]"}
        ]
    }]}});
    apply_runtime_value(&mut app, &runtime);
    app
}

fn sample_response() -> AcpModelsReadResponse {
    AcpModelsReadResponse {
        adapter: "agy".into(),
        provider_label: "AGY".into(),
        current_model: Some("gemini-4-neon".into()),
        current_thought_level: Some("high".into()),
        default_model: Some("gemini-4-neon".into()),
        cached: true,
        error: None,
        models: vec![
            AcpModelOptionView {
                value: "gemini-4-neon".into(),
                name: "Gemini Neon".into(),
                description: None,
                default_thought_level: Some("high".into()),
                thought_levels: vec![
                    AcpThinkingLevelOptionView {
                        value: "low".into(),
                        name: "Low".into(),
                        description: None,
                    },
                    AcpThinkingLevelOptionView {
                        value: "high".into(),
                        name: "High".into(),
                        description: None,
                    },
                ],
            },
            AcpModelOptionView {
                value: "gemini-pro-orchestrator-neon".into(),
                name: "Orchestrator (Neon)".into(),
                description: None,
                default_thought_level: None,
                thought_levels: Vec::new(),
            },
        ],
    }
}

#[test]
fn parses_plugin_model_commands_only_when_server_advertises_model() {
    let mut app = App::default();
    assert_eq!(acp_model_picker::parse_command(&app, "/agy model"), None);
    app = app_with_agy();
    assert_eq!(
        acp_model_picker::parse_command(&app, "/agy model"),
        Some(ModelCommand::Open {
            command: "agy".into(),
            refresh: false
        })
    );
    assert_eq!(
        acp_model_picker::parse_command(&app, "/agy model refresh"),
        Some(ModelCommand::Open {
            command: "agy".into(),
            refresh: true
        })
    );
    assert_eq!(
        acp_model_picker::parse_command(&app, "/agy model reset"),
        Some(ModelCommand::Reset {
            command: "agy".into()
        })
    );
    assert_eq!(
        acp_model_picker::parse_command(&app, "/agy model Orchestrator (Neon)"),
        Some(ModelCommand::Select {
            command: "agy".into(),
            query: "Orchestrator (Neon)".into()
        })
    );
    assert_eq!(acp_model_picker::parse_command(&app, "/agy plan hi"), None);
}

#[test]
fn model_step_opens_thinking_immediately_and_esc_returns_one_level() {
    let mut app = app_with_agy();
    let client = Arc::new(Client::stub());
    acp_model_picker::open(&mut app, &client, "agy".into(), false);
    assert_eq!(app.focus(), Focus::AcpModelPicker);
    let generation = app.acp_model_picker.generation;
    acp_model_picker::apply_event(
        &mut app,
        &client,
        Event::Loaded {
            generation,
            response: sample_response(),
            fetched_live: true,
        },
    );
    assert!(!app.acp_model_picker.loading);
    assert_eq!(app.acp_model_picker.list.selected(), 0);

    acp_model_picker::handle_key(&mut app, &client, key(KeyCode::Enter));
    assert!(matches!(
        app.acp_model_picker.step,
        AcpModelStep::Thinking { model_index: 0, .. }
    ));

    acp_model_picker::handle_key(&mut app, &client, key(KeyCode::Esc));
    assert!(app.acp_model_picker.open);
    assert!(matches!(app.acp_model_picker.step, AcpModelStep::Models));

    acp_model_picker::handle_key(&mut app, &client, key(KeyCode::Down));
    assert_eq!(app.acp_model_picker.list.selected(), 1);
    acp_model_picker::handle_key(&mut app, &client, key(KeyCode::Enter));
    assert!(!app.acp_model_picker.open);
    assert_eq!(app.focus(), Focus::Composer);
}

#[test]
fn search_filters_models_and_esc_leaves_search_before_closing() {
    let mut app = app_with_agy();
    let client = Arc::new(Client::stub());
    acp_model_picker::open(&mut app, &client, "agy".into(), false);
    let generation = app.acp_model_picker.generation;
    acp_model_picker::apply_event(
        &mut app,
        &client,
        Event::Loaded {
            generation,
            response: sample_response(),
            fetched_live: true,
        },
    );
    acp_model_picker::handle_key(&mut app, &client, key(KeyCode::Char('/')));
    for ch in "orch".chars() {
        acp_model_picker::handle_key(&mut app, &client, key(KeyCode::Char(ch)));
    }
    assert_eq!(
        acp_model_picker::filtered_indices(&app.acp_model_picker),
        [1]
    );
    acp_model_picker::handle_key(&mut app, &client, key(KeyCode::Esc));
    assert!(app.acp_model_picker.open);
    assert!(!app.acp_model_picker.search.focused);
    acp_model_picker::handle_key(&mut app, &client, key(KeyCode::Esc));
    assert!(app.acp_model_picker.open);
    assert!(app.acp_model_picker.search.query.is_empty());
    acp_model_picker::handle_key(&mut app, &client, key(KeyCode::Esc));
    assert!(!app.acp_model_picker.open);
}

#[test]
fn empty_cache_read_keeps_picker_open_and_loading_for_live_refresh() {
    let mut app = app_with_agy();
    let client = Arc::new(Client::stub());
    acp_model_picker::open(&mut app, &client, "agy".into(), false);
    let generation = app.acp_model_picker.generation;
    acp_model_picker::apply_event(
        &mut app,
        &client,
        Event::Loaded {
            generation,
            response: AcpModelsReadResponse {
                adapter: "agy".into(),
                provider_label: "AGY".into(),
                cached: false,
                ..AcpModelsReadResponse::default()
            },
            fetched_live: false,
        },
    );
    assert!(app.acp_model_picker.open);
    assert!(app.acp_model_picker.loading);
    assert!(app.acp_model_picker.error.is_none());
}
