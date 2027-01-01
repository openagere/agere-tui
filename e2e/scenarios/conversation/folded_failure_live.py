"""Filtering a group to failures keeps the running command and its live output visible."""

from __future__ import annotations

from e2e.app_server.events import (
    bash_failed,
    bash_output_chunk,
    bash_started,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import Timeline, advance

timeline: Timeline = [
    "build\r",
    turn_started(),
    user_msg("build"),
    bash_failed("cargo test", "assertion failed"),
    bash_started("cargo build", "cargo build"),
    bash_output_chunk("cargo build", "live data\n"),
    advance(100),
    # Click `1 failed` on the folded header (screen row 11).
    "\x1b[<0;28;11M\x1b[<0;28;11m",
]

screen_contains = ("cargo test", "cargo build", "live data")
screen_excludes = ("Running 1 command, ran 1 command",)
