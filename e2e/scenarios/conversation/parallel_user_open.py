"""A manually opened live log stays readable when other jobs start emitting output."""

from e2e.app_server.events import bash_output_chunk, bash_started, turn_started, user_msg
from e2e.app_server.scenario import Timeline, advance, resize

timeline: Timeline = [
    resize(24, 80),
    "run\r",
    turn_started(),
    user_msg("run"),
    *[bash_started(f"job-{i}", f"j{i}") for i in range(7)],
    bash_output_chunk("j4", "first\nsecond\nthird\nfourth\n"),
    *[bash_output_chunk(f"j{i}", f"output-{i}\n") for i in range(4)],
    {"release": 11},
    advance(100),
    "\x1b[<0;3;14M\x1b[<0;3;14m",
    {"release": 4},
    advance(100),
    "\x1b[F",
]

screen_contains = ("job-4", "first", "fourth", "output-0", "+2 more running")
