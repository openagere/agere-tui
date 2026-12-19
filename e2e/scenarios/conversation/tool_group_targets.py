"""Show distinct read targets and the latest structured search on the active group."""

from e2e.app_server.events import _added, _entry, read_file, turn_started, user_msg
from e2e.app_server.scenario import Timeline, take_snapshot

timeline: Timeline = [
    "inspect sources\r",
    turn_started(),
    user_msg("inspect sources"),
    *(read_file(path, "line", 1) for path in ("a/mod.rs", "a/mod.rs", "b/mod.rs", "ui/view.rs", "ui/lib.rs")),
    _added(_entry(
        "effect",
        detail={"kind": "file_search", "input": {"pattern": "preview_tool", "path": "src"}},
        state={"status": "completed", "output": {"matches": ""}},
    )),
    take_snapshot(),
]

screen_contains = ("a/mod.rs", "b/mod.rs", "view.rs +1", "preview_tool in src")
