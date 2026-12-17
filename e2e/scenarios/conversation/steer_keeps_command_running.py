"""A steer below a folded group whose command still runs keeps the group live and the loader on `Running command`."""

from __future__ import annotations

from e2e.app_server.events import bash, bash_started, turn_started, user_msg
from e2e.app_server.scenario import Timeline, advance, take_snapshot

# Check the last bright tick, the dim tick, and the next cycle.
env = {"AGERE_THEME": "flexoki"}
handshake = {
    "config/read": {"config": {"theme": "flexoki"}},
    "runtime/read": {"runtime": {"config": {"theme": "flexoki"}}},
}

_STEER = user_msg("do we need a PR?", entry_id="steer-1")
_STEER["params"]["entry"]["source"] = "turn_steer"

timeline: Timeline = [
    "update the flake\r",
    turn_started(),
    user_msg("update the flake"),
    bash("rg fast-resume flake.nix", "ok"),
    bash("sed -n 10,20p packages.nix", "ok"),
    bash_started("nh os build .", "running-build"),
    _STEER,
    take_snapshot(),
    advance(500),
    take_snapshot(),
    advance(100),
    take_snapshot(),
    advance(400),
    take_snapshot(),
]

screen_contains = ("\uf0c8 Running 1 command, ran 2 commands", "Running command", "nh os build .")
screen_excludes = ("Ran 3 commands", "Generating", "rg fast-resume", "packages.nix")
