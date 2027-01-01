"""A command outside ACP Allow all explains why a decision is still needed."""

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
screen_contains = (
    "Approval policy: ask",
    "Allow all is on.",
    "uv run pytest -q",
    "Allow once",
    "Deny",
)

_QUESTIONS = [
    {
        "header": "AGY · Allow",
        "question": "Allow AGY to run `uv run pytest -q`?",
        "context": (
            "Approval policy: ask\n"
            "Allow all is on. This command could not be verified as read-only.\n"
            "Tool: execute\nTarget: uv run pytest -q"
        ),
        "hideOther": True,
        "options": [
            {
                "label": "Allow once",
                "description": "Approve this single tool request.",
                "recommended": False,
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
