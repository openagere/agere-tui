from __future__ import annotations

from e2e.app_server.scenario import Timeline, take_snapshot
from scenarios.conversation._acp import ACP_DONE, RESULT, START, CHILD_RESULT, handshake

__all__ = ["handshake"]
request_methods = frozenset({"session/read"})
screen_contains = ("Viewing Agy", CHILD_RESULT,)

timeline: Timeline = [*START, ACP_DONE, RESULT, "\x18", "\x1b[B", "\r", "\x1b[B", "\r", take_snapshot("completed")]
