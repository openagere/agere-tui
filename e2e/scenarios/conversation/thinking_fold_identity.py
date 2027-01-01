"""Revealing reasoning before a manually closed group keeps the same fold."""

from e2e.app_server.events import bash, reasoning, runtime_updated, turn_started, user_msg
from e2e.app_server.scenario import Timeline, advance

show = runtime_updated()
show["params"]["runtime"]["config"]["showThinkingNodes"] = True
timeline: Timeline = [
    "inspect\r", turn_started(), user_msg("inspect"), reasoning("hidden reasoning"),
    bash("first", "first result"), bash("second", "second result"),
    show, {"release": 6}, advance(3000),
    "\x0f", "\x1b[<0;1;11M\x1b[<0;1;11m", {"release": 1},
]
screen_contains = ("2 shell commands", "thought")
screen_excludes = ("first result", "second result", "hidden reasoning")
