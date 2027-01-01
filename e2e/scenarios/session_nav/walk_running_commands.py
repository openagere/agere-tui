"""Keyboard navigation visits the first running command when no group header is drawn."""

from __future__ import annotations

from e2e.app_server.events import (
    bash_started,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import Timeline, take_snapshot

_CTRL_X = "\x18"
_UP = "\x1b[A"

timeline: Timeline = [
    "run\r",
    turn_started(),
    user_msg("run"),
    bash_started("cmd-0", "cmd-0"),
    bash_started("cmd-1", "cmd-1"),
    _CTRL_X,
    _UP,
    take_snapshot("first_cmd"),
]

screen_contains = ("cmd-0", "cmd-1", "↑↓←→/hjkl navigate")
