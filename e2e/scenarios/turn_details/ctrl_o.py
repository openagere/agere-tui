"""Ctrl+O expands the `Worked for` group together with the tool groups inside it."""

from __future__ import annotations

from e2e.app_server.scenario import advance

from e2e.app_server.scenario import Timeline, take_snapshot
from scenarios.turn_details._turns import HANDSHAKE, worked_turn

handshake = HANDSHAKE

timeline: Timeline = [*worked_turn(), advance(1100), "\x0f", take_snapshot()]

screen_contains = (
    "⏷ Worked for 1:12",
    "Let me look at the test first.",
    "cat test_auth.py",
)
