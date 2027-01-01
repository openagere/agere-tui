"""A wait in the same group preserves the state of the started agents."""

from e2e.app_server.events import subagent_wait_completed, subagent_wait_started
from e2e.app_server.scenario import Timeline
from scenarios.conversation.subagent_spawn_activity import timeline as spawn

timeline: Timeline = [*spawn, subagent_wait_started(), subagent_wait_completed("ok")]
screen_contains = ("Started 2 agents · 1 running · 1 completed", "called 1 tool")
screen_excludes = ("Ran 2 subagents",)
