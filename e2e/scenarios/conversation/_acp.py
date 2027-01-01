"""Shared ACP child setup: one ACP child whose agent runs in an external adapter."""

from __future__ import annotations

from e2e.app_server.events import (
    agent_result,
    assistant_msg,
    child_entry,
    child_history_state,
    child_session_updated,
    subagent,
    turn_completed,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import Timeline

PROMPT = "let AGY plan the fix"
TASK = "plan the fix from the verified brief"
CHILD_RESULT = "第一步改 src/search.ts，第二步补 tests/search.test.ts。"
CHILD_SESSION_ID = "acp-session"
SECOND_CHILD_SESSION_ID = "model-session"
SECOND_CREATED_AT = 1_787_593_261_000

handshake = {
    f"session/read#{CHILD_SESSION_ID}": child_history_state(
        CHILD_SESSION_ID,
        [
            child_entry(
                {
                    "id": "acp-turn-start",
                    "type": "message",
                    "role": "user",
                    "source": "turn_start",
                    "content": [{"type": "text", "text": TASK}],
                    "generationStatus": "completed",
                    "createdAt": 1_787_593_260_000,
                    "updatedAt": 1_787_593_260_000,
                },
                CHILD_SESSION_ID,
            ),
            child_entry(assistant_msg(CHILD_RESULT)["params"]["entry"], CHILD_SESSION_ID),
        ],
    ),
    f"session/read#{SECOND_CHILD_SESSION_ID}": child_history_state(
        SECOND_CHILD_SESSION_ID,
        [child_entry(assistant_msg("Found the grouping code.")["params"]["entry"], SECOND_CHILD_SESSION_ID)],
    ),
}

ACP_RUNNING = child_session_updated(
    "running",
    child_session_id=CHILD_SESSION_ID,
    name="agy",
    agent_type="agy:agy",
    execution_kind="acp",
    provider_label="AGY",
    purpose="plan",
)
ACP_DONE = child_session_updated(
    "idle",
    child_session_id=CHILD_SESSION_ID,
    name="agy",
    agent_type="agy:agy",
    execution_kind="acp",
    provider_label="AGY",
    purpose="plan",
)
MODEL_RUNNING = child_session_updated(
    "running",
    child_session_id=SECOND_CHILD_SESSION_ID,
    name="explore-1",
    agent_type="explore",
    created_at=SECOND_CREATED_AT,
)

START: Timeline = [
    f"{PROMPT}\r",
    turn_started(),
    user_msg(PROMPT),
    subagent(TASK),
    ACP_RUNNING,
    turn_completed(),
    {"release_after": 6},
]

RESULT = agent_result("completed", output=CHILD_RESULT, agent_name="agy")

OPEN_ACP: Timeline = [*START, "\x18", "\x1b[B", "\r", "\x1b[B", "\r"]
