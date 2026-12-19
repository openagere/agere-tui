"""A narrow group keeps failures visible even when a later command succeeds."""

from __future__ import annotations

from e2e.app_server.events import (
    assistant_msg,
    bash,
    bash_failed,
    turn_completed,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import Timeline, take_snapshot

_PROMPT = "try the flaky commands"

screen_contains = ("1 failed",)
timeline: Timeline = [
    f"{_PROMPT}\r",
    turn_started(),
    user_msg(_PROMPT),
    bash("echo ok", "ok"),
    bash("cat missing.txt"),
    bash_failed("flake --seed 1"),
    assistant_msg("The last one failed."),
    turn_completed(),
    "next\r",
    turn_started(),
    user_msg("next"),
    bash_failed("flake --seed 2"),
    bash("echo recovered", "recovered"),
    assistant_msg("The last one succeeded."),
    turn_completed(),
    take_snapshot(),
    {"resize": (24, 22)},
    take_snapshot(),
]
