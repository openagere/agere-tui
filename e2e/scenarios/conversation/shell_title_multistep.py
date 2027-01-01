"""A command of three or more steps folds to its first step and a step count; two steps stay whole."""

from __future__ import annotations

from e2e.app_server.events import (
    assistant_msg,
    bash,
    turn_completed,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import Timeline, take_snapshot

_TWO = "git rev-parse --short HEAD && git status"
_FOUR = "git rev-parse --short HEAD && git status && git diff && git log"

# Turn start, its queue drain and the prompt precede the first command.
_FIRST = 4

timeline: Timeline = [
    "steps\r",
    turn_started(),
    user_msg("steps"),
    bash(_TWO, "ok"),
    bash(_FOUR, "ok"),
    assistant_msg("Done."),
    turn_completed(),
    {"release": _FIRST},
    take_snapshot("two"),
    {"release": 3},
]

screen_contains = ("git rev-parse --short HEAD … +3 steps",)
screen_excludes = ("git diff", "git log")
