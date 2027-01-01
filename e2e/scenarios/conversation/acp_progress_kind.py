"""A change of tool kind wins over a stale command even when the count stays at one."""

from copy import deepcopy

from e2e.app_server.events import bash_started, child_entry, child_history_state
from e2e.app_server.scenario import Timeline
from scenarios.conversation._acp import ACP_RUNNING, CHILD_SESSION_ID, OPEN_ACP, START

old = child_entry(bash_started("git log", "old")["params"]["entry"], CHILD_SESSION_ID)
handshake = {f"session/read#{CHILD_SESSION_ID}": child_history_state(CHILD_SESSION_ID, [old])}
request_methods = {"session/read"}
progress = deepcopy(ACP_RUNNING)
progress["params"]["childSession"]["progress"] = {
    "runningTools": 1,
    "tools": [
        {"number": 1, "kind": "execute", "status": "completed"},
        {"number": 2, "kind": "read", "status": "in_progress"},
    ],
}
timeline: Timeline = [*START[:-1], progress, {"release": 6}, *OPEN_ACP[len(START):], {"release": 1}]
screen_contains = ("Viewing Agy", "Reading file")
screen_excludes = ("Running command",)
