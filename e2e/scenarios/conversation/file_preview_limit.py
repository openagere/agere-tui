"""Hide all 37 rows of a long write during its automatic preview."""

from e2e.app_server.events import turn_started, user_msg, write_file
from e2e.app_server.scenario import Timeline

timeline: Timeline = [
    "write file\r",
    turn_started(),
    user_msg("write file"),
    write_file("large.txt", "\n".join(f"secret-row-{i}" for i in range(37))),
]

screen_contains = ("large.txt", "… 37 lines omitted …")
screen_excludes = ("secret-row-",)
