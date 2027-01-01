"""`/data-retention` link under the `/release-notes` modal is no terminal hyperlink, like its click."""

from __future__ import annotations

skip = "Golden expects the what's-new release notes (/whatsnew, /release-notes), which this client does not implement; see docs/architecture.md A14."

import os

from e2e.app_server.config import WHATS_NEW_HISTORY_FIXTURE
from e2e.app_server.scenario import Timeline

env = {"AGERE_WHATS_NEW_DIR": os.fspath(WHATS_NEW_HISTORY_FIXTURE)}

timeline: Timeline = ["/data-retention\r", "/release-notes\r"]

screen_contains = ("Release notes",)
screen_hyperlinks = ()
