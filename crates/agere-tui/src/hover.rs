//! The click target under the mouse: it takes the hover background and the hand pointer.

use ratatui::layout::Rect;

use crate::app::App;
use crate::mouse::{self, MouseTarget};
use crate::option_list::OptionView;

mod fields;

/// How a hovered click target shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// The faint hover background.
    Tint,
    /// The hover background with bold text.
    Button,
    /// The markdown link hover style.
    Link,
    /// The hand alone, nothing painted here: a highlighted row keeps its bar, a surface paints its own hover, or the target is conversation content.
    Own,
    /// A text input a click places the caret in: the I-beam, no hover.
    Caret,
    /// A `/btw` thread's rail, which folds the thread: drawn heavy and bold.
    Rail,
}

/// A hovered click target: how it looks and the rows it tints.
#[derive(Debug, PartialEq, Eq)]
pub struct Hover {
    pub look: Look,
    pub rows: Vec<Rect>,
}

fn hover(look: Look, rows: Vec<Rect>) -> Option<Hover> {
    Some(Hover { look, rows })
}

/// A target that takes the hand alone.
fn hand() -> Hover {
    Hover {
        look: Look::Own,
        rows: Vec::new(),
    }
}

/// Whether a click at `at` acts on something, selection or not.
pub fn clickable(app: &mut App, at: (u16, u16)) -> bool {
    target(app, at).is_some()
}

/// Whether a selection covers the click target at `at`, so a press there only clears it.
pub fn inert_at(app: &mut App, at: (u16, u16)) -> bool {
    target(app, at).is_some_and(|hover| selected(app, &hover, at))
}

/// Whether a painted selection touches any cell of `hover`'s rows (anywhere on the target, not only under the pointer) or the pointer cell; a text input keeps its caret click.
fn selected(app: &App, hover: &Hover, at: (u16, u16)) -> bool {
    let cell = Rect::new(at.0, at.1, 1, 1);
    hover.look != Look::Caret
        && app.view.selection_spans.iter().any(|&(y, x0, x1)| {
            let span = Rect::new(x0, y, x1.saturating_sub(x0) + 1, 1);
            hover
                .rows
                .iter()
                .chain([&cell])
                .any(|row| row.intersects(span))
        })
}

/// What a click at `at` would act on, if anything; a target under a selection takes none.
pub fn at(app: &mut App, at: (u16, u16)) -> Option<Hover> {
    target(app, at).filter(|hover| !selected(app, hover, at))
}

/// What a click at `at` would act on, selection or not.
fn target(app: &mut App, at: (u16, u16)) -> Option<Hover> {
    if mouse::scrollbar_at(app, at) {
        return None;
    }
    let (target, area) = mouse::region_at(app, at)?;
    if let Some(field) = fields::at(app, target, area, at) {
        return Some(field);
    }
    match target {
        MouseTarget::Question => {
            let state = &app.question_app;
            if let Some(tab) = tab(&state.tab_areas, state.current_question_idx, at) {
                return tab;
            }
        }
        MouseTarget::Skills => {
            let state = &app.skills_browser;
            if let Some(tab) = tab(&state.tab_areas, state.tab, at) {
                return tab;
            }
        }
        MouseTarget::LogLevelPicker => {
            let badges = &app.log_level_picker.badges;
            if let Some((badge, _)) = badges.iter().find(|(badge, _)| badge.contains(at.into())) {
                return hover(Look::Button, vec![*badge]);
            }
        }
        MouseTarget::JumpToBottom => return hover(Look::Button, vec![area]),
        MouseTarget::StickyPrompt => return sticky(app, area, at),
        MouseTarget::Transcript | MouseTarget::OnboardingLinks => return transcript(app, at),
        MouseTarget::SessionsPage | MouseTarget::SessionsPreview
            if app.sessions_page.rename.is_some() =>
        {
            return fields::rename(app, at);
        }
        MouseTarget::SessionsPage | MouseTarget::SessionsPreview
            if crate::sessions_page::preview_view::contains(app, at) =>
        {
            return preview(app, at);
        }
        MouseTarget::Composer => return composer(app, at),
        MouseTarget::Rail => return crate::rail::hovered(app).map(|_| hand()),
        MouseTarget::BottomBar => return bottom_bar(app, at),
        MouseTarget::DebugConsole => return debug_console(app, at),
        // The wizard's state lives outside `App`: it publishes its click targets and paints their hover.
        MouseTarget::OnboardingThemeList | MouseTarget::OnboardingInputs => {
            let clicks = &app.view.wizard_clicks;
            if clicks.iter().any(|rect| rect.contains(at.into())) {
                return Some(hand());
            }
            // Any other input card is filled or focused: a click places its caret.
            return (target == MouseTarget::OnboardingInputs).then(|| Hover {
                look: Look::Caret,
                rows: Vec::new(),
            });
        }
        _ => {}
    }
    option(app, target, at)
}

/// The tab under `at`; the open one takes no click.
fn tab<T: PartialEq + Copy>(tabs: &[(T, Rect)], open: T, at: (u16, u16)) -> Option<Option<Hover>> {
    let (tab, area) = tabs.iter().find(|(_, area)| area.contains(at.into()))?;
    Some((*tab != open).then(|| Hover {
        look: Look::Tint,
        rows: vec![*area],
    }))
}

/// Hover tints unselected rows and leaves the keyboard highlight in place.
fn option(app: &mut App, target: MouseTarget, at: (u16, u16)) -> Option<Hover> {
    let list: &dyn OptionView = match target {
        MouseTarget::Approval => &app.approval.list,
        MouseTarget::McpOAuth => &app.mcp_oauth.list,
        MouseTarget::ConnectorAuth => &app.connector_auth.list,
        MouseTarget::OidcMigration => &app.oidc_migration.list,
        _ => mouse::option_list(app, target)?,
    };
    let option = list.index_at(at)?;
    let own = option == list.selected();
    let look = if own { Look::Own } else { Look::Tint };
    hover(look, list.rows_of(option))
}

/// The pinned prompt scrolls to its prompt, and its steer row to the steer; its last row, the separator, takes no click.
fn sticky(app: &App, area: Rect, at: (u16, u16)) -> Option<Hover> {
    use crate::ui::transcript::sticky::on_separator;
    if on_separator(area, at) {
        return None;
    }
    let steer = app.view.sticky_steer.map(|(_, row)| row);
    let on_steer = steer == Some(at.1);
    let rows = (area.y..area.bottom())
        .filter(|&y| !on_separator(area, (at.0, y)) && (steer == Some(y)) == on_steer)
        .map(|y| Rect {
            y,
            height: 1,
            ..area
        });
    hover(Look::Tint, rows.collect())
}

/// A link paints its own hover; a foldable entry takes the hand alone.
fn transcript(app: &App, at: (u16, u16)) -> Option<Hover> {
    if let Some(link) = app.view.link_hitmap.iter().find(|link| link.contains(at)) {
        let rows = link
            .rows()
            .iter()
            .map(|&(y, x, width)| Rect::new(x, y, width, 1))
            .collect();
        return hover(Look::Own, rows);
    }
    if let Some(rail) = side_rail(&app.view.outline_hitmap, at) {
        return Some(rail);
    }
    // The banner puppy replays its round on a click, a hidden easter egg: no hover hints it.
    if (app.view.banner_puppy_area).is_some_and(|puppy| puppy.contains(at.into())) {
        return None;
    }
    if !app.view.selection_region.contains(at) {
        return None;
    }
    // The child view swaps its transcript in only at render time; the hit test follows the viewed child.
    let (transcript, _) = crate::subagents::active_transcript(app);
    folds(
        &app.view.outline_hitmap,
        &app.view.entry_hitmap,
        transcript,
        app.subagents.active_expanded(&app.view),
        at,
    )
}

/// A `/btw` thread's rail: every row of it, on every entry of the thread.
fn side_rail(outlines: &[crate::ui::transcript::Outline], at: (u16, u16)) -> Option<Hover> {
    let key = &outlines.iter().find(|outline| outline.contains(at))?.key;
    crate::side_question::row_thread(key)?;
    let rows = outlines
        .iter()
        .filter(|outline| outline.key == *key)
        .flat_map(|outline| {
            let x = outline.columns.start;
            outline.rows.clone().map(move |y| Rect::new(x, y, 1, 1))
        });
    hover(Look::Rail, rows.collect())
}

/// The sessions preview: a link, or a foldable entry.
fn preview(app: &App, at: (u16, u16)) -> Option<Hover> {
    use crate::sessions_page::preview_view;
    if preview_view::link_at(app, at).is_some() {
        return Some(hand());
    }
    let view = &app.sessions_page.preview.view;
    folds(
        &view.outlines,
        &view.entries,
        preview_view::shown(app)?,
        &view.expanded,
        at,
    )
}

/// A foldable entry of the conversation (a tool call, thinking, a `Worked for` group) takes the hand but no tint, so the text being read stays calm.
fn folds(
    outlines: &[crate::ui::transcript::Outline],
    entries: &[(u16, u16, Option<u16>, String)],
    transcript: &crate::transcript::Transcript,
    expanded: &std::collections::HashSet<String>,
    at: (u16, u16),
) -> Option<Hover> {
    crate::ui::transcript::fold_target_at(outlines, entries, at)
        .is_some_and(|target| transcript.can_toggle(target.key, expanded))
        .then(hand)
}

/// The composer's search chip, which paints its own hover.
fn composer(app: &App, at: (u16, u16)) -> Option<Hover> {
    crate::ui::composer_title::search_at(app, at).then(hand)
}

/// The footer's sessions and copy-path buttons, and its context gauge, which paints its own hover.
fn bottom_bar(app: &App, at: (u16, u16)) -> Option<Hover> {
    use crate::rail::nav::{self, Chrome};
    use crate::ui::bottom_bar::{BarLinkAction, link_at, tokens_at};
    if let Some(link) = link_at(app, at) {
        // Navigation focus already paints the cwd text as a button; a second paint would undo it, so only the copy icon takes one.
        let focused = nav::focused(app) == Some(Chrome::Cwd);
        if focused && matches!(link.action, BarLinkAction::CopyPath(_)) {
            let painted = app.view.footer_cwd_area;
            let x = painted.right().max(link.area.x);
            let rest = Rect {
                x,
                width: link.area.right().saturating_sub(x),
                ..link.area
            };
            if rest.is_empty() {
                return Some(hand());
            }
            return hover(Look::Button, vec![rest]);
        }
        return hover(Look::Button, vec![link.area]);
    }
    tokens_at(app, at).then(hand)
}

/// Every row of the log line a click copies.
fn debug_console(app: &App, at: (u16, u16)) -> Option<Hover> {
    let console = &app.debug_console;
    if !console.body_area.contains(at.into()) {
        return None;
    }
    let index = crate::debug_console::entry_at(console, at.1)?;
    let rows = (console.hitmap.iter())
        .filter(|(_, _, entry)| *entry == index)
        .map(|&(y, bottom, _)| Rect {
            y,
            height: bottom - y,
            ..console.body_area
        });
    hover(Look::Tint, rows.collect())
}
