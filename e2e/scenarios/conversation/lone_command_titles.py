"""Each lone settled command keeps its command title in its folded summary."""

from __future__ import annotations

from e2e.app_server.events import (
    assistant_msg,
    bash,
    turn_completed,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import Timeline, advance

timeline: Timeline = [
    "check\r",
    turn_started(),
    user_msg("check"),
    bash("git status", "clean"),
    assistant_msg("Checked status."),
    bash("cargo fmt", "formatted"),
    assistant_msg("Formatted."),
    bash("cargo test", "passed"),
    assistant_msg("Tested."),
    turn_completed(),
    advance(2500),
]

screen_contains = ("Ran git status", "Ran cargo fmt", "Ran cargo test")
screen_excludes = ("Ran 1 shell command",)
