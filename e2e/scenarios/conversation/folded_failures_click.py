"""Clicking a folded header's `N failed` tally shows the failed calls alone; the header shows every call."""

from __future__ import annotations

from e2e.app_server.events import (
    assistant_msg,
    bash,
    bash_failed,
    turn_completed,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import Timeline, advance, take_snapshot

timeline: Timeline = [
    "audit\r",
    turn_started(),
    user_msg("audit"),
    bash("git status", "clean"),
    bash_failed("cargo build", "boom"),
    bash("cargo fmt", "ok"),
    bash_failed("cargo test", "bang"),
    assistant_msg("Two failed."),
    turn_completed(),
    advance(3200),
    take_snapshot("folded"),
    # The `2 failed` tally of the folded header, on screen row 11.
    "\x1b[<0;28;11M\x1b[<0;28;11m",
    take_snapshot("failures"),
    # The header itself folds the whole group open, failures fold shut.
    "\x1b[<0;2;11M\x1b[<0;2;11m",
    take_snapshot("all"),
]

screen_contains = ("git status", "cargo build", "cargo fmt", "cargo test", "bang")
screen_excludes = ("⏵ Ran 4 shell commands",)
