"""An in-flight tool older than the latest history page finishes in place."""

from copy import deepcopy

from e2e.app_server.events import bash, bash_started, child_entry, child_history_state
from e2e.app_server.scenario import Timeline, advance
from scenarios.conversation._acp import ACP_RUNNING, CHILD_SESSION_ID, OPEN_ACP, START

child = CHILD_SESSION_ID
older = child_entry(bash_started("older job", "older")["params"]["entry"], child)
done = child_entry(bash("older job", "done")["params"]["entry"], child)
done["id"] = older["id"]
tail = [child_entry(bash(f"echo {n}", "ok")["params"]["entry"], child) for n in range(19)]
tail[0]["id"] = "tail-start"
tail.append(child_entry(bash_started("last job", "last")["params"]["entry"], child))
handshake = {
    f"session/read#{child}": child_history_state(child, tail),
    f"session/history/list#{child}": [
        {"items": [row], "nextCursor": None} for row in (older, done)
    ],
}
request_methods = frozenset({"session/read", "session/history/list"})
progress = deepcopy(ACP_RUNNING)
progress["params"]["childSession"]["progress"] = {"runningTools": 1}
timeline: Timeline = [
    *START[:-1], progress, {"release": 6}, *OPEN_ACP[len(START):],
    advance(500), {"release": 1}, advance(3000),
]
screen_contains = ("Running command", "last job")
screen_excludes = ("Running 2 tools",)
