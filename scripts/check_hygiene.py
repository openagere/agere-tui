"""Check repository hygiene invariants and report Phase 0 refactoring metrics."""

import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CLIENT_SRC = ROOT / "crates" / "agere-client" / "src"
CRATES_DIR = ROOT / "crates"

FORBIDDEN_CLIENT_TOKENS = ("SENTRY_DSN", "CRASH_REPORT_DSN", "sentry::")
AGERE_RE = re.compile(r"AGERE_|Agere")


def check_client_isolation() -> list[str]:
    problems: list[str] = []
    for path in sorted(CLIENT_SRC.rglob("*.rs")):
        text = path.read_text()
        for token in FORBIDDEN_CLIENT_TOKENS:
            if token in text:
                rel = path.relative_to(ROOT).as_posix()
                problems.append(f"{rel}: forbidden Sentry token `{token}` in agere-client")
    return problems


def report_metrics() -> None:
    agere_files = 0
    total_files = 0
    for path in sorted(CRATES_DIR.glob("*/src/**/*.rs")):
        total_files += 1
        text = path.read_text()
        if AGERE_RE.search(text):
            agere_files += 1
    print(
        f"hygiene metrics: {total_files} src files, "
        f"{agere_files} files with AGERE_/Agere"
    )


def main() -> None:
    problems = check_client_isolation()
    report_metrics()
    if problems:
        raise SystemExit("\n".join(problems))


if __name__ == "__main__":
    main()
