//! The credentials manifest: what parses, what is ignored, and how the
//! startup probe follows it.

use agere_tui::credentials::key_present_with;
use agere_tui::credentials::manifest::{self, Manifest};

use crate::setup_probe::locked_and_keyring_disabled;

#[test]
fn a_full_manifest_parses() {
    let parsed = manifest::parse(
        r#"
version = 1
provider = "ark"
api_key_env_var = "ARK_API_KEY"
keyring_services = ["com.openagere.app"]
"#,
    );
    assert_eq!(
        parsed,
        Some(Manifest {
            provider: Some("ark".into()),
            api_key_env_var: "ARK_API_KEY".into(),
            keyring_services: Some(vec!["com.openagere.app".into()]),
        })
    );
}

#[test]
fn optional_fields_may_be_omitted_and_an_empty_variable_needs_no_key() {
    let parsed = manifest::parse("version = 1\napi_key_env_var = \"\"\n").unwrap();
    assert!(parsed.needs_no_key());
    assert_eq!(parsed.provider, None);
    assert_eq!(parsed.keyring_services, None);
}

#[test]
fn unusable_manifests_read_as_absent() {
    for text in [
        "",
        "not toml at all [",
        "api_key_env_var = \"ARK_API_KEY\"\n",
        "version = 2\napi_key_env_var = \"ARK_API_KEY\"\n",
        "version = \"1\"\napi_key_env_var = \"ARK_API_KEY\"\n",
        "version = 1\n",
        "version = 1\napi_key_env_var = 3\n",
        "version = 1\napi_key_env_var = \"K\"\nkeyring_services = \"com.openagere.app\"\n",
        "version = 1\napi_key_env_var = \"K\"\nkeyring_services = [1]\n",
    ] {
        assert_eq!(manifest::parse(text), None, "should be ignored: {text:?}");
    }
}

#[test]
fn a_missing_or_oversized_file_reads_as_absent() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(manifest::FILE_NAME);
    assert_eq!(manifest::load_from(&path), None);
    let padding = "#".repeat(70 * 1024);
    std::fs::write(
        &path,
        format!("version = 1\napi_key_env_var = \"K\"\n{padding}\n"),
    )
    .unwrap();
    assert_eq!(manifest::load_from(&path), None);
    std::fs::write(&path, "version = 1\napi_key_env_var = \"K\"\n").unwrap();
    assert_eq!(manifest::load_from(&path).unwrap().api_key_env_var, "K");
}

fn naming(env_var: &str) -> Manifest {
    Manifest {
        api_key_env_var: env_var.into(),
        ..Manifest::default()
    }
}

#[test]
fn the_manifest_variable_decides_over_the_default_key() {
    let _guard = locked_and_keyring_disabled();
    crate::env::remove_var("AGERE_ACTIVE_MODEL");
    crate::env::remove_var("PROBE_MANIFEST_KEY");
    // Its own key is missing: onboarding, though DEEPSEEK_API_KEY is set.
    crate::env::set_var("DEEPSEEK_API_KEY", "sk-unrelated");
    assert!(!key_present_with(Some(&naming("PROBE_MANIFEST_KEY"))));
    crate::env::remove_var("DEEPSEEK_API_KEY");
    // An empty value reads as absent.
    crate::env::set_var("PROBE_MANIFEST_KEY", "");
    assert!(!key_present_with(Some(&naming("PROBE_MANIFEST_KEY"))));
    // Its own key is set: the chat, though DEEPSEEK_API_KEY is absent.
    crate::env::set_var("PROBE_MANIFEST_KEY", "sk-provider");
    assert!(key_present_with(Some(&naming("PROBE_MANIFEST_KEY"))));
    crate::env::remove_var("PROBE_MANIFEST_KEY");
    // A provider that needs no key.
    assert!(key_present_with(Some(&naming(""))));
}

#[test]
fn no_manifest_falls_back_to_the_default_key() {
    let _guard = locked_and_keyring_disabled();
    crate::env::remove_var("AGERE_ACTIVE_MODEL");
    crate::env::remove_var("DEEPSEEK_API_KEY");
    assert!(!key_present_with(None));
    crate::env::set_var("DEEPSEEK_API_KEY", "sk-default");
    assert!(key_present_with(None));
    crate::env::remove_var("DEEPSEEK_API_KEY");
}

#[test]
fn the_probe_reads_the_manifest_under_the_home_directory() {
    let _guard = locked_and_keyring_disabled();
    crate::env::remove_var("AGERE_ACTIVE_MODEL");
    crate::env::remove_var("DEEPSEEK_API_KEY");
    let home = tempfile::tempdir().unwrap();
    let previous = std::env::var_os("AGERE_HOME");
    crate::env::set_var("AGERE_HOME", home.path());
    std::fs::write(
        home.path().join(manifest::FILE_NAME),
        "version = 1\napi_key_env_var = \"\"\n",
    )
    .unwrap();
    assert!(agere_tui::credentials::default_key_present());
    std::fs::remove_file(home.path().join(manifest::FILE_NAME)).unwrap();
    assert!(!agere_tui::credentials::default_key_present());
    if let Some(previous) = previous {
        crate::env::set_var("AGERE_HOME", previous);
    }
}
