"""A successful spawn does not count as a child task finishing."""

from e2e.app_server.events import agent_result, child_session_updated, subagent, turn_started, user_msg
from e2e.app_server.scenario import Timeline

second = subagent("review", tool_name="agents.spawn")
second["params"]["entry"]["detail"]["childSessionId"] = "review"
timeline: Timeline = [
    "delegate\r",
    turn_started(),
    user_msg("delegate"),
    subagent("explore"),
    second,
    child_session_updated(),
    child_session_updated(child_session_id="review", name="reviewer", execution_kind="acp"),
    child_session_updated("idle"),
    agent_result("completed", output="found it"),
]
screen_contains = ("Started 2 agents · 1 running · 1 completed",)
screen_excludes = ("Ran 2 subagents",)
