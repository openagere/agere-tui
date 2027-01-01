"""Exactly 36 rows of a write preview all show; one more hides them behind the omitted line."""

from e2e.app_server.events import turn_started, user_msg, write_file
from e2e.app_server.scenario import Timeline, resize

timeline: Timeline = [
    resize(65, 100),
    "write file\r",
    turn_started(),
    user_msg("write file"),
    write_file("limit.txt", "\n".join(f"row-{i}" for i in range(36))),
]

screen_contains = ("row-0", "row-35")
screen_excludes = ("lines omitted",)
