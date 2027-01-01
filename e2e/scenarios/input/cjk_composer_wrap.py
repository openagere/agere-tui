"""Mixed CJK and English natural wrapping with full-width punctuation in the composer."""

from __future__ import annotations

from e2e.app_server.events import paste
from e2e.app_server.scenario import Timeline, take_snapshot

_DRAFT = (
    "请帮我优化 agere-tui 的终端体验：支持中文与 English 混排自然换行"
    "（不拆分英文单词、不孤立标点“《》”），并修复破折号——与省略号……的宽字符对齐问题！"
)

timeline: Timeline = [
    paste(_DRAFT),
    take_snapshot("cjk_wrapped"),
]

screen_contains = ("agere-tui", "English", "宽字符对齐问题！")
