"""ACP setup skips browser sign-in and OIDC when optional services are missing."""

from e2e.app_server.scenario import Timeline

client_args = ("--setup",)
env = {"AGERE_SETUP_ENTRYPOINT": "acp"}
handshake = {
    "initialize": {"capabilities": {"optionalServices": None}},
    "setup/status": {
        "provider": {
            "name": "deepseek",
            "apiBase": "https://api.deepseek.com",
            "apiKeyEnvVar": "DEEPSEEK_API_KEY",
        },
        "activeModel": "deepseek-flash",
        "supportsBrowserSignIn": True,
        "oidcEnabled": True,
        "hasApiKey": False,
    },
}
request_methods = {"initialize", "setup/status", "setup/oidc-start"}
timeline: Timeline = ["\r", "\r"]
screen_contains = ("Get your DeepSeek API key", "DEEPSEEK_API_KEY")
