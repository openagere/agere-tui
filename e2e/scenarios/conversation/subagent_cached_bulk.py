"""Ctrl+O on Main updates a previously visited child even if its history is unchanged."""

from e2e.app_server.events import bash, child_entry, child_history_state
from e2e.app_server.scenario import Timeline, advance
from scenarios.conversation._subagent_view import ESCAPE, OPEN_VIEW

child = "child-session"
calls = [
    child_entry(bash(f"echo {n}", f"result {n}")["params"]["entry"], child)
    for n in (1, 2)
]
handshake = {f"session/read#{child}": child_history_state(child, calls)}
request_methods = frozenset({"session/read"})
timeline: Timeline = [*OPEN_VIEW, advance(2500), ESCAPE, "\x0f", *OPEN_VIEW[-5:]]
screen_contains = ("Viewing Explore 1", "result 1", "result 2")
