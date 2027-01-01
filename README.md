# agere-tui

A vendor-neutral terminal UI for coding agents, speaking ATP (the Agere Terminal
Protocol). Any agent that implements part of the protocol gets the full terminal
experience: conversation, tool approvals, diffs, session management, local and
remote sharing, authentication, onboarding and telemetry.

Documentation lives in [`docs/`](docs/README.md) (written in Chinese). Start at the
index, which maps each question to the one file that answers it:

| File | Answers |
| --- | --- |
| [docs/architecture.md](docs/architecture.md) | crate layers and dependency rules, runtime topology, the data flow, which state the server owns, and how far the current code is from the target design |
| [docs/protocol.md](docs/protocol.md) | the ATP wire contract: transports, framing, handshake, 117 request methods, 28 notifications, `HistoryEntry`, JSON-Patch streaming, callbacks, errors |
| [docs/integration.md](docs/integration.md) | connecting your own agent: Tier 0 minimum, layered checklists, a verified Python example, troubleshooting |
| [docs/usage.md](docs/usage.md) | CLI flags, `AGERE_*` variables, `agents.toml`, slash commands, headless mode and exit codes |
| [docs/development.md](docs/development.md) | build, test layers, e2e scenarios and goldens, gates, where new code belongs |

The refactoring blueprint is in [REFACTOR_PLAN.md](REFACTOR_PLAN.md).

Two things the docs state up front, because they shape every reading of this repo:
`protocol::*` is the wire contract that actually runs, while `atp::*` (white-label
`Branding`, capability negotiation, declarative UI) is mostly defined but not wired;
and the running TUI is still the legacy implementation inside `agere-tui`, with
`agere-tui-core` / `agere-tui-ui` exercised only by the in-process example.

## Layout

```text
crates/
├── agere-protocol/     ATP wire types (Branding, Capabilities, AtpHello, declarative UI primitives) — zero tokio
├── agere-client/       transports (stdio / --connect / inproc / replay / wss), multiplexing, callback routing
├── agere-tui-core/     pure application state (Store, Action -> reduce -> Vec<Effect>, geom, SharingState)
├── agere-tui-ui/       Ratatui Renderer, neutral white-label Theme, declarative UI widgets, optional voice
└── agere-tui/          TUI binaries (`agere-tui`, `agere-tui-replay`), CLI, `agents.toml`, `--mock-server`
bridges/
└── agere-bridge/  standalone ATP <-> agere adapter binary
vendor/                 patched crossterm and miniaudio, see vendor/crossterm/PATCHES.md
e2e/                    terminal scenarios and golden snapshots
```

Crates may depend only downwards, in the order above; `make check_deps` checks it.
`agere-tui` re-exports the lower crates under their original module paths
(`crate::server`, `crate::clock`, `crate::utils::text`), so the application code
keeps its paths.

## Build and test

Rust 1.97.1 is pinned in `rust-toolchain.toml`. The e2e harness needs `uv`.

```sh
make build          # release build of every crate
make run            # debug build and run
make test_rust      # Rust tests (needs cargo-nextest)
make test_golden    # terminal scenarios against committed goldens
make lint_test      # format, dependency direction, clippy
```

## License

MIT, see [LICENSE](LICENSE). [NOTICE](NOTICE) lists where the migrated code and
the vendored sources come from.
