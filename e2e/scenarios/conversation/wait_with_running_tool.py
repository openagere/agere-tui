"""A running foreground tool takes priority over a concurrent model wait."""

from __future__ import annotations

from e2e.app_server.events import (
    bash_started,
    child_session_updated,
    model_wait_started,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import Timeline

handshake = {"session/start": {"state": {"session": {"harness": "unified"}}}}

timeline: Timeline = [
    "run and wait\r",
    turn_started(),
    user_msg("run and wait"),
    child_session_updated(),
    bash_started("cargo test", "build-1"),
    model_wait_started(),
]

screen_contains = ("Running command",)
screen_excludes = ("Waiting for 1 subagent", "Generating")
