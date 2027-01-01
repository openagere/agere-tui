//! The untrusted-config warning names each ignored folder once, across launches.

use agere_tui::startup::banners::untrusted_warning;
use serde_json::json;

#[path = "common/env.rs"]
mod env;

/// Each test owns this process's AGERE_HOME; the lock keeps threaded runs apart.
static CACHE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Runs `check` against a fresh `cache.toml` under a temporary AGERE_HOME.
fn with_isolated_cache(name: &str, check: impl FnOnce()) {
    let _lock = CACHE_LOCK.lock().unwrap_or_else(|err| err.into_inner());
    let home = std::env::temp_dir().join(format!(
        "agere-tui-untrusted-ack-{}-{name}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    crate::env::set_var("AGERE_HOME", &home);
    check();
    let _ = std::fs::remove_dir_all(&home);
}

fn untrusted(dirs: &[&str]) -> Option<String> {
    untrusted_warning(&json!({"dirs": dirs, "settingsPath": "/home/.agere/trusted_folders.toml"}))
}

#[test]
fn an_acknowledged_folder_is_not_warned_about_on_the_next_launch() {
    with_isolated_cache("suppressed", || {
        assert!(untrusted(&["/proj/.agere"]).is_some_and(|text| text.contains("/proj/.agere")));
        assert_eq!(untrusted(&["/proj/.agere"]), None);
    });
}

#[test]
fn a_newly_untrusted_folder_brings_the_warning_back() {
    with_isolated_cache("new-folder", || {
        assert!(untrusted(&["/proj/.agere"]).is_some());
        let warning = untrusted(&["/proj/.agere", "/proj/.agents"]).expect("a new folder warns");
        assert!(warning.contains("/proj/.agents"));
        assert!(warning.contains("/proj/.agere"));
        assert_eq!(untrusted(&["/proj/.agere", "/proj/.agents"]), None);
    });
}

#[test]
fn acknowledging_another_project_keeps_the_first_project_silent() {
    with_isolated_cache("other-project", || {
        assert!(untrusted(&["/proj/.agere"]).is_some());
        assert!(untrusted(&["/other/.agere"]).is_some_and(|text| !text.contains("/proj/.agere")));
        assert_eq!(untrusted(&["/proj/.agere"]), None);
        assert_eq!(untrusted(&["/other/.agere"]), None);
    });
}
