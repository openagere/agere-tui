//! Popup boxes use ratatui's rounded corners (`BorderType::Rounded`).

use std::fs;
use std::path::Path;

#[test]
fn popup_boxes_use_rounded_corners() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for rel in [
        "ui/rail_window.rs",
        "ui/popup_box.rs",
        "ui/todo.rs",
        "ui/completion_popup.rs",
        "ui/code_preview.rs",
        "ui/config.rs",
        "ui/config_edit/control.rs",
        "ui/voice_app.rs",
        "ui/branch_app.rs",
        "ui/provider_key.rs",
        "ui/proxy_setup.rs",
        "ui/trust_folders.rs",
    ] {
        let text = fs::read_to_string(src.join(rel)).unwrap();
        assert!(
            text.contains("BorderType::Rounded"),
            "{rel} should draw rounded corners"
        );
    }
}
