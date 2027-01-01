"""The managed hooks file is read-only."""

from __future__ import annotations

from e2e.app_server.hooks import METHODS, hook_file, listing
from e2e.app_server.scenario import Timeline
from scenarios.hooks_command._data import GUARD

handshake = {
    "hooks/list": listing(
        hook_file("managed", "/etc/agere/hooks.toml", [GUARD], editable=False)
    )
}
request_methods = METHODS
timeline: Timeline = ["/hooks\r"]
screen_contains = ("Managed", "/etc/agere/hooks.toml", "guard")
