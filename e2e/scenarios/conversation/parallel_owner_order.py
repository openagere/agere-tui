"""The first job to emit keeps its output slot while the oldest running job remains visible."""

from e2e.app_server.events import bash_output_chunk, bash_started, turn_started, user_msg
from e2e.app_server.scenario import Timeline, advance, resize

timeline: Timeline = [
    resize(24, 80),
    "run\r",
    turn_started(),
    user_msg("run"),
    *[bash_started(f"job-{i}", f"j{i}") for i in range(12)],
    bash_output_chunk("j9", "nine progress\n"),
    *[bash_output_chunk(f"j{i}", f"other-{i}\n") for i in (5, 6, 7, 8)],
    {"release": 16},
    advance(100),
    {"release": 4},
    advance(100),
]

screen_contains = ("job-0", "job-9", "nine progress", "+8 more running")
screen_excludes = ("other-",)
