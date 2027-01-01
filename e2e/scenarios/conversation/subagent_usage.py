"""The footer and usage panel follow the selected child and return to the main session."""

from __future__ import annotations

import json

from e2e.app_server.config import COLUMNS, FIXTURE_PATH, ROWS
from e2e.app_server.events import child_session, child_history_state
from e2e.app_server.scenario import Timeline, take_snapshot

_saved = json.loads(FIXTURE_PATH.read_text())["handshake"]["session/resume"]
_saved["state"]["childSessions"] = [
    child_session("idle", child_session_id="child-1", name="first", created_at=1),
    child_session("idle", child_session_id="child-2", name="second", created_at=2),
]
for child, prompt, cached, output in zip(
    _saved["state"]["childSessions"], (12300, 45600), (9840, 22800), (100, 200)
):
    child["tokenUsage"] = {
        "inputTokens": prompt, "cachedInputTokens": cached,
        "outputTokens": output, "totalTokens": prompt + output,
    }
handshake = {
    "session/resume": _saved,
    "runtime/read": {"runtime": {"stats": {
        "sessionPromptTokens": 90000, "sessionCachedTokens": 45000,
        "sessionCompletionTokens": 500, "contextTokens": 0,
    }}},
    "session/read#child-1": child_history_state("child-1", []),
    "session/read#child-2": child_history_state("child-2", []),
}
client_args = ("--resume", "00000000-0000-4000-8000-000000000003")


def click_used(count: str, rate: str) -> str:
    right = f"used {count} {rate} · ctx       0/600k"
    x = COLUMNS - len(right) + 2
    return f"\x1b[<0;{x};{ROWS}M\x1b[<0;{x};{ROWS}m"


timeline: Timeline = [
    "\x18", "\x1b[B", "\r", "\x1b[B", "\r",
    take_snapshot(),
    click_used("12.3K", "80%"), take_snapshot(), "\x1b",
    "\x1b[B", "\r", take_snapshot(),
    click_used("45.6K", "50%"), take_snapshot(), "\x1b",
    "\x1b", take_snapshot(),
]
screen_contains = ("used 90K 50%",)
