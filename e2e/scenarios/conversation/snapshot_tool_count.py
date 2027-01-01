"""A full live snapshot settles one of two commands without a separate patch."""

from e2e.app_server.events import bash, bash_started, live_snapshot, turn_started, user_msg
from e2e.app_server.scenario import Timeline, advance

prompt = user_msg("test")
second = bash_started("cargo test", "test")
timeline: Timeline = [
    "test\r", turn_started(), prompt, bash_started("cargo check", "check"), second,
    live_snapshot(prompt, bash("cargo check", "ok", entry_id="check"), second),
    {"release": 6}, advance(3000),
]
screen_contains = ("1 running", "cargo test", "Running command")
screen_excludes = ("Running 2 tools", "no result")
