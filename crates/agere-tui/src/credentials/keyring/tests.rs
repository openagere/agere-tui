//! API key lookup order without touching the operating system keyring.

use super::{DEFAULT_KEYRING_SERVICES, lookup_api_key};

#[test]
fn default_lookup_only_uses_the_openagere_service() {
    let mut asked = Vec::new();
    let current = lookup_api_key(DEFAULT_KEYRING_SERVICES, |service| {
        asked.push(service.to_owned());
        Some("current".into())
    });
    assert_eq!(current.as_deref(), Some("current"));
    assert_eq!(asked, ["com.openagere.app"]);
    assert_eq!(lookup_api_key(DEFAULT_KEYRING_SERVICES, |_| None), None);
}

#[test]
fn manifest_services_are_read_in_their_order() {
    let services = ["first.example".to_owned(), "second.example".to_owned()];
    let mut asked = Vec::new();
    let found = lookup_api_key(&services, |service| {
        asked.push(service.to_owned());
        (service == "second.example").then(|| "key".into())
    });
    assert_eq!(found.as_deref(), Some("key"));
    assert_eq!(asked, ["first.example", "second.example"]);
    assert_eq!(
        lookup_api_key::<String>(&[], |_| Some("never".into())),
        None
    );
}
