"""Apostrophes inside English words and paired CJK brackets survive soft wrapping."""

from __future__ import annotations

from e2e.app_server.events import paste
from e2e.app_server.scenario import Timeline, resize

timeline: Timeline = [resize(40, 20), paste("012345678 We can’t\n012345 你好〈世界〉")]

screen_contains = ("can’t", "界〉")
screen_excludes = ("We can’", "世界〉")
