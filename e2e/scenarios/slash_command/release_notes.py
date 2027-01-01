"""`/release-notes` opens a full-screen pager over every release, newest first, and Esc closes it."""

from __future__ import annotations

skip = "Golden expects the what's-new release notes (/whatsnew, /release-notes), which this client does not implement; see docs/architecture.md A14."

import os

from e2e.app_server.config import WHATS_NEW_HISTORY_FIXTURE
from e2e.app_server.scenario import Timeline

env = {"AGERE_WHATS_NEW_DIR": os.fspath(WHATS_NEW_HISTORY_FIXTURE)}

_END = "\x1b[F"

timeline: Timeline = ["/release-notes\r", _END, "\x1b"]

screen_excludes = ("Search release notes", "/ release-notes")
