"""A pinned command can still close after a failed result replaces its stream."""

from e2e.app_server.events import (
    bash,
    bash_completed,
    bash_failed,
    bash_output_chunk,
    bash_started,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import Timeline, advance, resize

_done = bash_completed("b", "beta")
_done["params"]["patch"][0]["value"] = bash_failed("beta", "broken")["params"]["entry"]["state"]

timeline: Timeline = [
    resize(24, 80),
    "run\r",
    turn_started(),
    user_msg("run"),
    bash("alpha", "ok"),
    bash_started("beta", "b"),
    bash_output_chunk("b", "text\n"),
    _done,
    {"release": 6},
    advance(2200),
    "\x1b[<0;6;13M\x1b[<0;6;13m",
    {"release": 1},
    advance(5500),
    "\x1b[<0;6;12M\x1b[<0;6;12m",
    "\x1b[<0;28;11M\x1b[<0;28;11m",
    "\x1b[<0;28;11M\x1b[<0;28;11m",
]

screen_contains = ("⏵ Ran 2 shell commands",)
screen_excludes = ("beta",)
