"""The overflow toggle only counts the commands in its own group."""

from __future__ import annotations

from e2e.app_server.events import bash_started, read_file, turn_started, user_msg
from e2e.app_server.scenario import Timeline, resize, take_snapshot

timeline: Timeline = [
    resize(24, 80),
    "jobs\r",
    turn_started(),
    user_msg("jobs"),
    *[bash_started(f"worker-{n}", f"job-{n}") for n in range(8)],
    read_file("src/lib.rs", "   1→pub fn ok() {}", num_lines=1),
    bash_started("cargo check", "check"),
    take_snapshot("separate"),
]

screen_contains = ("+3 more running", "cargo check")
screen_excludes = ("+4 more running",)
