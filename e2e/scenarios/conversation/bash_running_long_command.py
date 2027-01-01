"""Wrapped live commands have no guide until visible output arrives."""

from __future__ import annotations

from e2e.app_server.scenario import advance

from e2e.app_server.events import (
    assistant_msg,
    bash_completed,
    bash_output_chunk,
    bash_started,
    turn_completed,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import Timeline, advance, take_snapshot

_PROMPT = "create the worktree"
_EFFECT_ID = "running-long-bash"

# The third line is wider than the 120-column terminal, so it must wrap.
_COMMAND = (
    "set -e\n"
    "cd /tmp/dashboard\n"
    'printf \'{"branch": "%s", "base_commit": "%s", "branch_created": true, '
    '"claimed_at": "%s"}\\n\' "$BRANCH" "$BASE" "$NOW" > "$CL/record.json"\n'
    'git -C "$WT/$NAME" log --oneline -1'
)

timeline: Timeline = [
    f"{_PROMPT}\r",
    turn_started(),
    user_msg(_PROMPT),
    bash_started(_COMMAND, _EFFECT_ID),
    bash_output_chunk(_EFFECT_ID, "  \n\x1b[0m\t"),
    bash_output_chunk(_EFFECT_ID, "\nworking\n"),
    bash_completed(_EFFECT_ID, _COMMAND, stdout="done"),
    assistant_msg("Done."),
    turn_completed(),
    advance(1100),
    # Turn start, the harness queue drain, the prompt, then the running call.
    {"release": 4},
    advance(200),
    take_snapshot("empty"),
    {"release": 1},
    advance(600),
    take_snapshot("blank"),
    {"release": 1},
    advance(100),
    take_snapshot("output"),
    advance(59000),
    take_snapshot("seconds"),
    advance(1000),
    take_snapshot("minutes"),
    {"release": 3},
    take_snapshot(),
]
