"""A warm launch shows the version reported by the server once the handshake settles."""

from __future__ import annotations

from e2e.app_server.scenario import Timeline
from scenarios.dangerous_directory._cache import cached_home

env = {"AGERE_HOME": cached_home(show_warning=False)}
timeline: Timeline = []
screen_contains = ("Agere v0.0.0-eval",)
