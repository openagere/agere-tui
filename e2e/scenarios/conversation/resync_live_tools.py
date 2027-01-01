"""Two live tools and their output remain visible across a connection resync."""

from e2e.app_server.events import (
    SESSION_ID, TURN_ID, bash_output_chunk, bash_started, live_snapshot, turn_started, user_msg,
)
from e2e.app_server.scenario import Timeline, advance

entries = [user_msg("test"), bash_started("cargo check", "check"), bash_started("cargo test", "test")]
state = live_snapshot(*entries)["params"]["state"]
state["session"]["status"] = {"activeTurnId": TURN_ID}
handshake = {f"session/read#{SESSION_ID}": {"state": state}}
request_methods = {"session/read"}
timeline: Timeline = [
    "test\r", turn_started(), *entries, {"method": "connection/resync", "params": {}},
    bash_output_chunk("check", "after resync\n"),
    {"release": 6}, advance(500), {"release": 1}, advance(500),
]
screen_contains = ("cargo check", "cargo test", "Running 2 tools", "after resync")
screen_excludes = ("no result",)
