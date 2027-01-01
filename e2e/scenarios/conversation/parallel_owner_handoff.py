"""A stale stream yields to a fresh one without reclaiming the slot when it wakes up."""

from e2e.app_server.events import bash_output_chunk, bash_started, turn_started, user_msg
from e2e.app_server.scenario import Timeline, advance

timeline: Timeline = [
    "run\r",
    turn_started(),
    user_msg("run"),
    bash_started("alpha", "a"),
    bash_started("beta", "b"),
    bash_output_chunk("a", "initial\n"),
    bash_output_chunk("b", "current progress\n"),
    bash_output_chunk("a", "resumed\n"),
    {"release": 6},
    advance(10500),
    {"release": 1},
    advance(100),
    {"release": 1},
    advance(100),
]

screen_contains = ("alpha", "beta", "current progress")
screen_excludes = ("resumed",)
