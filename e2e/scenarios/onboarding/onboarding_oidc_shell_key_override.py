"""`--setup` with OIDC active clarifies OIDC precedence over shell AGERE_API_KEY."""

from __future__ import annotations

from e2e.app_server.scenario import Timeline

client_args = ("--setup",)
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
        "hasApiKey": True,
        "oidcEnabled": True,
        "activeCredentialSource": "process_env",
    }
}
request_methods = {"setup/status"}
screen_contains = (
    "AGERE_API_KEY is set in your shell.",
    "Signing in to Agere AI uses OIDC",
    'If you choose "Use an',
    "the shell value still overrides it until you unset it.",
)
screen_excludes = ("overrides the key saved by setup",)

timeline: Timeline = [
    "\r",  # welcome -> theme
    "\r",  # theme -> auth method: clarifies OIDC precedence over shell key
]
