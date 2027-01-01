"""Keep even fast commands visible until a new command or the hold deadline."""

from e2e.app_server.events import bash, bash_completed, bash_started, turn_started, user_msg
from e2e.app_server.scenario import Timeline, advance, take_snapshot

timeline: Timeline = [
    "run checks\r",
    turn_started(),
    user_msg("run checks"),
    bash("git status", "clean"),
    bash_started("cargo check", "check"),
    bash_started("cargo test", "test"),
    bash_completed("test", "cargo test", stdout="passed"),
    bash("git diff", "empty"),
    {"release": 4},
    take_snapshot("fast"),
    advance(900),
    take_snapshot("hold"),
    {"release": 2},
    take_snapshot("parallel"),
    {"release": 1},
    take_snapshot("finished"),
    {"release": 1},
    take_snapshot("replaced"),
    advance(1100),
    take_snapshot("settled"),
]
