"""Consecutive calls fold into one group per activity: reads, edits, commands and fetches each get a header."""

from __future__ import annotations

from e2e.app_server.events import (
    assistant_msg,
    bash,
    edit_file,
    read_file,
    turn_completed,
    turn_started,
    user_msg,
    web_fetch,
)
from e2e.app_server.scenario import Timeline, advance

timeline: Timeline = [
    "ship it\r",
    turn_started(),
    user_msg("ship it"),
    read_file("src/auth.rs", "   1→pub fn ok() {}", num_lines=1),
    read_file("src/lib.rs", "   1→mod auth;", num_lines=1),
    edit_file("src/auth.rs", [(1, "ok", "verify")]),
    edit_file("src/auth.rs", [(1, "verify", "check")]),
    bash("cargo fmt", "ok"),
    bash("cargo test", "ok"),
    web_fetch("https://example.com", "page"),
    web_fetch("https://example.org", "page"),
    assistant_msg("Shipped."),
    turn_completed(),
    advance(3200),
]

screen_contains = ("Read 2 files", "Edited auth.rs", "Ran 2 shell commands", "Fetched 2 pages")
screen_excludes = ("Read 2 files,", "Ran 2 shell commands,", "cargo fmt")
