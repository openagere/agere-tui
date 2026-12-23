//! Welcome banner: the model label, the braille puppy sprite and its click-to-replay round.

use agere_tui::ui::banner::Banner;
use agere_tui::ui::banner::puppy::Puppy;
use agere_tui::utils::startup_cache::StartupConfig;
use serde_json::{Value, json};

fn runtime(display_name: &str, thinking: &str, extra: Value) -> Value {
    let mut runtime = json!({
        "config": {
            "theme": "ansi-dark",
            "activeModel": {"displayName": display_name, "thinking": thinking},
            "models": [{}, {}],
        },
        "skills": [
            {"name": "a"}, {"name": "b"}, {"name": "c"}, {"name": "d"}, {"name": "e"},
            {"name": "builtin", "source": "builtin"},
        ],
    });
    for (key, value) in extra.as_object().unwrap() {
        runtime[key] = value.clone();
    }
    json!({"runtime": runtime})
}

fn config(display_name: &str, thinking: &str, extra: Value) -> StartupConfig {
    StartupConfig::from_runtime("1.0.0", &runtime(display_name, thinking, extra)).unwrap()
}

fn text(banner: &Banner, config: &StartupConfig, width: u16) -> Vec<String> {
    banner
        .view(config, None, width)
        .lines()
        .iter()
        .map(|line| {
            line.spans
                .iter()
                .map(|span| span.content.as_ref())
                .collect()
        })
        .collect()
}

#[test]
fn the_model_label_shows_the_display_name_and_thinking_level() {
    let config = config("glm-5.2 (Agere Hosted)", "max", json!({}));
    assert_eq!(config.active_model, "glm-5.2 (Agere Hosted)[max]");
    let lines = text(&Banner::default(), &config, 120);
    assert!(
        lines
            .iter()
            .any(|line| line.trim_start().ends_with("glm-5.2 (Agere Hosted)[max]")),
        "{lines:?}"
    );
}

#[test]
fn a_given_model_replaces_the_session_s_in_the_banner() {
    let config = config("Medium", "high", json!({}));
    let lines: Vec<String> = Banner::default()
        .view(&config, Some("deepseek[off]"), 120)
        .lines()
        .iter()
        .map(|line| {
            line.spans
                .iter()
                .map(|span| span.content.as_ref())
                .collect()
        })
        .collect();
    assert!(
        lines
            .iter()
            .any(|line| line.trim_end().ends_with("deepseek[off]")),
        "{lines:?}"
    );
    assert!(
        !lines.iter().any(|line| line.contains("Medium")),
        "{lines:?}"
    );
}

#[test]
fn the_brand_line_names_agere_and_the_server_version() {
    let config = config("Medium", "off", json!({}));
    let lines = text(&Banner::default(), &config, 120);
    let brand: String = lines[1].chars().skip(14).collect();
    assert_eq!(brand, "Agere v1.0.0");
}

#[test]
fn a_narrow_banner_stacks_the_puppy_above_the_info_block() {
    let config = config("Medium", "off", json!({}));
    let lines = text(&Banner::default(), &config, 10);
    // The gap, the three puppy rows, a gap, then the three info lines.
    assert_eq!(lines.len(), 1 + 3 + 1 + 3, "{lines:?}");
}

#[test]
fn a_wide_banner_puts_each_info_line_beside_a_puppy_row() {
    let config = config("Medium", "off", json!({}));
    let lines = text(&Banner::default(), &config, 120);
    // The gap, then three rows: puppy cells, then the info text from column 14.
    assert_eq!(lines.len(), 1 + 3, "{lines:?}");
    let puppy = Puppy::default().render();
    for (line, row) in lines[1..].iter().zip(puppy.lines()) {
        assert!(line.starts_with(row), "{line:?} vs {row:?}");
    }
}

#[test]
fn the_text_stays_at_column_14_through_a_whole_round() {
    let config = config("Medium", "off", json!({}));
    let mut banner = Banner::default();
    // More ticks than a round has steps, so every pose is checked.
    for _ in 0..40 {
        let info: String = text(&banner, &config, 120)[1].chars().skip(14).collect();
        assert!(info.starts_with("Agere"), "{info}");
        banner.tick();
    }
}

#[test]
fn the_whale_rows_use_the_brand_gradient() {
    let config = config("Medium", "off", json!({}));
    let lines = Banner::default().view(&config, None, 120);
    let rows = &lines.lines()[1..4];
    let gradient = [
        agere_tui::ui::theme::fixed::ORANGE_LIGHT,
        agere_tui::ui::theme::fixed::ORANGE,
        agere_tui::ui::theme::fixed::ORANGE_DARK,
    ];
    for (row, want) in rows.iter().zip(gradient) {
        assert_eq!(row.spans[0].style.fg, Some(want));
    }
}

#[test]
fn the_first_tick_blinks_and_the_round_returns_to_the_pose() {
    let mut banner = Banner::default();
    let start = banner.puppy_frame();
    assert!(banner.tick(), "the round opens with a blink");
    assert_ne!(banner.puppy_frame(), start);
    // More ticks than the round has steps: it ends back on the pose and rests there.
    for _ in 0..100 {
        banner.tick();
    }
    assert_eq!(banner.puppy_frame(), start);
}

#[test]
fn a_rested_puppy_replays_its_round_after_a_restart() {
    let mut banner = Banner::default();
    for _ in 0..100 {
        banner.tick();
    }
    let rested = banner.puppy_frame();
    assert!(!banner.tick(), "a finished round rests");
    banner.restart();
    assert!(banner.tick(), "a restart replays the round from its blink");
    assert_ne!(banner.puppy_frame(), rested);
}
