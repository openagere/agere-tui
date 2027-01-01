//! The status rail on the loading row: loops, subagents, background tasks, PRs, goal and plan, keyboard-reachable.

use std::sync::Arc;

use crate::app::App;
use crate::focus::Focus;
use crate::server::Client;

mod focus;
mod keys;
pub mod nav;
mod used;
mod window;

pub use focus::{back, enter, leave, over_answer, picker_over_answer};
pub use keys::{direction, handle_key, is_toggle_key, nav_key};
pub use used::{hint_hidden, load_use, save_use};
pub use window::{
    Scroll, close_window, closes_window, enter_from_box, handle_window_key, leave_box,
    picker_leaves_box, scroll, scroll_by, scroll_to, switch,
};

/// One rail item, in the order it is painted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Loops,
    Agents,
    Acp,
    Tasks,
    Prs,
    Goal,
    Plan,
    Search,
}

impl Item {
    /// The letter that jumps to the item while the rail has focus.
    pub fn letter(self) -> char {
        match self {
            Item::Loops => 'o',
            Item::Agents => 's',
            Item::Acp => 'a',
            Item::Goal => 'g',
            Item::Plan => 't',
            Item::Tasks => 'b',
            Item::Prs => 'p',
            Item::Search => '/',
        }
    }
}

/// Rail focus and the item hit map of the latest frame.
#[derive(Default)]
pub struct Rail {
    /// Whether the rail owns the keyboard; panels it opens stack above it.
    pub focused: bool,
    /// The highlighted item while focused.
    pub selected: Option<Item>,
    /// The composer or footer target navigation mode is on instead of a chip.
    pub chrome: Option<nav::Chrome>,
    /// Over an open window, Ctrl+X gives the rail the keyboard with its jump letters until the next key; the bare rail always shows them.
    pub letters: bool,
    /// Where the last letter jumped from, to return to once what it opened closes.
    pub back: Option<nav::Back>,
    /// Entered from an approval or question box: the rail and what it opens rank above the box until the next one opens; left stale, it only ranks the box below surfaces the box's keys cannot open.
    pub above_answer: bool,
    /// Whether the last frame led the rail with its `Ctrl+X to navigate` hint.
    pub hint_painted: bool,
    /// Painted items as `(item, x, width)` inside `area`, for mouse routing.
    pub hits: Vec<(Item, u16, u16)>,
    /// Items the latest frame had no room for; the keyboard skips them too.
    pub hidden: Vec<Item>,
    pub area: ratatui::layout::Rect,
    /// The open window of the tasks, PR, goal or plan item; the subagent list has its own focus.
    pub window: Option<Item>,
    /// Where the goal or plan text starts; the frame resolves it, wrap width known.
    pub scroll: Scroll,
    /// The row the last frame started at, and the largest it allowed.
    pub scroll_top: usize,
    pub scroll_max: usize,
    /// Rows the last frame showed, a PageUp/PageDown step.
    pub scroll_page: usize,
    /// Ctrl+F: windows grow to the terminal's height, until toggled back.
    pub expanded: bool,
    /// Unix seconds of the last Ctrl+X or chip click, and the one the cache holds.
    pub used_at: Option<i64>,
    pub saved_at: Option<i64>,
    /// Width of the loading row that placed the last hit map.
    pub row_width: u16,
    /// High-water content rows kept while a non-search rail window stays open.
    pub locked_rows: u16,
}

/// Whether the pointer currently rests anywhere on the painted rail row.
pub fn pointer_on_rail(app: &App) -> bool {
    app.view.mouse_position.is_some_and(|(col, row)| {
        !app.rail.area.is_empty()
            && row == app.rail.area.y
            && col >= app.rail.area.x
            && col < app.rail.area.right()
    })
}

/// Whether windows take the terminal's height; a child view keeps the transcript it shows.
pub fn expanded(app: &App) -> bool {
    app.rail.expanded && app.subagents.viewed_subagent_id.is_none()
}

/// The open tasks, PR, goal or plan window, while its item is still on the rail; a task's output stays after its task ended.
pub fn window(app: &App) -> Option<Item> {
    let output = app.tasks_panel.shown().is_some();
    app.rail.window.filter(|item| match item {
        // Search has no chip on the rail; its window stays while search is available.
        Item::Search => search_shown(app),
        Item::Tasks => output || items(app).contains(item),
        _ => items(app).contains(item),
    })
}

/// Close a window whose item left the rail, so it never comes back with the item; an emptied rail hands the keyboard back.
pub fn prune(app: &mut App) {
    if app.rail.window.is_some() && window(app).is_none() {
        app.rail.window = None;
    }
    if window(app).is_none()
        && !app.subagents.list.focused
        && app.subagents.viewed_subagent_id.is_none()
    {
        app.rail.locked_rows = 0;
    }
    let elsewhere =
        app.rail.chrome.is_some() || app.session_nav.cursor.is_some() || nav::returning(app);
    if app.rail.focused && items(app).is_empty() && !elsewhere {
        leave(app);
    }
}

/// Subagent counts the rail shows: `(running, listed)`, waiting ones included in `listed`.
pub fn agent_counts(app: &App) -> (usize, usize) {
    child_counts(app, false)
}

/// ACP child counts the rail shows: `(running, listed)`, waiting ones included in `listed`.
pub fn acp_counts(app: &App) -> (usize, usize) {
    child_counts(app, true)
}

fn child_counts(app: &App, acp: bool) -> (usize, usize) {
    let agents = &app.subagents;
    let mut running = 0;
    let mut listed = 0;
    for child in agents.visible_children(acp) {
        listed += 1;
        running += usize::from(app.backend_alive() && agents.running(child));
    }
    (running, listed)
}

/// The items the rail paints now, left to right: loops first, todo list last among status chips. Search has no rail chip; it sits on the composer's top border.
pub fn items(app: &App) -> Vec<Item> {
    let show_children = app.subagents.status_list_enabled
        && app.subagents.list.shown
        && app.subagents.viewed_subagent_id.is_none()
        && !app.subagents.list.rows.is_empty();
    let agents = show_children && app.subagents.visible_children(false).next().is_some();
    let acp = show_children && app.subagents.acp_children().next().is_some();
    [
        (!app.session.loops.is_empty(), Item::Loops),
        (agents, Item::Agents),
        (acp, Item::Acp),
        (!app.session.background_tasks.is_empty(), Item::Tasks),
        (
            app.artifacts_modal.enabled && !app.session.artifacts.is_empty(),
            Item::Prs,
        ),
        (
            crate::ui::goal_row::height(app) == 0 && app.goal.goal.is_some(),
            Item::Goal,
        ),
        (!app.todo_tracker.todos().is_empty(), Item::Plan),
    ]
    .into_iter()
    .filter_map(|(shown, item)| shown.then_some(item))
    .collect()
}

/// Whether search is available: its chip sits on the composer's top border, and Ctrl+/ or the `/` jump opens it.
/// It stays on from a fresh session's first frame, so the border never changes shape when the first message lands;
/// an empty transcript just reports no matches. A subagent's child view has no search.
pub fn search_shown(app: &App) -> bool {
    app.subagents.viewed_subagent_id.is_none()
}

/// Whether the rail currently shows any status item.
pub fn has_status_items(app: &App) -> bool {
    !items(app).is_empty()
}

/// The loop list with its chip on the rail: one of the rail's windows, not the add form.
pub fn loop_list(app: &App) -> bool {
    app.focus() == Focus::Loops && app.loops.form.is_none() && loops_open(app)
}

/// The loop manager is open with its chip on the rail.
fn loops_open(app: &App) -> bool {
    app.loops.open && items(app).contains(&Item::Loops)
}

/// The items on the rail minus those the latest frame had no room for.
pub(crate) fn painted(app: &App) -> Vec<Item> {
    let mut items = items(app);
    items.retain(|item| !app.rail.hidden.contains(item));
    items
}

/// The highlighted item, falling back to the first painted one when it left the rail.
pub fn selected(app: &App) -> Option<Item> {
    let items = painted(app);
    app.rail
        .selected
        .filter(|item| items.contains(item))
        .or_else(|| items.first().copied())
}

/// Open what an item stands for; the rail keeps focus underneath, so closing it comes back here.
pub fn open(app: &mut App, client: &Arc<Client>, item: Item) {
    let kept_rows = app.rail.locked_rows;
    crate::completion_manager::dismiss(app);
    app.rail.selected = Some(item);
    app.rail.chrome = None;
    crate::session_nav::leave(app);
    app.rail.letters = false;
    crate::selection::clear_region(app, crate::selection::RegionId::RailWindow);
    app.selection.chain = Default::default();
    if app.subagents.viewed_subagent_id.is_some() && item != Item::Agents && item != Item::Acp {
        crate::subagents::show_main_chat(app, true);
    } else if app.subagents.list.focused && app.subagents.viewed_subagent_id.is_none() {
        crate::subagents::leave_list(app);
    }
    if app.rail.window == Some(Item::Search) && item != Item::Search {
        crate::transcript_search::restore_snapshot(app);
    }
    app.rail.window = None;
    app.tasks_panel.close_output();
    if item != Item::Loops {
        crate::loops::close(app);
    }
    app.rail.locked_rows = if item == Item::Search { 0 } else { kept_rows };
    match item {
        Item::Loops if app.loops.open => {}
        Item::Loops => crate::loops::open(app),
        Item::Agents => {
            _ = crate::subagents::focus_first(app);
        }
        Item::Acp => {
            _ = crate::subagents::focus_acp(app);
        }
        Item::Tasks => {
            app.tasks_panel.list.reset();
            app.rail.window = Some(item);
        }
        Item::Prs => crate::artifacts_modal::open(app, client),
        Item::Goal => window::show_text(app, item, Scroll::Row(0)),
        Item::Plan => window::show_text(app, item, Scroll::Current),
        Item::Search => crate::transcript_search::open(app),
    }
}

/// The openable item painted at `(column, row)` in the latest frame, including 1-cell flanking blanks.
pub fn item_at(app: &App, column: u16, row: u16) -> Option<Item> {
    if row != app.rail.area.y || column < app.rail.area.x || column >= app.rail.area.right() {
        return None;
    }
    app.rail
        .hits
        .iter()
        .find(|(_, x, width)| (*x..x + width).contains(&column))
        .or_else(|| {
            app.rail
                .hits
                .iter()
                .find(|(_, x, width)| (x.saturating_sub(1)..x + width + 1).contains(&column))
        })
        .map(|(item, _, _)| *item)
}

/// The openable item under the mouse, tinted like a hovered button.
pub fn hovered(app: &App) -> Option<Item> {
    let (column, row) = app.view.mouse_position?;
    item_at(app, column, row)
}

/// A click on a painted item opens it, or closes its open window; either way the keyboard goes back to the prompt.
pub fn click(app: &mut App, client: &Arc<Client>, column: u16, row: u16) {
    if let Some(item) = item_at(app, column, row) {
        leave(app);
        used::mark_used(app);
        // A second click on the open window's chip closes it.
        if open_item(app) == Some(item) && window::close(app, item) {
            return;
        }
        open_recorded(app, client, item, "rail");
    }
}

/// `open`, recording `/pr` and `/loop` when their window was not already open: a click is `rail`, a key in Ctrl+X navigation mode `navigation`, as for `/model`; from the bare navigation mode, closing it comes back where the cursor was.
pub(crate) fn open_recorded(app: &mut App, client: &Arc<Client>, item: Item, entry_point: &str) {
    let was_open = open_item(app) == Some(item);
    let here = (app.rail.focused && !window_open(app)).then(|| nav::here(app));
    open(app, client, item);
    if let Some(here) = here {
        app.rail.back = here;
    }
    if was_open {
        return;
    }
    match item {
        Item::Prs => crate::telemetry::slash_command_clicked(app, "/pr", entry_point),
        Item::Loops => crate::telemetry::slash_command_clicked(app, "/loop", entry_point),
        Item::Search => crate::telemetry::slash_command_clicked(app, "/find", entry_point),
        _ => {}
    }
}

/// Whether an item's window is open: the loop manager, the subagent list or a child view counts too.
pub fn window_open(app: &App) -> bool {
    open_item(app).is_some()
}

/// The item whose window is open: the loop manager, the tasks, PR, goal or plan window, or the subagent list and child view.
pub fn open_item(app: &App) -> Option<Item> {
    let is_acp =
        app.subagents.viewing_acp() || (app.subagents.list.focused && app.subagents.list_acp);
    let list = app.subagents.list.focused || app.subagents.viewed_subagent_id.is_some();
    let loops = loops_open(app).then_some(Item::Loops);
    loops
        .or_else(|| window(app))
        .or_else(|| list.then_some(if is_acp { Item::Acp } else { Item::Agents }))
}
