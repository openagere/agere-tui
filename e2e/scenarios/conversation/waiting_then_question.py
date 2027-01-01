"""A question arriving during a background wait replaces Waiting even without a title."""

from __future__ import annotations

from e2e.app_server.events import (
    ask_user_question,
    ask_user_question_added,
    child_session_updated,
    model_wait_started,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import Timeline

env = {
    "AGERE_REPLAY_SETTLE_BUSY": "1",
    "AGERE_TYPING_GRACE_PERIOD_MS": "0",
    "AGERE_INPUT_GRACE_PERIOD_MS": "0",
}
handshake = {"session/start": {"state": {"session": {"harness": "unified"}}}}

_questions = [
    {
        "question": "Which target?",
        "header": "Target",
        "options": [{"label": "Dev", "description": "Use dev"}],
        "multiSelect": False,
    }
]
_cb = ask_user_question(_questions)
_cb["params"]["callback"].pop("title", None)

timeline: Timeline = [
    "start a subagent\r",
    turn_started(),
    user_msg("start a subagent"),
    child_session_updated(),
    model_wait_started(),
    ask_user_question_added(_questions),
    _cb,
    {"release": 5},
    {"release": 2},
]

screen_contains = ("Waiting for answer", "Which target?")
screen_excludes = ("Waiting for 1 subagent",)
