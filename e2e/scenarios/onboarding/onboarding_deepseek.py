"""A local server goes from the theme directly to the provider key."""

from __future__ import annotations

from e2e.app_server.scenario import Timeline, take_snapshot

client_args = ("--setup",)
handshake = {
    "initialize": {"capabilities": {"optionalServices": {"account": "unavailable"}}},
    "setup/status": {
        "provider": {
            "name": "deepseek",
            "apiBase": "https://api.deepseek.com",
            "apiKeyEnvVar": "DEEPSEEK_API_KEY",
            "browserAuthAllowOriginRewrite": False,
        },
        "agereBaseUrl": "",
        "consoleBaseUrl": "",
        "activeModel": "deepseek-flash",
        "theme": "ansi-dark",
        "supportsBrowserSignIn": False,
        "hasApiKey": False,
    }
}
request_methods = {"setup/status"}
timeline: Timeline = ["\r", "\r", take_snapshot()]
screen_contains = ("Get your DeepSeek API key", "DEEPSEEK_API_KEY")
