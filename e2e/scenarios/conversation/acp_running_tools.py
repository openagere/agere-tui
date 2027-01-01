"""The ACP loading line counts parallel tools from the active child turn."""

from e2e.app_server.events import bash_started, child_entry, child_history_state
from e2e.app_server.scenario import Timeline
from scenarios.conversation._acp import CHILD_SESSION_ID, OPEN_ACP

calls = [
    child_entry(bash_started(f"job {n}", str(n))["params"]["entry"], CHILD_SESSION_ID)
    for n in (1, 2)
]
handshake = {f"session/read#{CHILD_SESSION_ID}": child_history_state(CHILD_SESSION_ID, calls)}
request_methods = frozenset({"session/read"})
timeline: Timeline = OPEN_ACP
screen_contains = ("Viewing Agy", "Running 2 tools", "job 1", "job 2")
