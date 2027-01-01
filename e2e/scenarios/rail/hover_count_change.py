"""A task count change under a stationary pointer keeps the following goal clickable."""

from __future__ import annotations

from e2e.app_server.events import goal, live_snapshot
from e2e.app_server.scenario import Timeline
from scenarios.rail._fixtures import TASKS, tasks_handshake, used_home

env = {"AGERE_HOME": used_home(1)}
handshake = tasks_handshake(TASKS[:1])
_more = live_snapshot()
_state = _more["params"]["state"]
_state["session"]["goal"] = goal()
_state["backgroundProcesses"] = tasks_handshake(TASKS)["session/start"]["state"]["backgroundProcesses"]

timeline: Timeline = [
    "watch\r",
    _more,
    "\x1b[<35;119;36M",
    {"release": 1},
    "\x1b[<0;119;36M\x1b[<0;119;36m",
]

screen_contains = ("● 2 · ● goal", "Goal active", "Make the parity suite pass")
