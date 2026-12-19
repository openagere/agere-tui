"""Bound running output and keep the last result and first error lines above the queue."""

from e2e.app_server.events import (
    bash,
    bash_failed,
    bash_output_chunk,
    bash_started,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import Timeline, take_snapshot

timeline: Timeline = [
    "run checks\r",
    turn_started(),
    user_msg("run checks"),
    bash_started("watch", "watch"),
    bash_output_chunk("watch", "old line\nfirst update\n10%\r90%\n"),
    bash("compile", "hidden output\nbuild complete\n\n"),
    bash_failed("test", "bad input\nat line 42\nstack trace"),
    "next task\r",
    take_snapshot("queued"),
    "\x0f",
    take_snapshot("expanded"),
    "\x0f",
    take_snapshot(),
]

screen_contains = ("1 failed", "first update", "90%", "build complete", "bad input", "at line 42", "next task")
screen_excludes = ("old line", "10%", "hidden output", "stack trace")
