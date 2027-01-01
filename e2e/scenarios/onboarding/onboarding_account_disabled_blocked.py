"""Disabled account service with disallowed API key setup explains the block."""

from __future__ import annotations

from e2e.app_server.scenario import Timeline, take_snapshot

client_args = ("--setup",)
exit_after_last_step = True
handshake = {
    "initialize": {"capabilities": {"optionalServices": {"account": "disabled"}}},
    "setup/status": {
        "provider": {
            "name": "agere",
            "apiBase": "https://api.agere.ai/v1",
            "apiKeyEnvVar": "AGERE_API_KEY",
            "browserAuthBaseUrl": "https://console.agere.ai",
            "browserAuthApiBaseUrl": "https://console.agere.ai/api",
            "browserAuthAllowOriginRewrite": False,
            "allowAgereApiKeySetup": False,
        },
        "agereBaseUrl": "https://chat.agere.ai",
        "consoleBaseUrl": "https://console.agere.ai",
        "activeModel": "agere-medium",
        "theme": "ansi-dark",
        "supportsBrowserSignIn": True,
        "oidcEnabled": True,
        "allowAgereApiKeySetup": False,
        "hasApiKey": False,
    },
}
request_methods = {
    "setup/status",
    "setup/store-credential",
    "setup/submit-choices",
}
screen_contains = (
    "Agere setup unavailable",
    "Account sign-in is unavailable",
    "docs/reference/configuration.md",
)
screen_excludes = (
    "chat.agere.ai/code/extensions",
    "OIDC mode requires browser sign-in",
)
timeline: Timeline = [
    "\r",
    "\r",
    "ignored-key",
    "\r",
    take_snapshot(),
    "\x03",
]
