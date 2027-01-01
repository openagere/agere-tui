"""A later completion takes the preview even when its call started first."""

from __future__ import annotations

from e2e.app_server.events import (
    assistant_msg,
    bash_completed,
    bash_failed,
    bash_started,
    turn_completed,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import Timeline, advance, take_snapshot

timeline: Timeline = [
    "verify\r",
    turn_started(),
    user_msg("verify"),
    bash_started("cargo check", "first"),
    bash_failed("cargo test", "stale failure"),
    bash_completed("first", "cargo check", "check finished"),
    assistant_msg("Done."),
    turn_completed(),
    {"release": 5},
    advance(100),
    take_snapshot("running"),
    {"release": 3},
    advance(300),
]

screen_contains = ("Ran 2 shell commands · 1 failed", "cargo check", "check finished")
screen_excludes = ("cargo test", "stale failure")
