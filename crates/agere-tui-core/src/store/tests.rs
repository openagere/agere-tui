//! Unit tests for pure `Store`, declarative primitives, and `reduce`.

use agere_protocol::{
    Branding, Capabilities, CatalogDescriptor, CatalogItem, CommandDescriptor, FormField,
    FormSchema, SharingMode, SharingRole,
};

use super::*;

#[test]
fn capability_gating_controls_visible_commands() {
    let mut store = Store::default();
    let hidden: Vec<_> = store
        .commands
        .visible(&store.capabilities)
        .into_iter()
        .map(|c| c.name.as_str())
        .collect();
    assert!(!hidden.contains(&"/resume"));
    assert!(!hidden.contains(&"/takeover"));

    reduce(
        &mut store,
        Action::Initialized {
            branding: Branding::default(),
            capabilities: Capabilities {
                session: true,
                sharing: true,
                ..Default::default()
            },
            sharing_mode: SharingMode::Remote,
            sharing_role: SharingRole::Observer,
        },
    );
    reduce(
        &mut store,
        Action::SetServerCommands(vec![CommandDescriptor {
            name: "/deploy".into(),
            description: "Deploy".into(),
            ..Default::default()
        }]),
    );
    let visible: Vec<_> = store
        .commands
        .visible(&store.capabilities)
        .into_iter()
        .map(|c| c.name.as_str())
        .collect();
    assert!(visible.contains(&"/resume"));
    assert!(visible.contains(&"/takeover"));
    assert!(visible.contains(&"/deploy"));
}

#[test]
fn catalog_search_and_navigation_work_purely() {
    let mut store = Store::default();
    reduce(
        &mut store,
        Action::OpenCatalog {
            descriptor: CatalogDescriptor {
                id: "tools".into(),
                title: "Tools".into(),
                searchable: true,
                ..Default::default()
            },
            items: vec![
                CatalogItem {
                    id: "alpha".into(),
                    title: "Alpha Server".into(),
                    ..Default::default()
                },
                CatalogItem {
                    id: "beta".into(),
                    title: "Beta Plugin".into(),
                    ..Default::default()
                },
            ],
        },
    );
    reduce(&mut store, Action::CatalogSearch("beta".into()));
    let cat = store.catalog.as_ref().unwrap();
    assert_eq!(cat.selected_item().unwrap().id, "beta");
    reduce(&mut store, Action::CloseCatalog);
    assert!(store.catalog.is_none());
}

#[test]
fn form_validation_and_submit_emit_effect() {
    let mut store = Store::default();
    reduce(
        &mut store,
        Action::OpenForm(FormSchema {
            title: Some("Auth".into()),
            fields: vec![FormField {
                name: "token".into(),
                label: "API Token".into(),
                required: true,
                secret: true,
                ..Default::default()
            }],
            ..Default::default()
        }),
    );

    assert!(reduce(&mut store, Action::FormSubmit).is_empty());
    assert!(store.form.as_ref().unwrap().error.is_some());

    reduce(&mut store, Action::FormInput("secret-123".into()));
    let effects = reduce(&mut store, Action::FormSubmit);
    assert_eq!(effects.len(), 1);
    assert!(matches!(effects[0], Effect::SubmitForm(_)));
    assert!(store.form.is_none());
}

#[test]
fn sharing_seq_gap_and_not_holder_transitions() {
    let mut store = Store::default();
    assert!(reduce(&mut store, Action::SeqReceived(1)).is_empty());
    assert!(reduce(&mut store, Action::SeqReceived(2)).is_empty());
    assert_eq!(
        reduce(&mut store, Action::SeqReceived(5)),
        vec![Effect::RequestResync]
    );

    reduce(
        &mut store,
        Action::ForbiddenNotHolder {
            holder: Some("alice".into()),
        },
    );
    assert!(store.sharing.is_read_only());
    assert_eq!(
        reduce(&mut store, Action::AttemptWrite),
        vec![Effect::NotifyBlockedReadOnly]
    );

    reduce(&mut store, Action::TakeoverGranted);
    assert!(store.sharing.can_write());
    assert!(reduce(&mut store, Action::AttemptWrite).is_empty());
}
