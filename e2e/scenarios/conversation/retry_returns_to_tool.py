"""Clearing snapshot retrying restores the label of the tool still running."""

from __future__ import annotations

import json
from typing import Any

from e2e.app_server.config import FIXTURE_PATH
from e2e.app_server.events import (
    SESSION_ID,
    TURN_ID,
    bash_started,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import AppServerEvent, Timeline


def _snapshot(retrying: dict[str, Any] | None) -> AppServerEvent:
    """A live snapshot without history, updating only retrying."""
    state = json.loads(FIXTURE_PATH.read_text())["handshake"]["session/start"]["state"]
    state["history"] = None
    state["retrying"] = retrying
    return {
        "method": "session/snapshot",
        "params": {"sessionId": SESSION_ID, "state": state},
    }


timeline: Timeline = [
    "run tests\r",
    turn_started(),
    user_msg("run tests"),
    bash_started("cargo test", "run-test"),
    _snapshot({"turnId": TURN_ID, "category": "rate_limited", "detail": "Rate limited"}),
    _snapshot(None),
]

screen_contains = ("Running command",)
screen_excludes = ("Retrying", "Generating")
