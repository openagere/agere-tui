"""A search hit in a clipped grouped title is visible after confirming the jump."""

from e2e.app_server.events import bash, assistant_msg, turn_completed, turn_started, user_msg
from e2e.app_server.scenario import Timeline, advance, resize

timeline: Timeline = [
    resize(24, 80),
    "run\r",
    turn_started(),
    user_msg("run"),
    bash("bash -lc 'cd /home/" + "a" * 80 + " && myneedle --run'", "log"),
    bash("true", "other output"),
    assistant_msg("Done."),
    turn_completed(),
    advance(3200),
    "/find myneedle\r",
    "\r",
]

screen_contains = ("myneedle --run",)
screen_excludes = ("other output",)
