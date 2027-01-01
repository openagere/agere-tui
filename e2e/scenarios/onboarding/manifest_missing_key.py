"""A manifest naming a missing provider key opens the welcome before any chat frame."""

from __future__ import annotations

from e2e.app_server.scenario import Timeline

# The harness exports AGERE_API_KEY=fake-key, but the manifest names the
# provider's own key, which is absent: the probe is negative and the pre-loop
# round paints the welcome screen while the boot asks setup/status.
env = {"E2E_MANIFEST_API_KEY": ""}
home_files = {
    "credentials-manifest.toml": (
        'version = 1\nprovider = "acme"\napi_key_env_var = "E2E_MANIFEST_API_KEY"\n'
    )
}
handshake = {
    "setup/status": {
        "provider": {
            "name": "acme",
            "apiBase": "https://acme.example/v1",
            "apiKeyEnvVar": "E2E_MANIFEST_API_KEY",
            "browserAuthBaseUrl": "https://acme.example",
            "browserAuthApiBaseUrl": "https://acme.example/api",
            "browserAuthAllowOriginRewrite": False,
        },
        "consoleBaseUrl": "https://acme.example",
        "agereBaseUrl": "https://acme.example",
        "activeModel": "acme-small",
        "theme": "ansi-dark",
        "supportsBrowserSignIn": False,
        "hasApiKey": False,
    }
}
request_methods = {"initialize", "setup/status", "session/start"}
screen_contains = ("Welcome",)
timeline: Timeline = []
