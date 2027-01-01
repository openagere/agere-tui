"""Adding the first tool preserves a manually closed reasoning group."""

from e2e.app_server.events import bash_started, reasoning, runtime_updated, turn_started, user_msg
from e2e.app_server.scenario import Timeline

show = runtime_updated()
show["params"]["runtime"]["config"]["showThinkingNodes"] = True
timeline: Timeline = [
    "inspect\r", turn_started(), user_msg("inspect"), show,
    reasoning("first trace"), reasoning("second trace"), bash_started("cargo build", "build"),
    {"release": 6},
    "\x0f", "\x1b[<0;1;11M\x1b[<0;1;11m",
    {"release": 1},
]
screen_contains = ("cargo build", "Thought · 1 running")
screen_excludes = ("first trace", "second trace")
