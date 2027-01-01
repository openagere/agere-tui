"""Fail when workspace crates violate layering or pull forbidden transitive dependencies.

Uses `cargo tree -e normal` so transitive leaks (such as `tokio` leaking into
`agere-client --no-default-features`) are caught accurately per feature set.
"""

import subprocess
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]

# crate -> workspace crates it may depend on
ALLOWED = {
    "agere-protocol": set(),
    "agere-client": {"agere-protocol"},
    "agere-tui-core": {"agere-protocol", "agere-client"},
    "agere-tui-ui": {"agere-protocol", "agere-tui-core"},
    "agere-tui": {"agere-protocol", "agere-client", "agere-tui-core", "agere-tui-ui"},
}

# (crate, cargo_tree_args, forbidden_external_crates)
TRANSITIVE_FORBIDDEN = [
    (
        "agere-protocol",
        [],
        {"tokio", "ratatui", "crossterm", "sentry", "reqwest", "tokio-tungstenite"},
    ),
    (
        "agere-client",
        ["--no-default-features"],
        {"tokio", "ratatui", "crossterm", "sentry", "reqwest", "tokio-tungstenite"},
    ),
    (
        "agere-client",
        [],
        {"ratatui", "crossterm", "sentry", "reqwest", "tokio-tungstenite"},
    ),
    (
        "agere-tui-core",
        [],
        {"ratatui", "crossterm", "sentry", "reqwest", "tokio-tungstenite"},
    ),
    (
        "agere-tui-ui",
        ["--no-default-features"],
        {"sentry", "reqwest", "tokio-tungstenite"},
    ),
    (
        "agere-tui-ui",
        [],
        {"sentry", "reqwest", "tokio-tungstenite"},
    ),
    (
        "agere-tui",
        ["--no-default-features"],
        {"sentry"},
    ),
    (
        "agere-tui",
        [],
        {"sentry"},
    ),
]


def workspace_crates() -> dict[str, Path]:
    crates = {}
    for manifest in sorted((ROOT / "crates").glob("*/Cargo.toml")):
        name = tomllib.loads(manifest.read_text())["package"]["name"]
        crates[name] = manifest.parent
    return crates


def direct_workspace_deps(manifest: Path) -> set[str]:
    deps: set[str] = set()
    data = tomllib.loads(manifest.read_text())
    for section in ("dependencies", "build-dependencies", "dev-dependencies"):
        for name, spec in data.get(section, {}).items():
            if isinstance(spec, dict) and (spec.get("path") or spec.get("workspace")):
                deps.add(name)
    return deps


def transitive_deps(crate_name: str, extra_args: list[str]) -> set[str]:
    cmd = [
        "cargo",
        "tree",
        "-p",
        crate_name,
        "-e",
        "normal",
        "--prefix",
        "none",
        "--format",
        "{p}",
        *extra_args,
    ]
    out = subprocess.check_output(cmd, cwd=ROOT, text=True)
    deps: set[str] = set()
    for line in out.splitlines():
        name = line.strip().split(" ", 1)[0]
        if name and name != crate_name:
            deps.add(name)
    return deps


def main() -> None:
    crates = workspace_crates()
    problems: list[str] = []
    if set(crates) != set(ALLOWED):
        problems.append(
            f"crates {sorted(crates)} differ from the checked list {sorted(ALLOWED)}"
        )

    for name, allowed in ALLOWED.items():
        if name not in crates:
            continue
        for dep in direct_workspace_deps(crates[name] / "Cargo.toml"):
            if dep in crates and dep not in allowed:
                problems.append(
                    f"{name} depends on workspace crate {dep}, which layering forbids"
                )

    for crate_name, args, forbidden in TRANSITIVE_FORBIDDEN:
        if crate_name not in crates:
            continue
        actual = transitive_deps(crate_name, args)
        leaked = sorted(actual & forbidden)
        if leaked:
            flag_desc = " ".join(args) if args else "(default features)"
            problems.append(
                f"{crate_name} {flag_desc} transitively depends on forbidden crate(s): {', '.join(leaked)}"
            )

    if problems:
        raise SystemExit("\n".join(problems))


if __name__ == "__main__":
    main()
