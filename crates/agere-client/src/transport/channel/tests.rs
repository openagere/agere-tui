//! Unit tests for `InProcTransport`, `Endpoint`, and `LocalConnectTransport`.

use super::*;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;

#[test]
fn endpoint_rejects_non_loopback_plaintext_tcp() {
    let err = Endpoint::parse("tcp://192.168.1.10:9000").unwrap_err();
    assert!(matches!(err, TransportError::InvalidEndpoint(_)));
}

#[test]
fn endpoint_parses_loopback_and_inproc() {
    assert!(matches!(
        Endpoint::parse("tcp://127.0.0.1:4321").unwrap(),
        Endpoint::TcpLoopback(_)
    ));
    assert_eq!(Endpoint::parse("inproc:").unwrap(), Endpoint::InProc);
}

#[tokio::test]
async fn inproc_transport_round_trips_messages() {
    let (mut client, mut agent) = InProcTransport::pair();
    client
        .send_line(r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#.into())
        .await
        .unwrap();
    let req = agent.recv_line().await.unwrap().unwrap();
    assert!(req.contains("initialize"));

    agent
        .send_line(r#"{"jsonrpc":"2.0","id":1,"result":{"ok":true}}"#.into())
        .await
        .unwrap();
    let resp = client.recv_line().await.unwrap().unwrap();
    assert!(resp.contains("true"));
}

#[tokio::test]
async fn local_connect_transport_round_trips_over_loopback_tcp() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    let server = crate::work::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let (read_half, mut write_half) = stream.into_split();
        let mut reader = BufReader::new(read_half);
        let mut line = String::new();
        reader.read_line(&mut line).await.unwrap();
        assert_eq!(line.trim(), r#"{"atpHello":1}"#);
        write_half
            .write_all(b"{\"atpHello\":1,\"ok\":true}\n")
            .await
            .unwrap();
        write_half.flush().await.unwrap();
    });

    let endpoint = Endpoint::parse(&format!("tcp://{addr}")).unwrap();
    let mut transport = LocalConnectTransport::connect(&endpoint).await.unwrap();
    transport
        .send_line(r#"{"atpHello":1}"#.into())
        .await
        .unwrap();
    let reply = transport.recv_line().await.unwrap().unwrap();
    assert_eq!(reply, r#"{"atpHello":1,"ok":true}"#);
    server.await.unwrap();
}

#[tokio::test]
async fn client_from_inproc_transport_round_trips_request_and_notification() {
    let (client_side, mut agent_side) = InProcTransport::pair();
    let (client, mut notifs, _crash) = crate::server::Client::from_transport(Box::new(client_side));

    let agent = crate::work::spawn(async move {
        let req = agent_side.recv_line().await.unwrap().unwrap();
        let val: serde_json::Value = serde_json::from_str(&req).unwrap();
        assert_eq!(val["method"], "initialize");
        let id = &val["id"];
        agent_side
            .send_line(
                serde_json::json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": { "serverInfo": { "version": "1.0.0" } }
                })
                .to_string(),
            )
            .await
            .unwrap();
        agent_side
            .send_line(
                serde_json::json!({
                    "jsonrpc": "2.0",
                    "method": "turn/completed",
                    "params": { "ok": true }
                })
                .to_string(),
            )
            .await
            .unwrap();
    });

    let res = client
        .request("initialize", serde_json::json!({}))
        .await
        .unwrap();
    assert_eq!(res["serverInfo"]["version"], "1.0.0");

    let notif = notifs.recv().await.unwrap();
    assert_eq!(notif.method, "turn/completed");
    assert_eq!(notif.params["ok"], true);
    agent.await.unwrap();
}
