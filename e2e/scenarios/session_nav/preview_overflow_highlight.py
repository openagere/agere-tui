"""The last preview excludes the overflow row and remains navigable in the open group."""

from e2e.app_server.events import bash, bash_started, turn_started, user_msg
from e2e.app_server.scenario import Timeline, advance, resize, take_snapshot

timeline: Timeline = [
    resize(24, 80),
    "run\r",
    turn_started(),
    user_msg("run"),
    bash("earlier", "text"),
    *[bash_started(f"job-{i}", f"j{i}") for i in range(8)],
    advance(1300),
    "\x18",
    take_snapshot("last_preview"),
    "\x1b",
    "\x1b[<0;3;18M\x1b[<0;3;18m",
    "\x18",
    "k",
    "k",
    "k",
    take_snapshot("same_job"),
]

screen_contains = ("job-7",)
screen_excludes = ("more running",)
