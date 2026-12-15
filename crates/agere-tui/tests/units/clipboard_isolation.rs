//! The units binary must never reach the host clipboard.

#[test]
fn units_binary_uses_the_null_clipboard_sink() {
    assert!(agere_tui::clipboard::installed_sink().is_some());
    assert!(!agere_tui::clipboard::copy_to_clipboard(
        "clipboard isolation guard"
    ));
}
