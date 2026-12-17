"""A sent multiline prompt uses the light theme across the row without a rule."""

from e2e.app_server.events import assistant_msg, paste, turn_completed, turn_started, user_msg
from e2e.app_server.scenario import Timeline, take_snapshot

env = {"AGERE_THEME": "agere-light"}
handshake = {
    "config/read": {"config": {"theme": "agere-light"}},
    "runtime/read": {"runtime": {"config": {"theme": "agere-light"}}},
}

_prompt = "Review the changes.\n\n请列出测试结果。"
timeline: Timeline = [
    paste(_prompt) + "\r",
    turn_started(),
    user_msg(_prompt),
    assistant_msg("All checks passed."),
    turn_completed(),
    take_snapshot(),
]
