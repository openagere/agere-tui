"""Closing a group hides full custom tool output and subsequent streamed chunks."""

from e2e.app_server.events import bash_output_chunk, bash_started, turn_started, user_msg
from e2e.app_server.scenario import Timeline

calls = [bash_started(name, name) for name in ("inspect", "verify")]
for call in calls:
    entry = call["params"]["entry"]
    entry["detail"].update(kind="tool", toolName="custom")
    entry["state"]["outputText"] = "private body\n" * 5

timeline: Timeline = [
    "check\r", turn_started(), user_msg("check"), *calls,
    bash_output_chunk("verify", "streamed body\n" * 5),
    {"release": 5}, "\x0f", "\x1b[<0;1;11M\x1b[<0;1;11m", {"release": 1},
]
screen_contains = ("Calling 2 tools", "inspect", "verify")
screen_excludes = ("private body", "streamed body")
