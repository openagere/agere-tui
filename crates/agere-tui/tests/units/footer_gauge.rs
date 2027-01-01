//! Context levels and session usage in the footer.

use agere_tui::app::App;
use agere_tui::post_ready::AccountReads;
use agere_tui::ui::footer_gauge::{Usage, bar, level};
use agere_tui::ui::theme;
use agere_tui::usage_gauge;
use serde_json::{Value, json};

use crate::support::{bottom_bar, bottom_bar_row, column, row};

fn app(usage: Value) -> App {
    let mut app = App::default();
    app.session.cwd = Some("/tmp/project".into());
    app.session.startup_config.active_model = "agere-medium-3.5".into();
    app.session.tokens = (23_000, 600_000);
    let account = json!({ "status": "ready", "budget": usage });
    let model = app.session.startup_config.active_model.clone();
    let identity = Value::Null;
    app.whoami.store(
        model,
        AccountReads {
            identity,
            account,
            auth: None,
        },
    );
    app
}

#[test]
fn a_bar_fills_by_eighths_lights_any_usage_and_is_full_only_when_spent() {
    assert_eq!(bar(0.0, 6).0, "      ");
    assert_eq!(bar(0.1, 6).0, "▏     ");
    assert_eq!(bar(40.0, 6).0, "██▍   ");
    assert_eq!(bar(50.0, 6).0, "███   ");
    assert_eq!(bar(99.6, 6).0, "█████▉", "not spent yet");
    assert_eq!(bar(100.0, 6).0, "██████");
    assert_eq!(bar(250.0, 6).0, "██████", "past the allowance stays full");
    assert_eq!(bar(50.0, 0).0, "", "no track, no panic");
}

#[test]
fn a_level_rises_from_the_bottom_and_is_empty_only_at_zero() {
    let levels: Vec<String> = [0.0, 1.0, 25.0, 50.0, 75.0, 99.0, 100.0]
        .into_iter()
        .map(|percent| level(percent).0)
        .collect();
    assert_eq!(levels, [" ", "▁", "▂", "▄", "▆", "▇", "█"]);
}

#[test]
fn the_usage_reads_from_the_account_budget() {
    let account = |budget: Value| json!({ "budget": budget });
    let usage = |percent, payg| Some(Usage { percent, payg });

    assert_eq!(usage_gauge::usage(&json!({ "status": "ready" })), None);
    assert_eq!(usage_gauge::usage(&account(Value::Null)), None);
    let partial = account(json!({ "usagePercentage": 40.0 }));
    assert_eq!(usage_gauge::usage(&partial), usage(40.0, false));
    let spent = account(json!({ "usagePercentage": 100, "paygEnabled": true }));
    assert_eq!(usage_gauge::usage(&spent), usage(100.0, true));
}

#[test]
fn another_model_hides_the_usage_read_for_the_previous_credential() {
    let mut app = app(json!({ "usagePercentage": 40.0 }));
    app.session.startup_config.active_model = "local-model".into();

    assert_eq!(usage_gauge::footer_usage(&app), None);
    assert!(!bottom_bar_row(&mut app, 120).contains("usage"));
}

#[test]
fn a_wide_row_shows_session_input_and_cache_hits_before_context() {
    let mut app = app(json!({ "usagePercentage": 40.0 }));
    app.session.stats.session_prompt_tokens = 35_119_113;
    app.session.stats.session_cached_tokens = 34_519_488;
    app.session.stats.session_completion_tokens = 103_136;

    let row = bottom_bar_row(&mut app, 120);

    let tail = "   used 35.1M 98% · ctx ▎      23k/600k";
    assert!(row.ends_with(tail), "{row:?}");
}

#[test]
fn without_a_budget_no_usage_gauge_is_painted() {
    let mut app = app(Value::Null);

    let row = bottom_bar_row(&mut app, 120);

    assert!(row.ends_with("   ctx ▎      23k/600k"), "{row:?}");
    assert!(!row.contains("usage"));
}

#[test]
fn a_compacted_context_reads_unmeasured_but_a_viewed_subagent_its_own() {
    let mut app = app(Value::Null);
    app.session.tokens = (0, 600_000);
    app.session.context_unmeasured = true;

    let row = bottom_bar_row(&mut app, 120);
    assert!(row.ends_with("   ctx –/600k"), "{row:?}");
    let narrow = bottom_bar_row(&mut app, 18);
    assert!(narrow.trim_end().ends_with(" ctx –"), "{narrow:?}");

    // A viewed subagent's gauge is its own reading.
    app.subagents.viewed_subagent_id = Some("child".into());
    let row = bottom_bar_row(&mut app, 120);
    assert!(row.ends_with(" 0/600k"), "{row:?}");
}

#[test]
fn narrowing_drops_rate_then_usage_and_keeps_context() {
    let mut app = app(Value::Null);
    app.session.stats.session_prompt_tokens = 12_300;
    app.session.stats.session_cached_tokens = 6_150;
    for unmeasured in [false, true] {
        app.session.context_unmeasured = unmeasured;
        let mut row = |width| bottom_bar_row(&mut app, width);
        assert!(row(120).contains("used 12.3K 50% · ctx"));
        assert!((20..50).any(|width| row(width).contains("used 12.3K · ctx")));
        let narrow = row(18);
        assert!(
            narrow.contains("ctx") && !narrow.contains("used"),
            "{narrow:?}"
        );
    }
}

#[test]
fn usage_numbers_match_context_numbers_and_context_keeps_its_track() {
    let mut app = app(json!({ "usagePercentage": 95.0 }));
    app.session.stats.session_prompt_tokens = 1_000_000_000;
    app.session.stats.session_cached_tokens = 0;
    let buffer = bottom_bar(&mut app, 120);
    let row = row(&buffer, 0);
    assert!(row.contains("used 1B 0% · ctx"));
    let at = |text: &str| buffer[(column(&row, text), 0)].style();
    assert_eq!(at("used"), at("/tmp/project"));
    assert_eq!(at("1B"), at("ctx "));
    assert_eq!(at("0%").fg, Some(theme::error()));
    assert_eq!(at("1B"), at("23k/600k"));
    let ctx = column(&row, "ctx ") + "ctx ".len() as u16;
    assert_eq!(buffer[(ctx, 0)].style().fg, Some(theme::gauge_fill()));
    assert_eq!(buffer[(ctx + 5, 0)].style().bg, Some(theme::gauge_track()));
}

#[test]
fn usage_follows_the_viewed_child_and_returns_to_main() {
    let mut app = app(Value::Null);
    app.session.stats.session_prompt_tokens = 90_000;
    app.session.stats.session_cached_tokens = 45_000;
    for (id, input, cached) in [("first", 12_300, 9_840), ("second", 45_600, 22_800)] {
        let child = serde_json::from_value(json!({
            "id": id, "name": id, "agentType": "explore", "status": {"type": "idle"},
            "createdAt": 1, "updatedAt": 1,
            "tokenUsage": {"inputTokens": input, "cachedInputTokens": cached}
        }))
        .unwrap();
        app.subagents.replace_child_session(child);
    }
    for (id, expected) in [
        (Some("first"), "used 12.3K 80%"),
        (Some("second"), "used 45.6K 50%"),
        (None, "used 90K 50%"),
    ] {
        app.subagents.viewed_subagent_id = id.map(str::to_owned);
        assert!(bottom_bar_row(&mut app, 120).contains(expected));
    }
    app.subagents.viewed_subagent_id = Some("missing".into());
    assert!(!bottom_bar_row(&mut app, 120).contains("used "));
}
