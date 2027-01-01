"""An older page links completed, cancelled and failed results to their spawns."""

from e2e.app_server.events import agent_result, subagent
from e2e.app_server.scenario import Timeline

spawns = []
results = []
for name in ("completed", "cancelled", "failed"):
    spawn = subagent(name, tool_name="agents.spawn")["params"]["entry"]
    spawn["detail"]["childSessionId"] = name
    spawns.append(spawn)
    result = agent_result(name, output="hidden answer", message="reason", agent_name=f"agent-{name}")["params"]["entry"]
    result["childSessionId"] = name
    results.append(result)

handshake = {
    "session/resume": {"state": {"history": results, "historyBeforeCursor": "results"}},
    "session/history/list": {"items": spawns, "nextCursor": None},
}
client_args = ("-c",)
request_methods = {"session/history/list"}
timeline: Timeline = ["\x1b[H"]
screen_contains = ("Started 3 agents", "1 completed", "1 failed", "1 cancelled", "agent-failed failed")
screen_excludes = ("hidden answer",)
