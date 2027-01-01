"""A narrow standalone cancellation still has a status when its command does not fit."""

from __future__ import annotations

from e2e.app_server.events import _updated, assistant_msg, bash_started, turn_completed, turn_started, user_msg
from e2e.app_server.scenario import Timeline, advance, resize

timeline: Timeline = [
    "cancel\r",
    turn_started(),
    user_msg("cancel"),
    bash_started("cargo test --all-targets --workspace", "cancelled"),
    _updated(
        "cancelled",
        [
            {"op": "replace", "path": "/state", "value": {"status": "cancelled", "reason": "user"}},
            {"op": "replace", "path": "/generationStatus", "value": "completed"},
        ],
    ),
    assistant_msg("Done."),
    turn_completed(),
    advance(3200),
    resize(24, 20),
]

screen_contains = ("Cancelled",)
