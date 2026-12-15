"""An editor that cannot start keeps the draft and says why."""

from __future__ import annotations

from e2e.app_server.scenario import Timeline

_CTRL_G = "\x07"

env = {"VISUAL": "agere-e2e-missing-editor --wait"}

screen_contains = ("keep my draft", "Could not open editor agere-e2e-missing-editor")

timeline: Timeline = ["keep my draft", _CTRL_G]
screen_excludes = ("✕",)
