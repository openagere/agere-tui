"""`/logout` reports when `AGERE_API_KEY` is still set in the shell environment."""

from __future__ import annotations

from e2e.app_server.scenario import Timeline

handshake = {
    "setup/logout": {
        "signedOut": False,
        "clearedOidc": False,
        "clearedApiKey": False,
        "envVarStillSet": "AGERE_API_KEY",
    }
}
request_methods = {"setup/logout"}
screen_contains = (
    "No stored credentials to clear",
    "AGERE_API_KEY",
    "unset AGERE_API_KEY",
)

timeline: Timeline = ["/logout\r"]
