"""A settled command without a result no longer drives the live status line."""

from e2e.app_server.events import _updated, bash, bash_started, turn_started, user_msg
from e2e.app_server.scenario import Timeline, advance

timeline: Timeline = [
    "run\r",
    turn_started(),
    user_msg("run"),
    bash("echo hello", "hello"),
    bash_started("check", "c"),
    _updated("c", [{"op": "replace", "path": "/generationStatus", "value": "completed"}]),
    advance(3000),
]

screen_contains = ("1 no result", "Generating")
screen_excludes = ("Running command",)
