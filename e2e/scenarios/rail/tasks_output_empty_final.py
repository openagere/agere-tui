"""A finished background task whose final empty page arrived reads No output."""

from __future__ import annotations

from e2e.app_server.events import live_snapshot
from e2e.app_server.scenario import Timeline
from scenarios.rail._fixtures import CTRL_X, DOWN, TASKS, tasks_handshake

_base = tasks_handshake(TASKS)
_base["session/backgroundProcess/output"] = {
    "availability": "available",
    "processId": "process-1",
    "outputBase64": "",
    "outputStartCursor": 0,
    "nextCursor": 0,
    "bytesAvailable": 0,
    "hasMore": False,
    "truncatedBefore": False,
    "isFinal": True,
}
handshake = _base

_final = live_snapshot()
_final["params"]["state"]["backgroundProcesses"] = [
    {"processId": "process-1", "command": TASKS[1], "status": "completed"}
]
on_request = {"session/backgroundProcess/output": [_final]}
timeline: Timeline = [CTRL_X, "b", DOWN, "\r", "s"]

screen_contains = ("No output",)
screen_excludes = ("No output yet",)
request_methods = ("session/backgroundProcess/output", "session/backgroundProcess/stop")
