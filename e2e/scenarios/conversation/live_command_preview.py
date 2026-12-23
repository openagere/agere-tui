"""A finished command holds briefly, then collapses into the summary."""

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
    advance(1100),
    take_snapshot(),
    {"release": 1},
    advance(3200),
]

screen_contains = ("Ran 2 shell commands",)
screen_excludes = ("cargo check", "cargo fmt")
