"""A wrapped shell command shows its inner command while it rests, and the full command once expanded."""

from __future__ import annotations

from e2e.app_server.events import (
    assistant_msg,
    bash,
    turn_completed,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import Timeline, advance, take_snapshot

_WSL = "wsl.exe -d Ubuntu-24.04 -- bash -lc 'cargo test'"
_BASH = "bash -lc 'cd /project && cargo check'"
_POWERSHELL = 'powershell.exe -NoProfile -Command "git status"'

# Turn start, its queue drain and the prompt precede the first command.
_FIRST = 4

timeline: Timeline = [
    "wrap\r",
    turn_started(),
    user_msg("wrap"),
    bash(_WSL, "ok"),
    bash(_BASH, "ok"),
    bash(_POWERSHELL, "ok"),
    assistant_msg("Done."),
    turn_completed(),
    {"release": _FIRST},
    take_snapshot("wsl"),
    {"release": 1},
    take_snapshot("bash"),
    {"release": 1},
    take_snapshot("powershell"),
    {"release": 2},
    advance(3200),
    "\x0f",
]

screen_contains = (_WSL, _BASH, _POWERSHELL)
