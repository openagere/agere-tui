"""`/whoami` names the CLI OIDC session as the credential source when it replaces the API key."""

from __future__ import annotations

from e2e.app_server.scenario import Timeline

timeline: Timeline = ["/whoami\r"]

request_methods = {"providerAuth/read"}
screen_contains = ("Credential source (AGERE_API_KEY): CLI OIDC session",)

handshake = {
    "providerAuth/read": {
        "auth": {
            "modelDisplayName": "agere-medium-3.5",
            "providerName": "agere",
            "apiBase": "https://api.agere.ai/v1",
            "authKind": "api_key",
            "apiKeyEnvVar": "AGERE_API_KEY",
            "envFilePath": "/home/e2e-user/.agere/.env",
            "sources": [{"kind": "cli_oidc", "state": "in_use"}],
        }
    }
}
