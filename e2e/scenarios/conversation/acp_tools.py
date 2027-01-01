"""ACP tool activity updates stay out of the unified child list box."""

from copy import deepcopy

from e2e.app_server.scenario import Timeline, take_snapshot
from scenarios.conversation._acp import ACP_RUNNING, OPEN_ACP, START, handshake

__all__ = ["handshake"]
request_methods = frozenset({"session/read"})
screen_contains = ("Viewing Agy", "Reading file", "AGY (plan) [running]", "Esc back")
screen_excludes = ("#1 Search", "#2 Read", "in progress", "failed")
event = deepcopy(ACP_RUNNING)
event["params"]["childSession"]["progress"] = {
    "runningTools": 1, "failedTools": 1,
    "tools": [{"number": 1, "kind": "search", "status": "failed"},
              {"number": 2, "kind": "read", "status": "in_progress"}],
}
timeline: Timeline = [
    *START[:-2], event, START[-2], {"release_after": 7},
    *OPEN_ACP[len(START):], take_snapshot("tools"),
]
