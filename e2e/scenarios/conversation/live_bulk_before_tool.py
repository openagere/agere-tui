"""New main-session tools inherit Ctrl+O, including the middle of a long log."""

from e2e.app_server.events import bash, turn_started, user_msg
from e2e.app_server.scenario import Timeline, advance, resize

timeline: Timeline = [
    resize(120, 110),
    "\x0f",
    "run checks\r",
    turn_started(),
    user_msg("run checks"),
    bash("echo start", "first result"),
    bash("cat log", "\n".join(f"row {n:02d}" for n in range(75))),
    advance(3000),
]
screen_contains = ("first result", "row 00", "row 36", "row 74")
screen_excludes = ("+43 lines",)
