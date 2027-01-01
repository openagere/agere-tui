"""Cancelled commands retain their outcome when the user expands the reason."""

from e2e.app_server.events import _updated, bash_started, turn_started, user_msg
from e2e.app_server.scenario import Timeline, advance

timeline: Timeline = [
    "run\r",
    turn_started(),
    user_msg("run"),
    bash_started("cargo clean", "clean"),
    _updated(
        "clean",
        [
            {"op": "replace", "path": "/state", "value": {"status": "cancelled", "reason": "user"}},
            {"op": "replace", "path": "/generationStatus", "value": "completed"},
        ],
    ),
    advance(3200),
    "\x0f",
]

screen_contains = ("Cancelled cargo clean", "Cancelled: user")
screen_excludes = ("Skipped",)
