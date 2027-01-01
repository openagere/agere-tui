"""Streaming reasoning text updates keep the Thinking loading label."""

from __future__ import annotations

from e2e.app_server.events import _updated, reasoning, turn_started, user_msg
from e2e.app_server.scenario import Timeline

_reason = reasoning("Initial thought", generation_status="in_progress")
_reason_id = _reason["params"]["entry"]["id"]

timeline: Timeline = [
    "think carefully\r",
    turn_started(),
    user_msg("think carefully"),
    _reason,
    _updated(_reason_id, [{"op": "append", "path": "/text", "value": " more detail"}]),
]

screen_contains = ("Thinking",)
screen_excludes = ("Generating",)
