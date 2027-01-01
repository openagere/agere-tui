"""Long WSL probes keep the command, the failure reason and the original expanded title."""

from __future__ import annotations

from e2e.app_server.events import assistant_msg, bash_failed, turn_completed, turn_started, user_msg
from e2e.app_server.scenario import Timeline, advance, take_snapshot

_COMMAND = (
    "wsl.exe -d Ubuntu-24.04 -- bash -lc '"
    'cd "$HOME/agere-tui" && printf "HEAD=" && git rev-parse --short HEAD '
    "&& printf \"bordered=\" && git status'"
)

timeline: Timeline = [
    "probe\r",
    turn_started(),
    user_msg("probe"),
    bash_failed(_COMMAND, "fatal: invalid revision"),
    assistant_msg("Done."),
    turn_completed(),
    advance(500),
    take_snapshot("failed"),
    "\x0f",
]

screen_contains = ("wsl.exe -d Ubuntu-24.04", "fatal: invalid revision")
