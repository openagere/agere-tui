"""A model subagent and an ACP child side by side: two chips, two counts."""

from __future__ import annotations

from e2e.app_server.events import (
    child_session_updated,
    subagent,
    turn_completed,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import Timeline

from scenarios.conversation._acp import (
    CHILD_SESSION_ID,
    MODEL_RUNNING,
    PROMPT,
    TASK,
)

request_methods = frozenset({"session/read"})
screen_contains = ("● 1 agent", "● 1 ACP")

timeline: Timeline = [
    f"{PROMPT}\r",
    turn_started(),
    user_msg(PROMPT),
    subagent(TASK),
    child_session_updated(
        "running",
        child_session_id=CHILD_SESSION_ID,
        name="agy",
        agent_type="agy:agy",
        execution_kind="acp",
        provider_label="AGY",
        purpose="plan",
    ),
    MODEL_RUNNING,
    turn_completed(),
    {"release_after": 7},
]
