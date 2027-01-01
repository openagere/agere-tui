"""A command with no result body keeps its name and has no inert disclosure."""

from __future__ import annotations

from e2e.app_server.events import assistant_msg, bash, turn_completed, turn_started, user_msg
from e2e.app_server.scenario import Timeline, advance

_EMPTY = bash("cargo fmt")
_EMPTY["params"]["entry"]["state"]["output"] = None

timeline: Timeline = [
    "format\r",
    turn_started(),
    user_msg("format"),
    _EMPTY,
    assistant_msg("Done."),
    turn_completed(),
    advance(3200),
]

screen_contains = ("Ran cargo fmt",)
screen_excludes = ("⏵ Ran 1 shell command",)
