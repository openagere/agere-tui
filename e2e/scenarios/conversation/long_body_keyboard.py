"""Ctrl+O exposes the middle of long shell logs without a mouse."""

from __future__ import annotations

from e2e.app_server.events import (
    assistant_msg,
    bash,
    turn_completed,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import Timeline, advance, resize

_OUTPUT = "\n".join(f"line {n:03d}" for n in range(100))

timeline: Timeline = [
    "long\r",
    turn_started(),
    user_msg("long"),
    bash("cat log", _OUTPUT),
    assistant_msg("Done."),
    turn_completed(),
    advance(3200),
    resize(120, 90),
    "\x0f",
]

screen_contains = ("line 000", "line 052", "line 099")
screen_excludes = ("… +68 lines",)
