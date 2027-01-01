"""Cancelled and skipped commands are not counted as executed after folding."""

from __future__ import annotations

from e2e.app_server.events import (
    _updated,
    assistant_msg,
    bash,
    bash_started,
    turn_completed,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import Timeline

_cancelled = bash_started("cargo clean", "cancel-me")
_skipped = bash_started("cargo publish", "skip-me")

timeline: Timeline = [
    "check outcomes\r",
    turn_started(),
    user_msg("check outcomes"),
    bash("cargo check", "ok"),
    _cancelled,
    _updated(
        "cancel-me",
        [
            {"op": "replace", "path": "/state", "value": {"status": "cancelled", "reason": "user"}},
            {"op": "replace", "path": "/generationStatus", "value": "completed"},
        ],
    ),
    _skipped,
    _updated(
        "skip-me",
        [
            {"op": "replace", "path": "/state", "value": {"status": "skipped", "reason": "hook"}},
            {"op": "replace", "path": "/generationStatus", "value": "completed"},
        ],
    ),
    assistant_msg("Done."),
    turn_completed(),
]

screen_contains = ("Ran 1 shell command, 1 cancelled, 1 skipped",)
screen_excludes = ("Ran 3 shell commands", "Ran 2 shell commands")
