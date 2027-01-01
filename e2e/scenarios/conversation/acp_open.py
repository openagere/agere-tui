from __future__ import annotations

from e2e.app_server.scenario import Timeline, take_snapshot
from scenarios.conversation._acp import CHILD_RESULT, OPEN_ACP, handshake

__all__ = ["handshake"]
request_methods = frozenset({"session/read"})
screen_contains = ("Viewing Agy", CHILD_RESULT, "Esc back",)
screen_excludes = ("a stop all",)
timeline: Timeline = [*OPEN_ACP, take_snapshot("view")]
