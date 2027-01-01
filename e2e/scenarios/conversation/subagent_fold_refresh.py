"""A group manually closed after Ctrl+O stays closed when child history grows."""

from e2e.app_server.events import (
    assistant_msg,
    child_entry,
    child_history_state,
    child_session_updated,
    read_file,
)
from e2e.app_server.scenario import Timeline, advance
from scenarios.conversation._subagent_view import OPEN_VIEW

child = "child-session"
reads = [
    child_entry(read_file(path, "hidden output", 1)["params"]["entry"], child)
    for path in ("one.rs", "two.rs")
]
reply = child_entry(assistant_msg("Files checked.")["params"]["entry"], child)
handshake = {
    f"session/read#{child}": [
        child_history_state(child, reads),
        child_history_state(child, [*reads, reply]),
    ]
}
request_methods = frozenset({"session/read"})
timeline: Timeline = [
    *OPEN_VIEW[:7],
    child_session_updated(total_tokens=12),
    {"release": 7},
    *OPEN_VIEW[8:],
    advance(1000),
    "\x0f",
    "\x1b[<0;1;11M\x1b[<0;1;11m",
    {"release": 1},
]
screen_contains = ("Read 2 files", "Files checked.")
screen_excludes = ("one.rs", "two.rs", "hidden output")
