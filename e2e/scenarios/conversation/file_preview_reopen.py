"""An explicit expansion stays open past the preview deadline."""

from e2e.app_server.events import read_file, turn_started, user_msg
from e2e.app_server.scenario import Timeline, advance, resize

timeline: Timeline = [
    "read file\r",
    turn_started(),
    user_msg("read file"),
    read_file("large.txt", "\n".join(f"visible-row-{i}" for i in range(37)), 37),
    resize(65, 100),
    advance(2500),
    "\x0f",
    advance(2600),
]

screen_contains = ("visible-row-0", "visible-row-36")
screen_excludes = ("lines omitted",)
