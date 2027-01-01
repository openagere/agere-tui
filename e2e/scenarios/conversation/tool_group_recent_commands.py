from e2e.app_server.scenario import advance
"""Keep live commands separate from settled results, including out-of-order completions."""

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
    bash("git diff", "first\nsecond\nthird\nfourth\nfifth\nsixth"),
    read_file("notes.txt", "   1→note", num_lines=1),
    bash_started("cargo test", "tests"),
    bash_completed("tests", "cargo test", stdout="passed"),
    bash_completed("slow", "cargo check", stdout="ok"),
    assistant_msg("Checks passed."),
    turn_completed(),
    advance(1100),
    {"release": 8},
    advance(1100),
    take_snapshot("parallel"),
    {"release": 1},
    take_snapshot("completed"),
    advance(3200),
    take_snapshot("elapsed"),
    {"release": 1},
    advance(5000),
    take_snapshot("waiting"),
    {"release": 2},
]

screen_contains = ("Checks passed.", "Ran cargo test")
screen_excludes = ("cargo check", "git status", "git diff")
