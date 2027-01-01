"""A running read becomes visible while a finished child's write preview expires."""

from e2e.app_server.events import child_entry, child_history_state, read_file, write_file
from e2e.app_server.scenario import Timeline, advance
from scenarios.conversation._subagent_view import OPEN_VIEW

child = "child-session"
read = child_entry(read_file("active.rs", "", 0)["params"]["entry"], child)
read.update(generationStatus="in_progress", state={"status": "running"})
write = child_entry(write_file("saved.rs", "temporary write preview")["params"]["entry"], child)
handshake = {f"session/read#{child}": child_history_state(child, [read, write])}
request_methods = frozenset({"session/read"})
timeline: Timeline = [*OPEN_VIEW, advance(3000)]
screen_contains = ("active.rs", "saved.rs", "Reading file")
screen_excludes = ("temporary write preview",)
