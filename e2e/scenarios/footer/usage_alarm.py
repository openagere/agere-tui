"""An exhausted allowance adds no alarm to the footer."""

from __future__ import annotations

import copy

from e2e.app_server.scenario import Timeline, take_snapshot
from scenarios.footer.usage_gauge import handshake as _base

handshake = copy.deepcopy(_base)
handshake["account/read"]["account"]["budget"] = {
    "usagePercentage": 100.0,
    "paygEnabled": False,
}

timeline: Timeline = [take_snapshot()]
screen_contains = ("ctx        0/600k",)
screen_excludes = ("usage ", "paused", "PAYG")
