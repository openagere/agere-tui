"""Folding an expanded edit group restores the automatic file preview limit."""

from e2e.app_server.events import turn_started, user_msg, write_file
from e2e.app_server.scenario import Timeline, advance, resize

timeline: Timeline = [
    resize(120, 100), "write\r", turn_started(), user_msg("write"),
    write_file("one.txt", "first result"),
    write_file("two.txt", "\n".join(f"output {n}" for n in range(55))),
    advance(1000), "\x0f", "\x1b[<0;1;11M\x1b[<0;1;11m",
]
screen_contains = ("Wrote 2 files", "lines omitted")
screen_excludes = ("first result", "output 25")
