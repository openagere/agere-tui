"""A folded group with one edited file names that file."""

from __future__ import annotations

from e2e.app_server.events import (
    assistant_msg,
    bash,
    edit_file,
    read_file,
    turn_completed,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import Timeline

timeline: Timeline = [
    "update auth\r",
    turn_started(),
    user_msg("update auth"),
    read_file("src/auth.rs", "   1→pub fn ok() {}", num_lines=1),
    edit_file("src/auth.rs", [(1, "ok", "verify")]),
    edit_file("src/auth.rs", [(1, "verify", "check")]),
    bash("cargo fmt", "ok"),
    assistant_msg("Updated."),
    turn_completed(),
]

screen_contains = ("Edited auth.rs",)
screen_excludes = ("edited 1 file",)
