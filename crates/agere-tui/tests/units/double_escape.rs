//! A second Escape within `DOUBLE_ESC_DELAY` clears the input or enters rewind mode.

use std::time::Duration;

use agere_tui::rewind::{DOUBLE_ESC_DELAY, is_double_escape};

#[test]
fn an_unhurried_second_escape_still_counts() {
    let first = agere_tui::clock::now();
    assert!(is_double_escape(
        Some(first),
        first + Duration::from_millis(350)
    ));
    assert!(is_double_escape(
        Some(first),
        first + (DOUBLE_ESC_DELAY - Duration::from_millis(1))
    ));
}

#[test]
fn a_second_escape_past_the_window_rearms() {
    let first = agere_tui::clock::now();
    assert!(!is_double_escape(Some(first), first + DOUBLE_ESC_DELAY));
    assert!(!is_double_escape(
        Some(first),
        first + Duration::from_secs(1)
    ));
}

#[test]
fn a_lone_escape_is_never_doubled() {
    assert!(!is_double_escape(None, agere_tui::clock::now()));
}
