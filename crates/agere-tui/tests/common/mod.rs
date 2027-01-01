//! Helpers every test binary shares: self-exec fake servers and history-entry JSON.
#![allow(dead_code)]

pub mod entries;
pub mod self_exec;

pub fn enable_service(client: &agere_tui::server::Client, service: &str) {
    client.set_capabilities(agere_protocol::atp::Capabilities {
        voice: service == "voice",
        optional_services: Some([(service.to_owned(), "ready".to_owned())].into()),
        ..Default::default()
    });
}
