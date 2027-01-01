"""Choosing "Update now" streams uv's output, then a successful upgrade prints the result and exits."""

from __future__ import annotations

skip = "Golden expects the update prompt and progress flow, which this client does not implement; see docs/architecture.md A14."

import atexit
import os
from pathlib import Path
import shutil
import tempfile

from e2e.app_server.config import MINIMAL_HOME_CONFIG, REPLAY_NOW_MS, WHATS_NEW_FIXTURE
from e2e.app_server.scenario import Timeline

_home = tempfile.mkdtemp(prefix="e2e_update_progress_success_")
atexit.register(shutil.rmtree, _home, True)
Path(_home, "config.toml").write_text(MINIMAL_HOME_CONFIG)
Path(_home, "cache.toml").write_text(
    "[update_cache]\n"
    'latest_version = "99.0.0"\n'
    f"stored_at_timestamp = {REPLAY_NOW_MS // 1000}\n"
    'seen_whats_new_version = "0.0.0"\n'
)

# A stand-in uv that downloads, upgrades and exits 0; brew fails, as with no brew install.
_bin = Path(_home, "bin")
_bin.mkdir()
_uv = _bin / "uv"
_uv.write_text(
    "#!/bin/sh\n"
    '[ "$3" = agere ] || exit 1\n'
    "echo 'Downloading agere (1.0MiB)' >&2\n"
    "echo ' Downloaded agere' >&2\n"
    "echo 'Updated agere v0.0.0 -> v99.0.0' >&2\n"
    "echo ' - agere==0.0.0' >&2\n"
    "echo ' + agere==99.0.0' >&2\n"
)
_brew = _bin / "brew"
_brew.write_text(
    "#!/bin/sh\necho 'Error: No available formula with the name \"agere\".' >&2\nexit 1\n"
)
for _script in (_uv, _brew):
    _script.chmod(0o755)

env = {
    "AGERE_HOME": _home,
    "AGERE_WHATS_NEW_DIR": os.fspath(WHATS_NEW_FIXTURE),
    "PATH": f"{_bin}{os.pathsep}{os.environ['PATH']}",
}

exit_after_last_step = True
timeline: Timeline = ["\r"]

exit_output_contains = ("Agere was updated from", "to 99.0.0.")
