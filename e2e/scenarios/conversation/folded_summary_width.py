"""The folded header keeps its counts and failure tally as the terminal narrows, dropping the nouns first."""

from __future__ import annotations

from e2e.app_server.events import (
    assistant_msg,
    bash,
    bash_failed,
    turn_completed,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import Timeline, advance, resize, take_snapshot

timeline: Timeline = [
    "many\r",
    turn_started(),
    user_msg("many"),
    *[bash_failed(f"fail {n}", "x") for n in range(6)],
    *[bash(f"ok {n}", "y") for n in range(12)],
    assistant_msg("Done."),
    turn_completed(),
    advance(3200),
    resize(24, 40),
    take_snapshot("wide"),
    resize(24, 20),
]

screen_contains = ("Ran 18 · 6 failed",)
screen_excludes = ("Ran 18 commands",)
