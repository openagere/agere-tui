"""Keep file errors visible past the preview deadline."""

from e2e.app_server.events import read_file, turn_started, user_msg
from e2e.app_server.scenario import Timeline, advance

failed = read_file("missing.txt", "", 0)
failed["params"]["entry"]["state"] = {"status": "failed", "error": {"message": "Missing file"}}
timeline: Timeline = [
    "read file\r",
    turn_started(),
    user_msg("read file"),
    failed,
    advance(1600),
]

screen_contains = ("missing.txt", "Error: Missing file")
