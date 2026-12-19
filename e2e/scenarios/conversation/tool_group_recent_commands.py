"""Keep two recent commands and older running calls visible until the reply."""

from e2e.app_server.events import (
    assistant_msg,
    bash,
    bash_completed,
    bash_started,
    read_file,
    turn_completed,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import Timeline, advance, take_snapshot

timeline: Timeline = [
    "check changes\r",
    turn_started(),
    user_msg("check changes"),
    bash_started("cargo check", "slow"),
    bash("git status", "clean"),
    bash("git diff", "diff"),
    read_file("notes.txt", "   1→note", num_lines=1),
    bash_started("cargo test", "tests"),
    bash_completed("tests", "cargo test", stdout="passed"),
    bash_completed("slow", "cargo check", stdout="ok"),
    assistant_msg("Checks passed."),
    turn_completed(),
    {"release": 8},
    take_snapshot("parallel"),
    {"release": 2},
    advance(5000),
    take_snapshot("waiting"),
    {"release": 2},
]

screen_contains = ("Checks passed.",)
screen_excludes = ("cargo check", "git status", "git diff", "cargo test")
