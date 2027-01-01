"""An approval arriving during a background wait replaces Waiting on wide and narrow screens."""

from __future__ import annotations

from e2e.app_server.events import (
    child_session_updated,
    model_wait_started,
    tool_approval,
    tool_approval_added,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import Timeline, resize

env = {
    "AGERE_REPLAY_SETTLE_BUSY": "1",
    "AGERE_TYPING_GRACE_PERIOD_MS": "0",
    "AGERE_INPUT_GRACE_PERIOD_MS": "0",
}
handshake = {"session/start": {"state": {"session": {"harness": "unified"}}}}

timeline: Timeline = [
    "start a subagent\r",
    turn_started(),
    user_msg("start a subagent"),
    child_session_updated(),
    model_wait_started(),
    tool_approval_added("bash", "shell", {"command": "rm -rf tmp"}),
    tool_approval("bash", "shell", {"command": "rm -rf tmp"}),
    {"release": 5},
    {"release": 2},
    resize(40, 30),
]

screen_contains = ("Approval needed", "Permission for the bash", "rm -rf tmp")
screen_excludes = ("Waiting for 1 subagent", "to interrupt")
