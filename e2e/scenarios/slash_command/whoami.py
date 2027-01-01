from __future__ import annotations

from e2e.app_server.scenario import Timeline

timeline: Timeline = ["/whoami\r"]

request_methods = {"providerAuth/read"}
screen_contains = (
    "Who am I",
    "No Agere account information is available.",
    "Credential source (AGERE_API_KEY): Process environment",
)
