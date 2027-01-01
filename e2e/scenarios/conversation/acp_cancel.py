from __future__ import annotations

from e2e.app_server.scenario import Timeline, take_snapshot
from scenarios.conversation._acp import ACP_DONE, OPEN_ACP, handshake

__all__ = ["handshake"]
request_methods = frozenset({"session/read", "turn/interrupt"})
screen_contains = ("Viewing Agy",)
on_request = {"turn/interrupt": [ACP_DONE]}
timeline: Timeline = [*OPEN_ACP, "\x03", take_snapshot("cancelled")]
