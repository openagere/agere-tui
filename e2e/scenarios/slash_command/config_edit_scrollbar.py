"""Drag the config choice scrollbar to reveal models beyond the first viewport."""

from __future__ import annotations

from e2e.app_server.scenario import Timeline

models = [
    {
        "name": f"model-{index}",
        "alias": f"model-{index}",
        "thinking": "off",
        "supportsImages": False,
        "displayName": f"Model {index}",
    }
    for index in range(30)
]
handshake = {
    "config/read": {"config": {"models": models}},
    "runtime/read": {"runtime": {"config": {"models": models}}},
}

screen_contains = ("Model 29",)
screen_excludes = ("Model 30", "default (currently")
timeline: Timeline = [
    "/config\r",
    "\r",
    "\x1b[<65;40;18M" * 60,
    "\x1b[<65;40;18M",
    "\x1b[<64;40;18M",
]
