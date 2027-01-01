"""A folded tool group keeps its counts after a later command succeeds; the failed name stays behind the count."""

from __future__ import annotations

from e2e.app_server.events import (
    assistant_msg,
    bash,
    bash_failed,
    turn_completed,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import Timeline, advance

timeline: Timeline = [
    "check auth\r",
    turn_started(),
    user_msg("check auth"),
    bash_failed("cargo test -p auth", "assertion failed"),
    bash("cargo fmt", "ok"),
    assistant_msg("One test failed."),
    turn_completed(),
    advance(3200),
]

screen_contains = ("Ran 2 shell commands · 1 failed",)
screen_excludes = ("cargo fmt", "cargo test")
