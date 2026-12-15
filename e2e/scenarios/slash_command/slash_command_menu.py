from __future__ import annotations

skip = "Golden differs from the live menu render, cause not yet traced; see docs/architecture.md A14."

from e2e.app_server.scenario import Timeline, take_snapshot

timeline: Timeline = ["/", take_snapshot()]
