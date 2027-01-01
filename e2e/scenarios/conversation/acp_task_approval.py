"""A scoped ACP approval offers one task decision alongside allow once and deny."""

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
screen_contains = ("Approval policy: ask", "Allow for this task", "Allow once", "Deny")
screen_excludes = ("Allow all for this session", "Allow this reader for session")

_QUESTIONS = [
    {
        "header": "AGY · Allow",
        "question": "Allow AGY to run `jq . data.json`?",
        "context": ("Approval policy: ask\nTool: execute\nTarget: jq . data.json"),
        "hideOther": True,
        "options": [
            {
                "label": "Allow once",
                "description": "Approve this single tool request.",
                "recommended": True,
            },
            {
                "label": "Allow for this task",
                "description": "Allow verified jq reads through this task and its reviews.",
            },
            {"label": "Deny", "description": "Deny this tool call (turn continues)."},
        ],
    }
]

timeline: Timeline = [
    "inspect the project\r",
    turn_started(),
    user_msg("inspect the project"),
    ask_user_question_added(_QUESTIONS),
    ask_user_question(_QUESTIONS),
    {"release": 5},
    "\x1b[B",
]
