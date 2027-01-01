"""The live session offers its plugin command and binds its queued prompt."""

from e2e.app_server.scenario import Timeline, take_snapshot

handshake = {"runtime/read": {"runtime": {"pluginCommands": [
    {"name": "agy", "description": "Plan with AGY", "inputHint": "plan <task> | <task>",
     "commandId": "agy:agy", "revision": "test-revision"},
    {"name": "broken"},
]}}}
timeline: Timeline = ["/ag", take_snapshot("menu"), "y\tplan check README.md\r"]
request_methods = frozenset({"session/turn/enqueue"})
