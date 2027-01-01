"""A command the server settled without a result reads as no result, not as a success."""

from __future__ import annotations

from e2e.app_server.events import (
    _updated,
    assistant_msg,
    bash_started,
    turn_completed,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import Timeline, advance

timeline: Timeline = [
    "settle\r",
    turn_started(),
    user_msg("settle"),
    bash_started("cargo build", "build"),
    _updated("build", [{"op": "replace", "path": "/generationStatus", "value": "completed"}]),
    assistant_msg("Moved on."),
    turn_completed(),
    advance(3200),
]

screen_contains = ("No result", "cargo build")
screen_excludes = ("Running",)
