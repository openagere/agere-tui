"""Two parallel running tools show Running 2 tools regardless of output chunks."""

from __future__ import annotations

from e2e.app_server.events import (
    bash_output_chunk,
    bash_started,
    turn_started,
    user_msg,
    web_search_started,
)
from e2e.app_server.scenario import Timeline

timeline: Timeline = [
    "build and search\r",
    turn_started(),
    user_msg("build and search"),
    bash_started("cargo test", "build-1"),
    web_search_started("rust docs"),
    bash_output_chunk("build-1", "compiling\n"),
]

screen_contains = ("Running 2 tools",)
screen_excludes = ("Searching the web", "Generating")
