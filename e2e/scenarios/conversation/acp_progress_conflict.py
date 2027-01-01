"""The latest ACP count takes precedence over a stale page for the same turn."""

from copy import deepcopy

from e2e.app_server.scenario import Timeline
from scenarios.conversation._acp import ACP_RUNNING, OPEN_ACP, START
from scenarios.conversation.acp_running_tools import handshake

__all__ = ["handshake"]
request_methods = frozenset({"session/read"})
progress = deepcopy(ACP_RUNNING)
progress["params"]["childSession"]["progress"] = {"runningTools": 1}
timeline: Timeline = [*START[:-1], progress, {"release": 6}, *OPEN_ACP[len(START):], {"release": 1}]
screen_contains = ("Viewing Agy", "Running 1 tool")
screen_excludes = ("Running 2 tools",)
