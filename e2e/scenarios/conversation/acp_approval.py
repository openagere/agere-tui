"""An approval while an ACP child runs: the popup shows the tool and its path."""

from __future__ import annotations

from e2e.app_server.events import (
    child_session_updated,
    subagent,
    tool_approval,
    tool_approval_added,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import Timeline

from scenarios.conversation._acp import CHILD_SESSION_ID, PROMPT, TASK

env = {"AGERE_TYPING_GRACE_PERIOD_MS": "0", "AGERE_INPUT_GRACE_PERIOD_MS": "0"}

request_methods = frozenset({"session/read"})
screen_contains = ("write_file", "● 1 ACP")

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
    tool_approval_added("write_file", "write", {"path": "src/search.ts"}),
    tool_approval("write_file", "write", {"path": "src/search.ts"}),
    {"release": 7},
]
