"""An earlier streaming task keeps the live preview when a later task starts emitting output."""

from __future__ import annotations

from e2e.app_server.events import (
    bash_output_chunk,
    bash_started,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import Timeline, advance

timeline: Timeline = [
    "parallel\r",
    turn_started(),
    user_msg("parallel"),
    bash_started("job-0", "job-0"),
    bash_started("job-1", "job-1"),
    bash_output_chunk("job-0", "alpha progress\n"),
    advance(100),
    bash_output_chunk("job-1", "beta progress\n"),
    advance(100),
]

screen_contains = ("job-0", "job-1", "alpha progress")
screen_excludes = ("beta progress",)
