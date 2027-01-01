"""Closing a live group after Ctrl+O restores the bounded stream preview."""

from e2e.app_server.events import bash, bash_output_chunk, bash_started, turn_started, user_msg
from e2e.app_server.scenario import Timeline, advance

timeline: Timeline = [
    "check\r",
    turn_started(),
    user_msg("check"),
    bash("git status", "earlier output"),
    bash_started("cargo test", "test"),
    bash_output_chunk("test", "".join(f"test {n:02d}\n" for n in range(20))),
    advance(1500),
    "\x0f",
    "\x1b[<0;1;11M\x1b[<0;1;11m",
]
screen_contains = ("Ran 1 shell command · 1 running", "cargo test", "test 17", "test 19")
screen_excludes = ("test 16", "test 00", "earlier output")
