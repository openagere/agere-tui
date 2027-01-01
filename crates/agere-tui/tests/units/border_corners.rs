//! Check the four painted corners of framed popups.

use crate::support::{render, stub};
use agere_tui::app::App;
use agere_tui::rail::{self, Item};
use agere_tui::todo_tracker::{TodoItem, TodoStatus};
use agere_tui::ui::{rail_window, todo};

#[test]
fn rail_window_and_todo_sidebar_have_rounded_corners() {
    let mut app = App::default();
    app.todo_tracker.record(vec![TodoItem {
        id: "1".into(),
        content: "Write a test".into(),
        status: TodoStatus::Pending,
    }]);
    rail::open(&mut app, &stub(), Item::Plan);
    for draw in [rail_window::draw, todo::draw_sidebar] {
        let buffer = render(48, 9, |frame| draw(&mut app, frame, frame.area()));
        let corners = [(0, 0), (47, 0), (0, 8), (47, 8)].map(|at| buffer[at].symbol());
        assert_eq!(corners, ["╭", "╮", "╰", "╯"]);
    }
}
