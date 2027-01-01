"""Rating a session with feedback enabled does not implicitly enable telemetry."""

from e2e.app_server.events import assistant_msg, turn_completed, turn_started, user_msg
from e2e.app_server.scenario import Timeline

handshake = {
    "initialize": {"capabilities": {"optionalServices": {"telemetry": "disabled"}}},
    "feedback/record": {},
    "feedback/shouldShow": {"show": True, "snoozeDurationSeconds": 604800},
}
request_methods = {"telemetry/record"}
timeline: Timeline = [
    "hi\r",
    turn_started(),
    user_msg("hi"),
    assistant_msg("Hi."),
    turn_completed(),
    {"release": 3},
    "1",
    {"release": 2},
]
