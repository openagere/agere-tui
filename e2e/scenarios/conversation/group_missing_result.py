"""A missing result stays separate from a successful command in the folded group."""

from __future__ import annotations

from e2e.app_server.events import (
    _updated,
    assistant_msg,
    bash,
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
    bash("cargo fmt", "ok"),
    bash_started("cargo build", "build"),
    _updated("build", [{"op": "replace", "path": "/generationStatus", "value": "completed"}]),
    assistant_msg("Moved on."),
    turn_completed(),
    advance(3200),
]

screen_contains = ("Ran 1 shell command, 1 no result",)
screen_excludes = ("Running", "Ran 2", "cargo build")
