"""ACP execute calls fold together after the last command's output preview expires."""

from e2e.app_server.events import bash, child_entry, child_history_state
from e2e.app_server.scenario import Timeline, advance
from scenarios.conversation._acp import CHILD_SESSION_ID, OPEN_ACP


def execute(command: str, call_id: str) -> dict:
    entry = child_entry(bash(command)["params"]["entry"], CHILD_SESSION_ID)
    entry["detail"]["toolName"] = "shell"
    entry["toolCallId"] = call_id
    entry["state"].pop("output")
    entry["state"]["outputText"] = "command output"
    return entry


history = [execute("git status", "c1"), execute("git log", "c2")]
handshake = {f"session/read#{CHILD_SESSION_ID}": child_history_state(CHILD_SESSION_ID, history)}
request_methods = frozenset({"session/read"})
timeline: Timeline = [*OPEN_ACP, advance(2500)]
screen_contains = ("Viewing Agy", "Ran 2 shell commands")
screen_excludes = ("git status", "git log", "command output")
