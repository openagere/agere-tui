"""Overflowing output scrolls with the wheel; wheeling up to its top shows the first line."""

from __future__ import annotations

from e2e.app_server.scenario import Timeline
from scenarios.rail._fixtures import CTRL_X, DOWN, SETUP, handshake

__all__ = ["handshake"]

# Wheel up over the output (1-based SGR coordinates), enough notches to reach its top.
_WHEEL_UP_TO_TOP = "\x1b[<64;60;30M" * 1600

timeline: Timeline = [*SETUP, CTRL_X, "b", DOWN, "\r", _WHEEL_UP_TO_TOP]

screen_contains = ("scanning invoices/batch-01.pdf",)
screen_excludes = ("progress 100%",)
