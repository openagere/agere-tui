"""A key that bypasses the user's Agere plan gets a switch offer under the banner on every start."""

from __future__ import annotations

from e2e.app_server.scenario import Action, Timeline, take_snapshot

_URL = "https://chat.agere.ai/code/extensions?focus=key"

handshake = {
    "account/read": {
        "account": {
            "status": "ready",
            "plan": {"kind": "api", "name": "FREE", "title": "Free"},
            "planOffer": {"kind": "switch_api_key", "url": _URL},
            "rateLimitAction": None,
        }
    }
}

screen_contains = (
    "· Free",
    "You have Agere Pro, but this API key (AGERE_API_KEY from your shell environment) does not use it.",
    "AGERE_API_KEY in your shell environment overrides any saved sign-in or key.",
)
expected_actions = [Action("open_url", _URL)]

# The offer's `Agere Pro API key` link wraps onto row 11 starting at column 3.
_CLICK = "\x1b[<0;5;11M\x1b[<0;5;11m"

# The offer mounts after startup; typing settles it before the snapshot.
timeline: Timeline = ["x", take_snapshot(), _CLICK]
