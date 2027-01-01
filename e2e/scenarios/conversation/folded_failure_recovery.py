"""Six failures then two successes: the folded header counts every call and keeps the failure tally."""

from __future__ import annotations

from e2e.app_server.events import (
    assistant_msg,
    bash,
    bash_completed,
    bash_failed,
    bash_started,
    turn_completed,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import Timeline, advance, take_snapshot

# Released through the running `cargo check`: turn start, its queue drain, the prompt, six failures, the start.
_RUNNING = 10

timeline: Timeline = [
    "reproduce\r",
    turn_started(),
    user_msg("reproduce"),
    *[bash_failed(f"step {n}", "boom") for n in range(1, 7)],
    bash_started("cargo check", "check"),
    bash_completed("check", "cargo check", "ok"),
    bash("cargo fmt", "ok"),
    assistant_msg("Recovered."),
    turn_completed(),
    {"release": _RUNNING},
    take_snapshot("running"),
    {"release": 4},
    advance(3200),
]

screen_contains = ("Ran 8 shell commands · 6 failed",)
screen_excludes = ("step 1", "step 6", "cargo check", "cargo fmt")
