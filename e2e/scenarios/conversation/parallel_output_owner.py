"""A silent second shell command leaves the first command's output preview visible."""

from __future__ import annotations

from e2e.app_server.events import (
    bash_output_chunk,
    bash_started,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import Timeline, advance

timeline: Timeline = [
    "run jobs\r",
    turn_started(),
    user_msg("run jobs"),
    bash_started("job-0", "job-0"),
    bash_output_chunk("job-0", "worker zero: 52/100\n"),
    bash_started("job-1", "job-1"),
    advance(200),
]

screen_contains = ("job-0", "worker zero: 52/100", "job-1")
