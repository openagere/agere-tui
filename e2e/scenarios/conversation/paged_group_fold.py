"""Paging an earlier command into a manually closed group keeps it closed."""

from e2e.app_server.events import bash, live_snapshot, session_title_updated, turn_started, user_msg
from e2e.app_server.scenario import Timeline, advance

calls = [bash(name, f"output of {name}", entry_id=name) for name in ("second", "third")]
page = live_snapshot(session_title_updated("run"), *calls)
page["params"]["state"]["historyBeforeCursor"] = "second"
handshake = {"session/history/list": {"items": [bash("first", "old output")["params"]["entry"]], "nextCursor": None}}
request_methods = {"session/history/list"}
timeline: Timeline = [
    "run\r", turn_started(), user_msg("run"), *calls, page, {"release": 5}, advance(3000),
    "\x0f", "\x1b[<0;1;11M\x1b[<0;1;11m", {"release": 1}, "\x1b[H",
]
screen_contains = ("3 shell commands",)
screen_excludes = ("output of second", "output of third", "old output")
