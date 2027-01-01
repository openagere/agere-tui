"""An expanded long result shows its head and tail around a `… +N lines` row, which unfolds every row."""

from __future__ import annotations

from e2e.app_server.events import (
    assistant_msg,
    bash,
    turn_completed,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import Timeline, advance, take_snapshot

_OUTPUT = "\n".join(f"line {n:03d}" for n in range(100))

timeline: Timeline = [
    "long\r",
    turn_started(),
    user_msg("long"),
    bash("cat log", _OUTPUT),
    assistant_msg("Done."),
    turn_completed(),
    advance(3200),
    # The lone call's header, on screen row 11.
    "\x1b[<0;3;11M\x1b[<0;3;11m",
    take_snapshot("excerpt"),
    # The `… +68 lines` row, on screen row 13.
    "\x1b[<0;5;13M\x1b[<0;5;13m",
    take_snapshot("full"),
]

screen_contains = ("line 000", "line 020")
screen_excludes = ("… +68 lines",)
