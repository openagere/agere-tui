"""Ctrl+X lands on the working directory in the bottom bar; Enter copies it."""

from __future__ import annotations

from e2e.app_server.scenario import Timeline

_CTRL_X = "\x18"

timeline: Timeline = [_CTRL_X, "\r"]
screen_contains = ("Copied",)
