"""A manually opened group member survives its live hold and closes on request."""

from e2e.app_server.events import (
    bash_completed,
    bash_output_chunk,
    bash_started,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import Timeline, advance, take_snapshot

timeline: Timeline = [
    "run\r",
    turn_started(),
    user_msg("run"),
    bash_started("alpha", "a"),
    bash_started("beta", "b"),
    bash_output_chunk("b", "beta progress\n"),
    bash_completed("b", "beta", "beta done"),
    {"release": 6},
    advance(100),
    "\x1b[<0;5;12M\x1b[<0;5;12m",
    {"release": 1},
    advance(2200),
    take_snapshot("held"),
    "\x1b[<0;5;14M\x1b[<0;5;14m",
]

screen_contains = ("alpha", "1 running")
screen_excludes = ("beta done", "Ran beta")
