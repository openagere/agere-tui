"""A server without capabilities gets no optional requests or prompts for reserved commands."""

from e2e.app_server.scenario import Timeline

handshake = {"initialize": {"capabilities": None}}
request_methods = {"identity/read", "account/read", "setup/logout", "telemetry/record"}
timeline: Timeline = ["/whoami\r", "/voice\r", "/logout\r"]
screen_contains = ("This service is unavailable on this server.",)
