from __future__ import annotations

from copy import deepcopy

from e2e.app_server.scenario import Timeline, take_snapshot
from scenarios.conversation._acp import ACP_RUNNING, OPEN_ACP, START, handshake

__all__ = ["handshake"]
request_methods = frozenset({"session/read"})
screen_contains = ("Viewing Agy", "Running 1 tool", "AGY (plan) [running]", "Esc back")
screen_excludes = ("Plan 1/3", "Plan 2/3", "1 running", "1 failed")

first = deepcopy(ACP_RUNNING)
first["params"]["childSession"]["progress"] = {
    "completedSteps": 1, "totalSteps": 3, "runningTools": 2, "failedTools": 0,
}
second = deepcopy(ACP_RUNNING)
second["params"]["childSession"]["progress"] = {
    "completedSteps": 2, "totalSteps": 3, "runningTools": 1, "failedTools": 1,
}
timeline: Timeline = [
    *START[:-2], first, second, START[-2], {"release_after": 8},
    *OPEN_ACP[len(START):], take_snapshot("progress"),
]
