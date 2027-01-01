"""A live snapshot preserves both running previews and subsequent output updates."""

from e2e.app_server.events import bash_output_chunk, bash_started, turn_started, user_msg
from e2e.app_server.scenario import Timeline, advance
from scenarios.conversation.retry_returns_to_tool import _snapshot

timeline: Timeline = [
    "test\r", turn_started(), user_msg("test"),
    bash_started("cargo check", "check"), bash_started("cargo test", "test"),
    bash_output_chunk("check", "before snapshot\n"),
    _snapshot(None),
    bash_output_chunk("check", "after snapshot\n"),
    {"release": 6}, advance(300), {"release": 2}, advance(300),
]
screen_contains = ("Running 2 tools", "cargo check", "cargo test", "after snapshot")
screen_excludes = ("no result",)
