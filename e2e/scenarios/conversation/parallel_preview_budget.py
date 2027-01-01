"""Twelve parallel commands share a bounded live block: the one with output keeps its place, the rest fold behind `+N more`."""

from __future__ import annotations

from e2e.app_server.events import (
    assistant_msg,
    bash_completed,
    bash_output_chunk,
    bash_started,
    turn_completed,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import Timeline, advance, resize, take_snapshot

_JOBS = [bash_started(f"job-{n}", f"job-{n}") for n in range(12)]

# Turn start, its queue drain, the prompt, then the twelve starts.
_STARTED = 15

timeline: Timeline = [
    resize(24, 80),
    "run jobs\r",
    turn_started(),
    user_msg("run jobs"),
    *_JOBS,
    bash_output_chunk("job-7", "worker seven: 52/100\n"),
    *[bash_completed(f"job-{n}", f"job-{n}") for n in range(12)],
    assistant_msg("Done."),
    turn_completed(),
    {"release": _STARTED - 11},
    take_snapshot("one"),
    {"release": 1},
    take_snapshot("two"),
    {"release": 4},
    take_snapshot("six"),
    {"release": 6},
    take_snapshot("silent"),
    {"release": 1},
    advance(100),
    take_snapshot("output"),
    resize(18, 72),
    take_snapshot("narrow"),
    resize(24, 80),
    # The `+N more` row, on screen row 16, folds the group open.
    "\x1b[<0;4;16M\x1b[<0;4;16m",
    take_snapshot("expanded"),
    {"release": 12},
    advance(2500),
    take_snapshot("finished"),
    {"release": 2},
]

screen_contains = ("Done.", "job-11")
screen_excludes = ("more running",)
