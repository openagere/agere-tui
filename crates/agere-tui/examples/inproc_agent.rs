//! Minimal example of embedding `agere-client`, `agere-tui-core`, and `agere-tui-ui` in-process.

use agere_protocol::{
    Branding, Capabilities, CatalogDescriptor, CatalogItem, SharingMode, SharingRole,
};
use agere_tui::server::{Client, InProcTransport, Transport};
use agere_tui_core::{reduce, Action, Store};
use agere_tui_ui::Renderer;
use ratatui::backend::TestBackend;
use ratatui::Terminal;
use serde_json::json;

#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<()> {
    let (client_side, mut agent_side) = InProcTransport::pair();
    let (client, mut notifs, _crash) = Client::from_transport(Box::new(client_side));

    let agent = agere_tui::work::spawn(async move {
        if let Ok(Some(line)) = agent_side.recv_line().await {
            let req: serde_json::Value = serde_json::from_str(&line).unwrap();
            let id = req["id"].clone();
            let reply = json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": { "serverInfo": { "name": "embedded-agent", "version": "0.1.0" } }
            });
            agent_side.send_line(reply.to_string()).await.unwrap();
            agent_side
                .send_line(
                    json!({
                        "jsonrpc": "2.0",
                        "method": "turn/completed",
                        "params": { "answer": "hello from inproc agent" }
                    })
                    .to_string(),
                )
                .await
                .unwrap();
        }
    });

    let init = client.request("initialize", json!({})).await?;
    let notif = notifs.recv().await.expect("turn/completed notification");
    agent.await?;

    let mut store = Store::default();
    reduce(
        &mut store,
        Action::Initialized {
            branding: Branding {
                product_name: Some("Embedded Agent".into()),
                accent: Some("#38bdf8".into()),
                ..Default::default()
            },
            capabilities: Capabilities {
                session: true,
                catalogs: true,
                ..Default::default()
            },
            sharing_mode: SharingMode::Private,
            sharing_role: SharingRole::Holder,
        },
    );
    reduce(
        &mut store,
        Action::OpenCatalog {
            descriptor: CatalogDescriptor {
                id: "tools".into(),
                title: "Embedded Tools".into(),
                ..Default::default()
            },
            items: vec![CatalogItem {
                id: "echo".into(),
                title: "Echo Tool".into(),
                ..Default::default()
            }],
        },
    );

    let mut terminal = Terminal::new(TestBackend::new(60, 16))?;
    let mut renderer = Renderer;
    let hit_map = terminal
        .draw(|frame| {
            let map = renderer.render(frame, &store);
            let _ = map;
        })?
        .area;

    println!(
        "inproc_agent ok: server={} notif={} viewport={}x{}",
        init["serverInfo"]["name"], notif.method, hit_map.width, hit_map.height
    );
    Ok(())
}
