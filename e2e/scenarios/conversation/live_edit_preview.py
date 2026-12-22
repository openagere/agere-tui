"""Show running paths, preview completed files, then fold the group."""

from __future__ import annotations

from e2e.app_server.scenario import advance

from e2e.app_server.events import (
    _updated,
    bash_failed,
    edit_file,
    read_file,
    turn_completed,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import Timeline, advance, take_snapshot

_edit = edit_file(
    "settings.toml",
    [(3, "retries = 2", "retries = 3"), (19, "retries = 2", "retries = 3")],
    replace_all=True,
    occurrences_only=True,
)
_entry = _edit["params"]["entry"]
_entry["id"] = "edit-settings"
_result = _entry["state"]
_entry.update(generationStatus="in_progress", state={"status": "running"})
_read = read_file("limits.toml", "unrelated text", 1, entry_id="read-limits")
_read_entry = _read["params"]["entry"]
_read_result = _read_entry["state"]
_read_entry.update(generationStatus="in_progress", state={"status": "running"})

timeline: Timeline = [
    "raise retries\r",
    turn_started(),
    user_msg("raise retries"),
    _read,
    _edit,
    _updated(
        "read-limits",
        [
            {"op": "replace", "path": "/state", "value": _read_result},
            {"op": "replace", "path": "/generationStatus", "value": "completed"},
        ],
    ),
    _updated(
        "edit-settings",
        [
            {"op": "replace", "path": "/state", "value": _result},
            {"op": "replace", "path": "/generationStatus", "value": "completed"},
        ],
    ),
    bash_failed("check settings"),
    turn_completed(),
    advance(1100),
    {"release": 5},
    take_snapshot(),
    {"release": 1},
    take_snapshot(),
    {"release": 1},
    take_snapshot(),
    advance(2500),
    take_snapshot(),
    {"release": 2},
    take_snapshot(),
]

screen_contains = ("1 failed",)
screen_excludes = ("retries = 2", "retries = 3", "limits.toml", "settings.toml")
