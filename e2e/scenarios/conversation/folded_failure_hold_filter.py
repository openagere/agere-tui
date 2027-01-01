"""Failures-only hides the held success through expiry."""

from __future__ import annotations

from e2e.app_server.events import assistant_msg, bash, bash_failed, turn_completed, turn_started, user_msg
from e2e.app_server.scenario import Timeline, advance, take_snapshot

timeline: Timeline = [
    "filter\r",
    turn_started(),
    user_msg("filter"),
    bash_failed("cargo test", "assertion failed"),
    bash("cargo check", "build ok"),
    assistant_msg("Done."),
    turn_completed(),
    advance(500),
    take_snapshot("resting"),
    "\x1b[<0;28;11M\x1b[<0;28;11m",
    take_snapshot("filtered"),
    advance(1800),
]

screen_contains = ("cargo test",)
screen_excludes = ("cargo check", "build ok")
