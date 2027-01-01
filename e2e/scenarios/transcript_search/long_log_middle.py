"""Searching a long excerpt reveals and scrolls to the omitted middle."""

from e2e.app_server.events import assistant_msg, bash, turn_completed, turn_started, user_msg
from e2e.app_server.scenario import Timeline, advance

timeline: Timeline = [
    "log\r",
    turn_started(),
    user_msg("log"),
    bash("cat log", "\n".join(f"row-{i:04d}" for i in range(1000))),
    assistant_msg("Done."),
    turn_completed(),
    advance(3000),
    "\x1b[<0;3;11M\x1b[<0;3;11m",
    "/find row-0500\r",
    "\r",
]

screen_contains = ("row-0499", "row-0500", "row-0501")
screen_excludes = ("… +968 lines",)
