"""Completing a hook restores the label of the tool still running."""

from __future__ import annotations

from e2e.app_server.events import (
    bash_started,
    hook_completed,
    notice,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import Timeline

_hook_start = notice("Hook started", {"kind": "hook_started", "hookName": "lint"})
_hook_done = hook_completed("lint", "", "completed", "pre_tool")

timeline: Timeline = [
    "run tests\r",
    turn_started(),
    user_msg("run tests"),
    bash_started("cargo test", "run-test"),
    _hook_start,
    _hook_done,
]

screen_contains = ("Running command",)
screen_excludes = ("Running hook lint", "Generating")
