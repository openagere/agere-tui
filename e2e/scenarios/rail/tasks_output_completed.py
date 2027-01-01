"""The open output keeps the server's final status after the task leaves the running list."""

from __future__ import annotations

from e2e.app_server.events import live_snapshot
from e2e.app_server.scenario import Timeline
from scenarios.rail._fixtures import CTRL_X, DOWN, TASKS, handshake

__all__ = ["handshake"]

_final = live_snapshot()
_final["params"]["state"]["backgroundProcesses"] = [
    {"processId": "process-1", "command": TASKS[1], "status": "completed"}
]
on_request = {"session/backgroundProcess/output": [_final]}
timeline: Timeline = [CTRL_X, "b", DOWN, "\r", "s"]

screen_contains = (f"✓ {TASKS[1]} completed", "indexed 36 PDFs", "Esc close")
screen_excludes = ("s stop", "1 task", "2 tasks")
request_methods = ("session/backgroundProcess/output", "session/backgroundProcess/stop")
