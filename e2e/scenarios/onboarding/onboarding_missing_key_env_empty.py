"""An empty env key defers to the boot's `setup/status`; the wizard overlaps it."""

from __future__ import annotations

from e2e.app_server.scenario import Timeline, take_snapshot

# The harness exports DEEPSEEK_API_KEY=fake-key; an empty override turns the
# local probe negative, so the wizard's pre-loop round opens the welcome
# screen BEFORE any spawn and overlaps the boot behind it (the flow's
# welcome gate holds every choice until the status seeds it). The pinned
# answer says the key is missing, so the wizard completes on the SAME
# already-initialized child — one spawn and one initialize for the whole
# run (pinned by the initialize request below) — and the retried
# handshake's session/start reaches Ready on the same connection.
env = {"DEEPSEEK_API_KEY": "", "AGERE_API_KEY": ""}
handshake = {
    "setup/status": {
        "provider": {
            "name": "agere",
            "apiBase": "https://api.agere.ai/v1",
            "apiKeyEnvVar": "AGERE_API_KEY",
            "browserAuthBaseUrl": "https://console.agere.ai",
            "browserAuthApiBaseUrl": "https://console.agere.ai/api",
            "browserAuthAllowOriginRewrite": False,
        },
        "consoleBaseUrl": "https://console.agere.ai",
        "agereBaseUrl": "https://chat.agere.ai",
        "activeModel": "agere-medium-3.5",
        "theme": "ansi-dark",
        "supportsBrowserSignIn": True,
        "hasApiKey": False,
    }
}
request_methods = {
    "initialize",
    "setup/status",
    "setup/store-credential",
    "setup/submit-choices",
    "session/start",
}

timeline: Timeline = [
    "\r",
    take_snapshot(),  # welcome -> theme
    "\r",
    take_snapshot(),  # theme -> auth method
    "\x1b[B\r",
    take_snapshot(),  # auth: Use an API key -> api key screen
    "test-key-123",
    take_snapshot(),  # the masked card fills and validates
    "\r",
    take_snapshot(),  # submit: the retried handshake reaches a fresh Ready
]
