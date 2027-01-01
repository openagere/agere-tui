from __future__ import annotations

from e2e.app_server.scenario import Timeline, take_snapshot
from scenarios.conversation._acp import START, handshake

__all__ = ["handshake"]
request_methods = frozenset({"session/read"})
screen_contains = ("draft text", "1 ACP",)

timeline: Timeline = [*START, "draft text", "\x18", "\x1b[B", "\r", "\x1b[B", "\r", take_snapshot("child"), "\x1b[27u", take_snapshot("main")]
