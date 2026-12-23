"""Click session usage, toggle it and inspect the last turn without an account read."""

from __future__ import annotations

from e2e.app_server.config import COLUMNS, ROWS
from e2e.app_server.scenario import Timeline, take_snapshot
from scenarios.slash_command.status_large_counts import handshake as handshake

_RIGHT = "used 1.23M 65% · ctx ▏      12.3k/600k"
_X = COLUMNS - len(_RIGHT) + 2
_CLICK = f"\x1b[<0;{_X};{ROWS}M\x1b[<0;{_X};{ROWS}m"

timeline: Timeline = [_CLICK, take_snapshot(), _CLICK, "/usage\r", "\x1b[C", take_snapshot()]
screen_contains = (_RIGHT, "Usage   Last turn", "Completion", "of which uncached", "85.7K", "12.6%", "switch view")
