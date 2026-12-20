"""Alt+↓ scrolls a description longer than the details pane, as the wheel does."""

from __future__ import annotations

from e2e.app_server.scenario import Timeline, resize
from scenarios.slash_command._config_fixtures import field, fields_read

_LONG = " ".join(f"Sentence {index} of a long description." for index in range(1, 30))
handshake = {
    "config/fields/read": fields_read({
        **field("api_timeout", "float", 720.0),
        "description": _LONG,
    })
}

_ALT_DOWN = "\x1b[1;3B"

timeline: Timeline = [resize(20, 120), "/config\r", *[_ALT_DOWN] * 6]
screen_excludes = ("Default value",)
screen_contains = ("scroll details",)
