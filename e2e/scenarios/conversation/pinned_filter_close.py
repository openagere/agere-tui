"""Closing the filter clears a pinned preview across an invisible notice."""

from e2e.app_server.events import (
    bash_failed,
    bash_completed,
    bash_output_chunk,
    bash_started,
    session_title_updated,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import Timeline, advance, resize

_TOGGLE = "\x1b[<0;28;11M\x1b[<0;28;11m"

timeline: Timeline = [
    resize(24, 80),
    "run\r",
    turn_started(),
    user_msg("run"),
    bash_failed("check", "error"),
    session_title_updated("renamed"),
    bash_started("beta", "b"),
    bash_output_chunk("b", "stream\n"),
    bash_completed("b", "beta", "pinned-body"),
    {"release": 7},
    advance(2200),
    "\x1b[<0;6;13M\x1b[<0;6;13m",
    {"release": 1},
    advance(3200),
    _TOGGLE,
    _TOGGLE,
]

screen_contains = ("⏵ Ran 2 shell commands",)
screen_excludes = ("beta", "pinned-body")
