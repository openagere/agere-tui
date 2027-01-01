"""A finished command rests briefly and a failed one longer before the group folds."""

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

# Turn start, its queue drain, the prompt, then the first command.
_FIRST = 4

timeline: Timeline = [
    "hold\r",
    turn_started(),
    user_msg("hold"),
    bash("cargo fmt", "ok"),
    bash_failed("cargo test", "boom"),
    assistant_msg("Done."),
    turn_completed(),
    {"release": _FIRST},
    advance(1500),
    take_snapshot("success-resting"),
    advance(1000),
    take_snapshot("success-folded"),
    {"release": 1},
    advance(4500),
    take_snapshot("failure-resting"),
    advance(1000),
    take_snapshot("failure-folded"),
    {"release": 2},
]

screen_contains = ("Ran 2 shell commands · 1 failed",)
screen_excludes = ("cargo fmt", "cargo test")
