"""Ctrl+O before the first ACP read also opens the middle of a long command log."""

from e2e.app_server.events import bash, child_entry, child_history_state
from e2e.app_server.scenario import Timeline, advance, resize
from scenarios.conversation._acp import CHILD_SESSION_ID, OPEN_ACP, START

output = "".join(f"row {n:02d}\n" for n in range(75))
call = child_entry(bash("cat log", output)["params"]["entry"], CHILD_SESSION_ID)
call["detail"]["toolName"] = "shell"
call["toolCallId"] = "log"
call["state"].pop("output")
handshake = {f"session/read#{CHILD_SESSION_ID}": child_history_state(CHILD_SESSION_ID, [call])}
request_methods = frozenset({"session/read"})
timeline: Timeline = [*START, resize(120, 110), "\x0f", *OPEN_ACP[len(START):], advance(2500)]
screen_contains = ("Viewing Agy", "row 00", "row 36", "row 74")
screen_excludes = ("+43 lines",)
