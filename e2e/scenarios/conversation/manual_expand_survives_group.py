"""Expanding a finished lone command keeps it open when a later command forms a group."""

from __future__ import annotations

from e2e.app_server.events import (
    assistant_msg,
    bash,
    turn_completed,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import Timeline, advance

# Turn start, its queue drain, the prompt, then the first command.
_FIRST = 4

timeline: Timeline = [
    "check\r",
    turn_started(),
    user_msg("check"),
    bash("cargo fmt", "one log"),
    bash("cargo check", "two log"),
    assistant_msg("Done."),
    turn_completed(),
    {"release": _FIRST},
    advance(200),
    # Click the resting lone command row (screen row 11) to expand it manually.
    "\x1b[<0;6;11M\x1b[<0;6;11m",
    {"release": 1},
    {"release": 2},
]

screen_contains = ("cargo fmt", "one log")
screen_excludes = ("⏵ Ran 2 shell commands",)
