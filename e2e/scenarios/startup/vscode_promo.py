"""The VS Code extension promo shows once in a VS Code-family terminal."""

from __future__ import annotations

skip = "Golden expects the VS Code extension promo, which this client does not implement; see docs/architecture.md A14."

from e2e.app_server.scenario import Action, Timeline, take_snapshot

# The promo needs a VS Code-family terminal; a fresh AGERE_HOME shows it once.
env = {"TERM_PROGRAM": "vscode"}

_URI = "vscode:extension/openagere.agere-code"
expected_actions = [Action("open_url", _URI)]

# `VS Code extension` spans one-based columns 17-33 on the promo row.
_CLICK = "\x1b[<0;20;5M\x1b[<0;20;5m"

# The promo mounts after startup; typing settles it before the snapshot.
timeline: Timeline = ["x", take_snapshot(), _CLICK, take_snapshot()]
