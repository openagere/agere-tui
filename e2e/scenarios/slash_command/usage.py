"""Session usage is available locally even without a provider account."""

from __future__ import annotations

from e2e.app_server.scenario import Timeline

timeline: Timeline = ["/usage\r"]
request_methods = {"providerAuth/read", "turn/start"}
screen_contains = (
    "Agent Statistics",
    "Session Total LLM Tokens",
    "Last Turn Tokens",
    "Cost",
)
