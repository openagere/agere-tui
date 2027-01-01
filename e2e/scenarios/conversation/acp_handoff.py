"""ACP implementation handoff card shows executor, live approval policy, and Auto Approve scope."""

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
    "Approval policy: auto-approve",
    "Executor: Agere",
    "Auto Approve scope:",
    "Implement once",
    "Implement and review",
    "Implement, review and fix",
    "Done",
)

_FOOTER_NOTE = "Review starts a separate read-only AGY turn after success."
_QUESTIONS = [
    {
        "header": "AGY · Next",
        "question": "Let Agere implement this plan under the current tool permissions?",
        "context": (
            "Executor: Agere (native edits and commands) | Approval policy: auto-approve\n"
            "Auto Approve scope: this implementation · Agere · /workspace · edits and commands\n"
            "Workspace: /workspace\n"
            "Task: fix login failure and run regression tests"
        ),
        "hideOther": True,
        "options": [
            {
                "label": "Implement once",
                "description": "Let Agere implement and verify this plan under current permissions.",
                "recommended": True,
            },
            {
                "label": "Implement and review",
                "description": "Implement, then run a read-only AGY review.",
            },
            {
                "label": "Implement, review and fix",
                "description": "Approve this task once. After implementation, review and allow one native fix of verified blockers and a final review. Normal tool approvals still apply.",
            },
            {
                "label": "Done",
                "description": "Keep the output above without making changes.",
            },
        ],
    }
]

timeline: Timeline = [
    "/agy fix login failure and run regression tests\r",
    turn_started(),
    user_msg("/agy fix login failure and run regression tests"),
    ask_user_question_added(_QUESTIONS, footer_note=_FOOTER_NOTE),
    ask_user_question(_QUESTIONS, footer_note=_FOOTER_NOTE),
    {"release": 5},
    "\x1b[B",
]
