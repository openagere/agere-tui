"""Keep both completed commands visible while awaiting the reply."""

from e2e.app_server.events import bash_completed, bash_started, turn_started, user_msg
from e2e.app_server.scenario import Timeline, advance, take_snapshot

timeline: Timeline = [
    "check project\r",
    turn_started(),
    user_msg("check project"),
    bash_started("cargo check", "check"),
    bash_started("cargo fmt", "fmt"),
    bash_completed("fmt", "cargo fmt", stdout="formatted"),
    bash_completed("check", "cargo check", stdout="checked"),
    {"release": 5},
    advance(85000),
    take_snapshot(),
    {"release": 1},
    take_snapshot(),
    {"release": 1},
]

screen_contains = ("Ran 2 commands", "cargo check", "cargo fmt", "formatted", "checked")
