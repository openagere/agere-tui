"""A search-expanded command without output can close by click or keyboard."""

from e2e.app_server.events import assistant_msg, bash, turn_completed, turn_started, user_msg
from e2e.app_server.scenario import Timeline, advance, resize, take_snapshot

_command = bash("bash -lc 'cd /home/" + "a" * 80 + " && myneedle --run'")
_command["params"]["entry"]["state"]["output"] = None

timeline: Timeline = [
    resize(24, 80),
    "run\r",
    turn_started(),
    user_msg("run"),
    _command,
    bash("true", "other output"),
    assistant_msg("Done."),
    turn_completed(),
    advance(3200),
    "/find myneedle\r",
    "\r",
    take_snapshot("wrapped"),
    "\x1b[<0;7;12M\x1b[<0;7;12m",
    take_snapshot("closed"),
    "/find myneedle\r",
    "\r",
    "\x18",
    "k",
    "k",
    " ",
]

screen_contains = ("▪ Ran bash", "Ran true")
screen_excludes = ("myneedle",)
