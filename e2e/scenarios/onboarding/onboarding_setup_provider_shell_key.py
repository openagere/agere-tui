"""`--setup`'s provider choice warns with the chosen provider's shell key, never the seeded one's."""

from __future__ import annotations

from e2e.app_server.scenario import Timeline, take_snapshot

client_args = ("--setup",)
_AGERE = {
    "name": "agere",
    "apiBase": "https://api.agere.ai/v1",
    "apiKeyEnvVar": "AGERE_API_KEY",
    "browserAuthBaseUrl": "https://console.agere.ai",
    "browserAuthApiBaseUrl": "https://console.agere.ai/api",
    "browserAuthAllowOriginRewrite": False,
}
handshake = {
    "setup/status": {
        "provider": {
            "name": "litellm-anthropic",
            "apiBase": "http://localhost:4000/v1",
            "apiKeyEnvVar": "LITELLM_API_KEY",
            "browserAuthBaseUrl": None,
            "browserAuthApiBaseUrl": None,
            "browserAuthAllowOriginRewrite": False,
        },
        "consoleBaseUrl": "https://console.agere.ai",
        "agereBaseUrl": "https://chat.agere.ai",
        "activeModel": "litellm-gpt",
        "theme": "ansi-dark",
        "supportsBrowserSignIn": False,
        "hasApiKey": False,
        "agereProvider": _AGERE,
        # The seeded provider's shell key, and the offered Agere one's.
        "activeCredentialSource": "process_env",
        "agereActiveCredentialSource": "process_env",
    }
}
request_methods = {"setup/status"}
screen_contains = ("LITELLM_API_KEY is set in your shell",)

timeline: Timeline = [
    "\r",
    take_snapshot(),  # welcome -> theme
    "\r",
    take_snapshot(),  # theme -> provider choice
    "\r",
    take_snapshot(),  # Agere AI -> auth method: the Agere shell-key warning shows
    "\x1b",
    take_snapshot(),  # back to the provider choice
    "\x1b[B\r",
    take_snapshot(),  # Set up litellm-anthropic -> its API key screen, its own warning
]
