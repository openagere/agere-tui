"""Running calls count every reader even when the settled summary counts distinct files."""

from e2e.app_server.events import read_file, turn_started, user_msg
from e2e.app_server.scenario import Timeline, advance, resize


def _reader(i: int):
    call = read_file("same.py", "", 0, entry_id=f"r{i}")
    call["params"]["entry"].update(
        generationStatus="in_progress", state={"status": "running", "outputText": ""}
    )
    return call


timeline: Timeline = [
    resize(24, 80),
    "run\r",
    turn_started(),
    user_msg("run"),
    read_file("done.py", "content", 1),
    *[_reader(i) for i in range(12)],
    advance(1200),
]

screen_contains = ("Read 1 file · 12 running", "+7 more running", "Running 12 tools")
