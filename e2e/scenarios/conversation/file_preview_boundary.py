"""Exactly 36 rows stay visible until the deadline."""

from e2e.app_server.events import read_file, turn_started, user_msg
from e2e.app_server.scenario import Timeline, advance, resize

timeline: Timeline = [
    resize(65, 100),
    "read file\r",
    turn_started(),
    user_msg("read file"),
    read_file("limit.txt", "\n".join(f"row-{i}" for i in range(36)), 36),
    advance(2400),
]

screen_contains = ("row-0", "row-35")
screen_excludes = ("lines omitted",)
