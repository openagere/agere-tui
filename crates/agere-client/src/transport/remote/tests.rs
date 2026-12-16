//! Unit tests for remote endpoint validation and `atpHello` v1 handshake.

use agere_protocol::{AtpHelloRequest, AtpHelloResponse, AuthScheme, HelloAuth, HelloIntent};

use super::super::channel::{Endpoint, InProcTransport, Transport, TransportError};
use super::atp_hello_handshake;

#[test]
fn endpoint_validates_remote_schemes() {
    assert_eq!(
        Endpoint::parse("wss://agent.example.com/atp").unwrap(),
        Endpoint::WebSocket("wss://agent.example.com/atp".into())
    );
    assert_eq!(
        Endpoint::parse("ws://127.0.0.1:8080/atp").unwrap(),
        Endpoint::WebSocket("ws://127.0.0.1:8080/atp".into())
    );
    assert!(matches!(
        Endpoint::parse("ws://agent.example.com/atp").unwrap_err(),
        TransportError::InvalidEndpoint(_)
    ));
    assert_eq!(
        Endpoint::parse("tcp+tls://agent.example.com:8443").unwrap(),
        Endpoint::TcpTls("agent.example.com:8443".into())
    );
    assert!(matches!(
        Endpoint::parse("tcp+tls://missing-port").unwrap_err(),
        TransportError::InvalidEndpoint(_)
    ));
}

#[tokio::test]
async fn atp_hello_handshake_handles_accept_and_reject() {
    let (mut client, mut server) = InProcTransport::pair();
    let req = AtpHelloRequest {
        atp_hello: 1,
        agent_id: "my-agent".into(),
        build: "1.0.0".into(),
        intent: HelloIntent::Connect,
        client_pid: Some(42),
        auth: HelloAuth {
            scheme: AuthScheme::Bearer,
            token: Some("tok".into()),
        },
        hold_token: None,
    };

    let srv = crate::work::spawn(async move {
        let line = server.recv_line().await.unwrap().unwrap();
        let got: AtpHelloRequest = serde_json::from_str(&line).unwrap();
        assert_eq!(got.agent_id, "my-agent");
        let resp = AtpHelloResponse {
            atp_hello: 1,
            ok: true,
            channel: Some("c-1".into()),
            protocol_versions: vec![1],
            ..Default::default()
        };
        server
            .send_line(serde_json::to_string(&resp).unwrap())
            .await
            .unwrap();
    });

    let ok = atp_hello_handshake(&mut client, &req).await.unwrap();
    assert_eq!(ok.channel.as_deref(), Some("c-1"));
    srv.await.unwrap();

    let (mut client2, mut server2) = InProcTransport::pair();
    let srv2 = crate::work::spawn(async move {
        let _ = server2.recv_line().await.unwrap().unwrap();
        let resp = AtpHelloResponse {
            atp_hello: 1,
            ok: false,
            error: Some("auth_denied".into()),
            ..Default::default()
        };
        server2
            .send_line(serde_json::to_string(&resp).unwrap())
            .await
            .unwrap();
    });
    let err = atp_hello_handshake(&mut client2, &req).await.unwrap_err();
    assert!(err.to_string().contains("auth_denied"));
    srv2.await.unwrap();
}

#[tokio::test]
async fn connect_with_atp_hello_wires_client_after_handshake() {
    use serde_json::{Value, json};

    let (client_side, mut server) = InProcTransport::pair();
    let srv = crate::work::spawn(async move {
        let hello_line = server.recv_line().await.unwrap().unwrap();
        let hello: AtpHelloRequest = serde_json::from_str(&hello_line).unwrap();
        assert_eq!(hello.auth.scheme, AuthScheme::Bearer);
        assert_eq!(hello.auth.token.as_deref(), Some("secret-tok"));
        let resp = AtpHelloResponse {
            atp_hello: 1,
            ok: true,
            channel: Some("remote-1".into()),
            protocol_versions: vec![1],
            ..Default::default()
        };
        server
            .send_line(serde_json::to_string(&resp).unwrap())
            .await
            .unwrap();

        let rpc_line = server.recv_line().await.unwrap().unwrap();
        let rpc: Value = serde_json::from_str(&rpc_line).unwrap();
        let reply = json!({
            "jsonrpc": "2.0",
            "id": rpc["id"],
            "result": { "serverInfo": { "name": "remote-echo", "version": "1.0" } }
        });
        server.send_line(reply.to_string()).await.unwrap();
    });

    let (client, _notifs, _crash, resp) =
        crate::transport::Client::connect_with_atp_hello(Box::new(client_side), Some("secret-tok"))
            .await
            .unwrap();
    assert_eq!(resp.channel.as_deref(), Some("remote-1"));

    let init = client.request("initialize", json!({})).await.unwrap();
    assert_eq!(init["serverInfo"]["name"], "remote-echo");
    srv.await.unwrap();
}

#[tokio::test]
async fn connect_with_atp_hello_rejects_failed_handshake() {
    let (client_side, mut server) = InProcTransport::pair();
    let srv = crate::work::spawn(async move {
        let _ = server.recv_line().await.unwrap().unwrap();
        let resp = AtpHelloResponse {
            atp_hello: 1,
            ok: false,
            error: Some("invalid_bearer".into()),
            ..Default::default()
        };
        server
            .send_line(serde_json::to_string(&resp).unwrap())
            .await
            .unwrap();
    });

    let err =
        match crate::transport::Client::connect_with_atp_hello(Box::new(client_side), None).await {
            Ok(_) => panic!("expected handshake rejection"),
            Err(err) => err,
        };
    assert!(err.to_string().contains("invalid_bearer"));
    srv.await.unwrap();
}

#[tokio::test]
async fn connect_any_endpoint_rejects_unimplemented_tcp_tls_clearly() {
    let err = match crate::transport::Client::connect_any_endpoint(
        &Endpoint::TcpTls("example.com:443".into()),
        None,
    )
    .await
    {
        Ok(_) => panic!("expected tcp+tls error"),
        Err(err) => err,
    };
    let msg = err.to_string();
    assert!(msg.contains("not implemented"));
    assert!(msg.contains("wss://"));
}
