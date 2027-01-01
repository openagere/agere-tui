"""Parallel command titles keep the earliest streaming output preview within a strict row budget."""

from e2e.app_server.events import (
    bash_completed, bash_output_chunk, bash_started, turn_started, user_msg,
)
from e2e.app_server.scenario import Timeline, advance, take_snapshot

first = "python --check " + "input.txt " * 20
timeline: Timeline = [
    "parallel checks\r",
    turn_started(),
    user_msg("parallel checks"),
    bash_started(first, "first"),
    bash_output_chunk("first", "first output"),
    bash_started("cargo test", "second"),
    bash_output_chunk("second", "second output"),
    bash_started("git status", "last"),
    bash_output_chunk("last", "latest output"),
    bash_completed("last", "git status", stdout="done"),
    *[bash_started(f"worker {i}", f"worker-{i}") for i in range(8)],
    bash_output_chunk("worker-7", "last worker output"),
    {"release": 9},
    advance(200),
    take_snapshot("latest"),
    "\x1b[<0;8;11M\x1b[<0;8;11m",
    # Expanding the first log frees the automatic preview for the second.
    take_snapshot("manual"),
    "\x1b[<0;8;11M\x1b[<0;8;11m",
    {"release": 1},
    take_snapshot("promoted"),
    {"release": 9},
    advance(200),
    take_snapshot("all"),
]
screen_contains = ("Ran 1 shell command", "cargo test", "first output", "worker 7", "+2 more running")
screen_excludes = ("second output", "latest output", "last worker output", "worker 6")
