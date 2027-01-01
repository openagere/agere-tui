"""Enter on the overflow row opens only that group without expanding unrelated history."""

from e2e.app_server.events import bash, bash_started, read_file, turn_started, user_msg
from e2e.app_server.scenario import Timeline, advance, resize

timeline: Timeline = [
    resize(24, 80),
    "run\r",
    turn_started(),
    user_msg("run"),
    bash("previous", "prior log"),
    read_file("src.rs", "content", 1),
    *[bash_started(f"job-{i}", f"j{i}") for i in range(8)],
    advance(1000),
    "\x18",
    "\r",
]

screen_contains = ("Running 8 commands", "job-7")
screen_excludes = ("more running", "prior log")
