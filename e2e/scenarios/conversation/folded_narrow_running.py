"""A 20-column folded header keeps counts, failures, and running status using short glyphs."""

from __future__ import annotations

from e2e.app_server.events import (
    bash_failed,
    bash_started,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import Timeline, resize

timeline: Timeline = [
    "check\r",
    turn_started(),
    user_msg("check"),
    bash_failed("cargo test", "boom"),
    bash_started("cargo build", "cargo build"),
    resize(24, 20),
]

screen_contains = ("1✗", "1●")
