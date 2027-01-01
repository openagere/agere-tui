"""A single-model ACP adapter offers only its thinking levels."""

from __future__ import annotations

from e2e.app_server.events import (
    ask_user_question,
    ask_user_question_added,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import Timeline

env = {"AGERE_INPUT_GRACE_PERIOD_MS": "0", "AGERE_TYPING_GRACE_PERIOD_MS": "0"}
handshake = {"callback/result": {"accepted": True}}
request_methods = frozenset({"callback/result"})

_QUESTIONS = [
    {
        "header": "AGY · Thinking",
        "question": "Which thinking level should AGY use?",
        "hideOther": True,
        "options": [{"label": "Low", "recommended": True}, {"label": "High"}],
    }
]

timeline: Timeline = [
    "choose a thinking level\r",
    turn_started(),
    user_msg("choose a thinking level"),
    ask_user_question_added(_QUESTIONS),
    ask_user_question(_QUESTIONS),
    {"release": 5},
    "\x1b[A",
    "\r",
]
