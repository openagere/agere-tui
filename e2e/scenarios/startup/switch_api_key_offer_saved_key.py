"""A saved API key that bypasses the user's Agere plan names its saved source without a shell-override warning."""

from __future__ import annotations

from e2e.app_server.scenario import Timeline

_URL = "https://chat.agere.ai/code/extensions?focus=key"

handshake = {
    "account/read": {
        "account": {
            "status": "ready",
            "plan": {"kind": "api", "name": "FREE", "title": "Free"},
            "planOffer": {"kind": "switch_api_key", "url": _URL},
            "rateLimitAction": None,
        }
    },
    "providerAuth/read": {
        "auth": {
            "modelDisplayName": "agere-medium-3.5",
            "providerName": "agere",
            "apiBase": "https://api.agere.ai/v1",
            "authKind": "api_key",
            "apiKeyEnvVar": "AGERE_API_KEY",
            "envFilePath": "/home/e2e-user/.agere/.env",
            "sources": [{"kind": "os_keyring", "state": "in_use"}],
        }
    },
}

request_methods = {"providerAuth/read"}
screen_contains = (
    "You have Agere Pro, but this API key (saved AGERE_API_KEY from OS keyring) does not use it.",
    "To use your plan, quit and run agere --setup, then choose the recommended sign-in option.",
)
screen_excludes = ("overrides any saved sign-in",)

timeline: Timeline = ["x"]
