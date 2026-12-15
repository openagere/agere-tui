use super::*;
use serde_json::json;

#[test]
fn untrusted_warning_names_every_ignored_folder() {
    let dirs = vec![
        "/home/user/repo/.agere".to_owned(),
        "/home/user/other/.agere".to_owned(),
    ];
    let text = warning_text(&dirs, "/home/user/.agere/trusted_folders.toml");
    assert!(text.starts_with("⚠ Untrusted local config folders are being ignored:\n\n"));
    assert!(text.contains("\n\n  • /home/user/repo/.agere\n  • /home/user/other/.agere\n\n"));
    assert!(text.ends_with(
        "If you want them loaded, remove them from \"untrusted\" in /home/user/.agere/trusted_folders.toml, or ask Agere to do it."
    ));
}

#[test]
fn an_empty_dir_list_never_warns() {
    assert_eq!(
        untrusted_warning(&json!({"dirs": [], "settingsPath": "p"})),
        None
    );
}
