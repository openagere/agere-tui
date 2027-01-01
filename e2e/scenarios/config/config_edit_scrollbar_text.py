"""Long list values scroll by wheel without a visible scrollbar."""

from __future__ import annotations

from e2e.app_server.scenario import Timeline, take_snapshot
from scenarios.slash_command._config_fixtures import field, fields_read

_TOOLS = [f"tool_{index:02}" for index in range(30)]
handshake = {"config/fields/read": fields_read(field("disabled_tools", "list", _TOOLS))}

timeline: Timeline = [
    "/config\r",
    "\r",
    take_snapshot(),
    *["\x1b[<64;105;13M"] * 12,
]
screen_contains = ("tool_00",)
screen_excludes = ("tool_29",)
