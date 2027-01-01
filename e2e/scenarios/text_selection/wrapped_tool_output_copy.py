"""Tool output and diff rows wrapped at the terminal width copy as their source lines."""

from __future__ import annotations

from e2e.app_server.events import (
    assistant_msg,
    bash,
    edit_file,
    turn_completed,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import Timeline, advance

env = {"SSH_TTY": "/dev/pts/0"}

_PROMPT = "run and edit"
_STDOUT = (
    "stdout line long enough to wrap inside the bordered tool result, so the copy must"
    " rejoin it into the single line the command printed"
)
_OLD = "short = 1\n"
_NEW = (
    "long = 'a diff line long enough to wrap under its line-number gutter, which the copy"
    " rejoins into the one source line it is'\n"
)

# Ctrl+O unfolds the command and the edit; the stdout starts on row 12, the diff ends on row 18.
_EXPAND_ALL = "\x0f"
# Drag from the stdout's first letter, two cells in, to the end of the wrapped diff row.
_SELECT = "\x1b[<0;3;12M\x1b[<32;120;18M\x1b[<0;120;18m"
# Each wrapped source line comes back whole, with no row break or hang indent.
clipboard_contains = (_STDOUT, _NEW.strip())

timeline: Timeline = [
    f"{_PROMPT}\r",
    turn_started(),
    user_msg(_PROMPT),
    bash("echo long", _STDOUT),
    edit_file("notes.py", [(1, _OLD, _NEW)]),
    assistant_msg("Done."),
    turn_completed(),
    advance(2500),
    _EXPAND_ALL,
    _SELECT,
]
