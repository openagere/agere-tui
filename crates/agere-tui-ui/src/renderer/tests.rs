//! Unit tests for `Renderer` over `Store` using `ratatui::backend::TestBackend`.

use agere_protocol::{
    CatalogDescriptor, CatalogItem, FormField, FormSchema, SharingMode, SharingRole,
};
use agere_tui_core::geom::Point;
use agere_tui_core::{Action, Store, reduce};
use ratatui::Terminal;
use ratatui::backend::TestBackend;

use super::Renderer;

fn buffer_text(terminal: &Terminal<TestBackend>) -> String {
    let buf = terminal.backend().buffer();
    let mut out = String::new();
    for y in 0..buf.area.height {
        for x in 0..buf.area.width {
            out.push_str(buf[(x, y)].symbol());
        }
        out.push('\n');
    }
    out
}

#[test]
fn renders_observer_banner_and_catalog_overlay_with_hitmap() {
    let mut store = Store::default();
    reduce(
        &mut store,
        Action::Initialized {
            branding: Default::default(),
            capabilities: Default::default(),
            sharing_mode: SharingMode::Remote,
            sharing_role: SharingRole::Observer,
        },
    );
    reduce(
        &mut store,
        Action::OpenCatalog {
            descriptor: CatalogDescriptor {
                id: "mcp".into(),
                title: "Integrations".into(),
                searchable: true,
                ..Default::default()
            },
            items: vec![CatalogItem {
                id: "fs".into(),
                title: "Filesystem".into(),
                ..Default::default()
            }],
        },
    );

    let mut terminal = Terminal::new(TestBackend::new(80, 20)).unwrap();
    let mut renderer = Renderer;
    let mut hit_map = Default::default();
    terminal
        .draw(|frame| {
            hit_map = renderer.render(frame, &store);
        })
        .unwrap();

    let screen = buffer_text(&terminal);
    assert!(screen.contains("Observing (read-only"));
    assert!(screen.contains("Integrations"));
    assert!(screen.contains("Filesystem"));
    assert_eq!(hit_map.hit(Point { x: 40, y: 10 }), Some("catalog"));
}

#[test]
fn renders_secret_form_fields_masked() {
    let mut store = Store::default();
    reduce(
        &mut store,
        Action::OpenForm(FormSchema {
            title: Some("Credentials".into()),
            fields: vec![FormField {
                name: "key".into(),
                label: "Token".into(),
                secret: true,
                ..Default::default()
            }],
            ..Default::default()
        }),
    );
    reduce(&mut store, Action::FormInput("super-secret".into()));

    let mut terminal = Terminal::new(TestBackend::new(80, 20)).unwrap();
    let mut renderer = Renderer;
    terminal
        .draw(|frame| {
            let _ = renderer.render(frame, &store);
        })
        .unwrap();

    let screen = buffer_text(&terminal);
    assert!(screen.contains("Credentials"));
    assert!(screen.contains("Token: ***"));
    assert!(!screen.contains("super-secret"));
}
