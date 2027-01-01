"""With `collapse_turn_details`, a settled turn header reports its failed tool calls."""

from __future__ import annotations

from e2e.app_server.events import (
    assistant_msg,
    bash,
    bash_failed,
    turn_completed,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import Timeline, resize, take_snapshot
from scenarios.turn_details._turns import HANDSHAKE, PROMPT, at

handshake = HANDSHAKE

timeline: Timeline = [
    f"{PROMPT}\r",
    turn_started(),
    at(user_msg(PROMPT), 1_787_593_260_000),
    bash_failed("pytest test_auth.py", "1 failed"),
    bash("pytest test_auth.py", "1 passed"),
    at(assistant_msg("Fixed."), 1_787_593_278_000),
    turn_completed(),
    resize(24, 24),
    take_snapshot("narrow"),
    resize(40, 120),
]

screen_contains = ("Worked for 18s · 2 tool calls · 1 failed",)
