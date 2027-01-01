"""A manifest naming a present provider key starts the chat without a setup probe."""

from __future__ import annotations

from e2e.app_server.scenario import Timeline

# DEEPSEEK_API_KEY is empty, which alone would open the welcome; the manifest
# names the provider's own key, which is set, so the probe is positive and
# the chat frame paints first, with no setup/status ever sent.
env = {"DEEPSEEK_API_KEY": "", "AGERE_API_KEY": "", "E2E_MANIFEST_API_KEY": "sk-provider"}
home_files = {
    "credentials-manifest.toml": (
        'version = 1\nprovider = "acme"\napi_key_env_var = "E2E_MANIFEST_API_KEY"\n'
    )
}
request_methods = {"initialize", "setup/status", "session/start"}
screen_excludes = ("Welcome",)
timeline: Timeline = []
