"""Java, SQL and unlabelled fences retain formatting without a frame."""

from __future__ import annotations

from e2e.app_server.events import assistant_msg, turn_completed, turn_started, user_msg
from e2e.app_server.scenario import Timeline, take_snapshot

_ANSWER = "\n".join([
    "Java example",
    "```java",
    "class Hello {",
    '    String name = "world";',
    "}",
    "```",
    "",
    "SQL example",
    "```sql",
    "SELECT name",
    "FROM users",
    "WHERE active = true;",
    "```",
    "",
    "```",
    "plain text",
    "```",
])

timeline: Timeline = [
    "Show examples\r",
    turn_started(),
    user_msg("Show examples"),
    assistant_msg(_ANSWER),
    turn_completed(),
    take_snapshot(),
]
screen_contains = ("class Hello", "SELECT name", "WHERE active", "plain text")
screen_excludes = ("┌─ java", "┌─ sql", "│ class Hello")
