"""A file explicitly closed while running stays closed on completion."""

from copy import deepcopy

from e2e.app_server.events import bash_completed, turn_started, user_msg, write_file
from e2e.app_server.scenario import Timeline, advance

write = write_file("note.txt", "finished body")
entry = write["params"]["entry"]
done = bash_completed(entry["id"], "write")
done["params"]["patch"][0]["value"] = deepcopy(entry["state"])
entry.update(generationStatus="in_progress", state={"status": "running", "outputText": "pending"})
timeline: Timeline = [
    "write\r", turn_started(), user_msg("write"), write, done, {"release": 4}, advance(500),
    "\x0f", "\x1b[<0;1;11M\x1b[<0;1;11m", {"release": 1}, advance(1000),
]
screen_contains = ("note.txt",)
screen_excludes = ("finished body",)
