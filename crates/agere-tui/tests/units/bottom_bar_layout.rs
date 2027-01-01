//! The bottom bar's segments: the cwd and its copy icon once shortened, the gauges, and the order they shrink in as the row narrows.

use serde_json::json;

use agere_tui::app::App;
use agere_tui::server::PublicSessionArtifact;
use agere_tui::ui::footer_fit::elide_path;

use crate::support::bottom_bar_row;

const URL: &str = "https://github.com/openagere/agere/pull/123";

fn pr(id: &str, number: u64, status: Option<&str>) -> PublicSessionArtifact {
    serde_json::from_value(json!({
        "id": id,
        "sessionId": "s",
        "kind": "pull_request",
        "provider": "github",
        "externalKey": format!("github.com/openagere/agere/pull/{number}"),
        "externalUrl": URL,
        "discoveredAt": "2026-10-18T10:00:00+00:00",
        "details": { "pullRequestNumber": number, "state": "open", "prStatus": status },
    }))
    .expect("artifact")
}

fn app() -> App {
    let mut app = App::default();
    app.session.cwd = Some("/tmp/project".into());
    app.session.artifacts = vec![pr("a1", 123, Some("mergeable"))];
    app.session.startup_config.active_model = "agere-medium-3.5[high]".into();
    app.session.tokens = (23_000, 600_000);
    app.artifacts_modal.enabled = true;
    app
}

#[test]
fn a_wide_row_shows_every_segment_in_full() {
    let row = bottom_bar_row(&mut app(), 120);

    assert!(row.starts_with("← sessions · /tmp/project "), "{row:?}");
    assert!(!row.contains("#123"), "PRs live on the rail: {row:?}");
    assert!(row.ends_with(" ctx ▎      23k/600k"), "{row:?}");
}

#[test]
fn narrowing_turns_gauges_into_levels_before_the_cwd_shortens() {
    let mut app = app();
    app.chat_input.input = "draft".into();
    app.session.cwd = Some("~/work/dashboard/core/cli-rust".into());
    let mut row = |width| bottom_bar_row(&mut app, width).trim_end().to_owned();

    // The model label sits right of the cwd, so it shrinks and drops only once the
    // cwd is already shortened: the gauge turns into a level, then the cwd shortens.
    assert_eq!(
        row(75),
        "~/work/dashboard/core/cli-rust · agere-medium-3.5[high] ctx ▎      23k/600k"
    );
    assert!(
        row(74).starts_with("~/work/dashboard/core/cli-rust · agere-medium-3.5[high]")
            && row(74).ends_with("ctx ▁ 4%"),
        "the gauge turns into a level first: {}",
        row(74)
    );
    assert_eq!(
        row(63),
        "…/dashboard/core/cli-rust ⧉ · agere-medium-3.5[high]   ctx ▁ 4%",
        "only then the cwd shortens and gains its copy icon"
    );
    assert_eq!(row(20), "…/cli-rust ⧉   ctx ▁");
}

#[test]
fn the_footer_names_the_model_but_not_the_branch() {
    let mut app = app();

    let row = bottom_bar_row(&mut app, 120);

    assert!(
        row.starts_with("← sessions · /tmp/project · agere-medium-3.5[high]"),
        "{row:?}"
    );
    assert!(!row.contains('⎇'), "{row:?}");
}

#[test]
fn the_gauge_reads_the_token_counts_and_its_short_form_never_more_than_full() {
    let mut app = app();
    app.session.tokens = (700_000, 600_000);

    assert!(bottom_bar_row(&mut app, 120).ends_with(" ctx ██████ 700k/600k"));
    assert!(bottom_bar_row(&mut app, 20).ends_with(" ctx █"));
}

#[test]
fn the_cwd_shrinks_to_its_last_directories_once_the_gauge_is_a_level() {
    let mut app = app();
    app.session.cwd = Some("~/work/dashboard/core/cli-rust".into());

    let row = bottom_bar_row(&mut app, 30);

    assert_eq!(row, "…/core/cli-rust ⧉     ctx ▁ 4%");
}

#[test]
fn a_long_path_keeps_its_last_components() {
    assert_eq!(
        elide_path("~/work/dashboard/core", 21),
        "~/work/dashboard/core"
    );
    assert_eq!(elide_path("~/work/dashboard/core", 16), "…/dashboard/core");
    assert_eq!(elide_path("~/work/dashboard/core", 8), "…/core");
    assert_eq!(elide_path("~/work/dashboard/core", 4), "…ore");
    assert_eq!(elide_path("~/work/dashboard/core", 0), "");
}

#[test]
fn a_long_component_shrinks_word_by_word() {
    let path = "~/code/fix-uv-is-too-old/core";
    assert_eq!(elide_path(path, 24), "…/fix-uv-is-too-old/core");
    assert_eq!(elide_path(path, 20), "…uv-is-too-old/core");
    assert_eq!(elide_path(path, 12), "…old/core");
    assert_eq!(elide_path(path, 8), "…/core");
}

#[test]
fn a_pending_quit_hint_hides_the_copy_icon() {
    let mut app = app();
    assert_eq!(
        agere_tui::input::handle_priority_key(
            &mut app,
            &crate::support::stub(),
            crate::support::ctrl('c')
        ),
        Some(false)
    );

    let row = bottom_bar_row(&mut app, 120);

    assert!(row.starts_with("Press Ctrl+C again to quit "), "{row:?}");
    assert!(!row.contains(['⧉', '⎇']), "{row:?}");
    assert!(app.view.bottom_bar_links.is_empty());
}

#[test]
fn without_a_context_window_the_left_side_and_model_stand_alone() {
    let mut app = app();
    app.session.tokens = (5, 0);

    let row = bottom_bar_row(&mut app, 120);

    assert_eq!(
        row.trim_end(),
        "← sessions · /tmp/project · agere-medium-3.5[high]"
    );
}

#[test]
fn windows_paths_keep_their_last_components_too() {
    assert_eq!(
        elide_path(r"C:\Users\me\work\dashboard", 12),
        r"…\dashboard"
    );
    assert_eq!(
        elide_path(r"C:\Users\me\work\dashboard", 17),
        r"…\work\dashboard"
    );
}

#[test]
fn wide_paths_are_cut_on_whole_cells() {
    assert_eq!(elide_path("~/工作/项目/仓库", 8), "…/仓库");
    assert_eq!(elide_path("~/工作/项目/仓库", 4), "…库");
    assert_eq!(elide_path("~/工作/项目/仓库", 2), "…");
    assert_eq!(elide_path("~/abc", 1), "…");
}
