"""Bound the live command window and keep its summary stable in a full viewport."""

from e2e.app_server.events import (
    assistant_msg, bash, bash_completed, bash_failed, bash_output_chunk, bash_started,
    turn_completed, turn_started, user_msg,
)
from e2e.app_server.scenario import Timeline, advance, resize, take_snapshot

command = 'python --label "two words" | grep --color ' + "very-long-argument " * 120
output = "\n".join(f"result {i}" for i in range(120))
timeline: Timeline = [
    "inspect logs\r",
    turn_started(),
    user_msg("inspect logs"),
    assistant_msg("\n\n".join(f"history {i}" for i in range(46))),
    bash_started(command, "long"),
    bash_output_chunk("long", output),
    bash_started("second", "second"),
    bash_started("third", "third"),
    bash_started("fourth", "fourth"),
    bash_completed("long", command, stdout=output),
    bash_completed("second", "second", stdout="done"),
    bash_completed("third", "third", stdout="done"),
    bash_completed("fourth", "fourth", stdout=output),
    bash("next", "ready"),
    bash_failed("build", output + "\nfatal: missing dependency"),
    assistant_msg("Inspection finished."),
    turn_completed(),
    advance(1100),
    {"release": 6},
    advance(100),
    take_snapshot("pending"),
    advance(100),
    take_snapshot("stream"),
    resize(18, 36),
    take_snapshot("narrow_stream"),
    resize(40, 120),
    {"release": 3},
    advance(3100),
    take_snapshot("parallel"),
    resize(18, 48),
    take_snapshot("small"),
    resize(40, 120),
    {"release": 1},
    take_snapshot("promoted"),
    {"release": 3},
    take_snapshot("settled"),
    {"release": 1},
    take_snapshot("instant"),
    {"release": 1},
    take_snapshot("failure"),
    {"release": 1},
    take_snapshot("reply"),
    {"release": 1},
]
screen_contains = ("Inspection finished.", "fatal: missing dependency")
screen_excludes = ("very-long-argument", "result 119")
