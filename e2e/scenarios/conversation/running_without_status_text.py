"""A running shell call without statusText still shows Running command."""

from __future__ import annotations

from e2e.app_server.events import bash_started, turn_started, user_msg
from e2e.app_server.scenario import Timeline

_call = bash_started("cargo test", "no-status")
_call["params"]["entry"]["detail"]["display"].pop("statusText", None)

timeline: Timeline = [
    "run tests\r",
    turn_started(),
    user_msg("run tests"),
    _call,
]

screen_contains = ("Running command",)
