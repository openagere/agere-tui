//! A run stopped before its session opens ends at once, without the stop grace.
#![allow(clippy::disallowed_methods)] // Tests drive tasks directly; replay acks never run here.

use std::io::BufRead;
use std::sync::Arc;
use std::time::{Duration, Instant};

use agere_tui::headless::drive;
use agere_tui::headless_run::StopRequests;
use agere_tui::run_export::{RunLimits, RunOutcome};
use agere_tui::server::Connect;
use common::self_exec::{headless_options, self_launch};

#[path = "common/mod.rs"]
mod common;

#[test]
#[ignore]
fn fake_server_never_answers() {
    for line in std::io::stdin().lock().lines() {
        if line.is_err() {
            break;
        }
    }
}

#[tokio::test]
async fn a_stop_before_initialize_is_answered_ends_the_run_within_a_second() {
    let stop = Arc::new(StopRequests::new(RunLimits::default()));
    let stopping = stop.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(200)).await;
        stopping.request(RunOutcome::Terminated);
    });
    let started = Instant::now();
    let report = drive(
        &headless_options(),
        None,
        Connect::Spawn(self_launch("fake_server_never_answers")),
        &stop,
    )
    .await;

    assert!(
        started.elapsed() < Duration::from_secs(1),
        "{:?}",
        started.elapsed()
    );
    assert_eq!(report.result.outcome, RunOutcome::Terminated);
    assert!(report.result.stop_reason.is_none());
    assert!(report.result.session_id.is_none());
}
