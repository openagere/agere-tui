"""Switch from session totals to the last turn without requesting account data."""

from __future__ import annotations

from e2e.app_server.scenario import Timeline, take_snapshot

timeline: Timeline = ["/usage\r", take_snapshot(), "\x1b[C", take_snapshot()]
screen_contains = ("Usage   Last turn", "Completion", "switch view")
