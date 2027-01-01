"""A spent allowance leaves the team label visible without a PAYG gauge."""

from __future__ import annotations

from e2e.app_server.scenario import Timeline, take_snapshot

handshake = {
    "account/read": {
        "account": {
            "status": "ready",
            "plan": {"kind": "chat", "name": "TEAM", "title": "Team"},
            "planOffer": None,
            "rateLimitAction": None,
            "budget": {"usagePercentage": 100.0, "paygEnabled": True},
        }
    }
}

screen_contains = ("ctx", "agere-medium-3.5[medium] · Team")
screen_excludes = ("usage ", "PAYG Enabled",)
timeline: Timeline = [take_snapshot()]
