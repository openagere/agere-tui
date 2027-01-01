"""A blurred terminal keeps the loading line animating: its glow advances with UI time after FocusLost."""

from __future__ import annotations

from e2e.app_server.events import bash_started, turn_started, user_msg
from e2e.app_server.scenario import Timeline, advance, take_snapshot

# Keep the braille dots so both frames compare glyph for glyph.
keep_braille = True

timeline: Timeline = [
    "build it\r",
    turn_started(),
    user_msg("build it"),
    bash_started("make build", "running-build"),
    "\x1b[O",
    take_snapshot("blurred"),
    advance(700),
    take_snapshot("ticking"),
]

screen_contains = ("Running command",)
