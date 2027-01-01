"""`/whatsnew` opens the release notes; `/` then typing keeps only the matching releases."""

from __future__ import annotations

skip = "Golden expects the what's-new release notes (/whatsnew, /release-notes), which this client does not implement; see docs/architecture.md A14."

import os

from e2e.app_server.config import WHATS_NEW_HISTORY_FIXTURE
from e2e.app_server.scenario import Timeline

env = {"AGERE_WHATS_NEW_DIR": os.fspath(WHATS_NEW_HISTORY_FIXTURE)}

timeline: Timeline = ["/whatsnew\r", "/teleport", "\x1b", "/zzz"]

screen_contains = ("No release notes match your search.",)
