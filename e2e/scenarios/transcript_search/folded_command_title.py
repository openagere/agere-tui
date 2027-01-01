"""Searching a folded lone command's title unfolds it so the matched title is visible."""

from __future__ import annotations

from e2e.app_server.events import (
    assistant_msg,
    bash,
    turn_completed,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import Timeline

timeline: Timeline = [
    "fmt\r",
    turn_started(),
    user_msg("fmt"),
    bash("cargo fmt --all", "formatted"),
    assistant_msg("Done."),
    turn_completed(),
    "/find cargo fmt\r",
    "\r",
]

screen_contains = ("cargo fmt --all",)
screen_excludes = ("⏵ Ran 1 shell command",)
