# AGENTS.md — agere

A vendor-neutral terminal UI for coding agents, written in Rust with Ratatui and split into a 5-crate Cargo workspace (`REFACTOR_PLAN.md`). It is a thin client: it drives an agent over the ATP / app-server JSON-RPC protocol and never runs agent logic itself.

```txt
agere-tui             Binaries (`agere-tui` / `agere-tui-replay`), CLI, `agents.toml`, legacy TUI adapter & `--mock-server`
agere-tui-ui          Ratatui rendering layer (`Renderer`), neutral white-label `Theme`, declarative UI widgets, optional `voice`
agere-tui-core        Pure application state (`Store`, `Action -> reduce -> Vec<Effect>`, `geom`, `SharingState`, `Catalog`/`Form`/`Panel`/`Notice`) — zero `ratatui`/`crossterm`
agere-client          Transports (`stdio`/`--connect`/`inproc`/`replay`), request multiplexing, callback routing
agere-protocol        ATP wire types (`Branding`, `Capabilities`, `AtpHello*`, declarative UI primitives) & pure text/JSON helpers — zero `tokio`
```

## Crate rules

- A crate depends only on the crates below it in the list above. `make check_deps` (`scripts/check_crate_deps.py`) fails on any other edge, and enforces zero `tokio` in `agere-protocol` / `agere-client --no-default-features`, zero `ratatui`/`crossterm` outside `agere-tui-ui` and `agere-tui`, and zero `sentry` workspace-wide.
- `agere-tui` re-exports `agere-client` / `agere-protocol` modules under the paths the migrated application code already uses (`crate::server::*`, `crate::clock`, `crate::utils::text`, `crate::credentials::dotenv`), while new pure state and UI widgets live in `agere-tui-core` and `agere-tui-ui`. New code in a lower crate refers to another crate by its `agere_` name, never through `agere-tui`.

## Rules

- Do not modify code to make tests pass, modify code to fix code, and it should fix test, fix user and code first.
- Aim for very good performance: startup, typing, scrolling and pickers must stay responsive in long sessions.
- Aim for simplicity and low number of lines, this is very important
- Server-owned behavior (session, config and persistence, tools, network) belongs behind an app-server method or notification; the client only renders it. Never duplicate server logic in Rust.
- Gate a command on a runtime flag with `Feature` and `.requires(...)` in `crates/agere-tui/src/commands/commands.rs` (see `Feature::PrMonitoring`), not a process-global static.
- Add protocol types only for the wire operations actually used, in `crates/agere-client/src/protocol`.
- Keep the reducer pure: `Action -> reduce -> Vec<Effect>`, with I/O only in effects.
- Spawn with `work::spawn` when the task hands a result to the event loop (the replay ack waits for it), `work::spawn_daemon` for long-lived pumps and poll loops, and `work::spawn_blocking` for blocking calls; clippy bans tokio's raw spawns.
- Read time with `clock::now`/`clock::since` for anything the user perceives (replay freezes it; scenarios advance it), or `clock::real_now` for timeouts, pacing and metrics. UI instants are `clock::UiInstant`, so the two clocks never mix. Animations tick on `clock::interval`; pacing and polling use `clock::interval_real`/`clock::sleep_real`. A daemon never drives a UI event on a machine timer: the event loop owns the UI deadline. Clippy bans `Instant::now`, `Instant::elapsed` and tokio's sleeps and intervals.
- Keep pure-logic tests in `crates/agere-tui/tests/units/<name>.rs` and register them in `tests/units.rs` so they share one integration-test binary, with a one-line `//!` doc. `units` runs in one libtest process with parallel threads, so its tests must not touch process-global state (env vars, cwd, signals, global sinks) unless serialized by a shared lock like `ENV_LOCK` in `tests/units/setup_probe.rs`. Keep tests that need process-global isolation in `tests/isolated/<name>.rs`, registered in `tests/isolated/main.rs`: one binary, run only under nextest (one process per test); helper tests the binary re-runs with `--exact` take their name from `test_name!`. Cover rendering and interaction behavior with an `e2e` scenario and golden -- see `e2e/AGENTS.md`.
- Tests must never modify the user's real `AGERE_HOME`; tests that write Agere home files must use an isolated temporary `AGERE_HOME` for their process.
- Keep code simple and modular by separating distinct responsibilities into modules; large cohesive files are allowed when splitting would hurt readability.
- No multi line comments ! Very short module docstrings
- Unit tests are welcome, but never inline in source files: no `#[cfg(test)] mod tests { ... }` blocks under `src/`. Test through the crate API from `tests/` (see the layout rule above). When a test needs private items, put it in a child module file under the module's directory (`src/foo/tests.rs` for `src/foo.rs` or `src/foo/mod.rs`), declared with `#[cfg(test)] mod tests;`.
- These rules cover the workspace's own code. `vendor/` holds third-party sources kept as upstream ships them, except the patches `vendor/crossterm/PATCHES.md` lists; read it before changing one.

## Client end-to-end scenarios

- Every user-visible change or regression fix gets a declarative scenario under `e2e/scenarios/`; write it first. When you spot a regression, make an exhaustive scenario. The fixture (`e2e/fixtures/fixture.json`) is committed and hand-maintained; there is no recorder.
- Run focused scenarios while iterating. The full gate (`make test_golden`) runs in parallel and takes well under a minute once the release binary is built, so run it before pushing.

## Golden snapshots

Committed goldens (terminal SVGs + app-server request JSON) under
`e2e/goldens/<scenario>/`, generated by the e2e harness.

- Generate all: `make store_golden`. One scenario: `uv run --no-project --with "pyte==0.8.2" --with "rich==15.0.0" python e2e/store_golden.py <scenario>`.
- Test all: `make test_golden`. One scenario: `uv run --no-project --with "pyte==0.8.2" --with "rich==15.0.0" --with pytest --with pytest-timeout python -m pytest e2e/test_golden.py -k <scenario>`. The pins matter: unpinned `pyte` and `rich` can render different SVGs.
- Each scenario stores normalized client-to-server RPCs, plus one SVG per opt-in `take_snapshot()`. `test_golden.py` also checks declared action, screen, and clipboard expectations. Prefer expectations to snapshots; see `e2e/AGENTS.md`.
- Regenerate when the TUI intentionally changes rendering; review the SVG and request diffs.
- Generate and test goldens only from an LF checkout on Linux, macOS or WSL, never from a CRLF checkout on Windows: the lock hashes raw bytes. See "Local build and test pitfalls" below.

## Running tests

Do not waste resources: when changes are focused, only run related test suites.

- From the repository root: `make build` (optimized binaries), `make test_rust` (Rust suite), `make test` (build, Rust tests, goldens), `make fmt` / `make lint` (format, clippy).
- If you only need a subset, don't run the full suite.
- Unit tests must never reach the host clipboard: the clipboard is a fail-closed port (`crates/agere-tui/src/clipboard.rs`) — `main`/the replay binary install `SystemClipboard` at process start, the `ctor` in `tests/units.rs` installs `NullClipboard`, and `copy_to_clipboard` panics when no sink is installed. An `isolated` test that can reach a copy path must install a sink; e2e keeps setting `SSH_TTY` for the real binary.
- Changes under `src/ui/`, `src/selection/`, `src/mouse*`, or to `View` in `src/app.rs` (all currently in `crates/agere-tui`) affect rendering or copy, so they are related to the goldens: run `make test_golden`.
- No pre-commit hook runs the Rust tests: run `make test` before pushing Rust changes.
- `make test_rust` runs `isolated` and the crates' own tests with cargo-nextest first, which builds every test target in one parallel pass (per-test process isolation; plain `cargo test` refuses `isolated`; a hung test fails fast via the `slow-timeout` in `.config/nextest.toml`), then `units` in-process with `cargo test --test units` (per-test processes cost ~40x more CPU there). Install the runner locally with `cargo install cargo-nextest --locked --version 0.9.146`, the version CI installs.
- The `run_server_*` and `isolated` tests spawn the binaries of the `agere-tui` and `agere-tui-replay` packages: build them first (`cargo build --bins`, as `make test_rust` does); the core crate's `build.rs` publishes their directory as `AGERE_BIN_DIR`.
- When running tests as an automated check (an agent verifying a change, a pre-push gate), pass `QUIET=1` (`make test_rust QUIET=1`, `make test QUIET=1`): nextest prints only failures and the summary, and the golden pytest run gets `-q`. Keep the full output for interactive debugging.
- When running terminal-lifecycle and golden tests in parallel, pick a worker count that fits the machine rather than a fixed `-n 10`: on CI run unconstrained (`-n auto`), locally use `-n max(cpu_threads/2 - 1, 1)`.

## Version bumps

The steps for a bump, and what a bump does and does not move.

- The number lives in exactly one place: `version` under `[workspace.package]` in the root `Cargo.toml`. Every crate takes `version.workspace = true` (`bridges/agere-vibe-bridge` keeps its own 0.1.0) and every use reads `env!("CARGO_PKG_VERSION")`, so no source, doc or test spells it out. `grep -rn '"X\.Y\.Z"' --exclude-dir=target --exclude-dir=.git --exclude-dir=goldens .` (the old number) should list `Cargo.toml` and its five `Cargo.lock` entries and nothing else; a file outside those two means something hardcoded the version, and that file is what to fix before bumping.
- `Cargo.lock` carries the five workspace packages and follows the manifest on the next build, so rebuild before committing and land both files in one `chore: bump version to X` commit. A build in WSL updates the Linux clone's lock: copy it back to the Windows checkout rather than editing it by hand.
- Goldens must not move. The welcome banner prints the version the app server reports in the handshake, not the client's, and the fixture reports `0.0.0-eval`; `requests.json` normalizes `clientInfo.version` to `<client-version>`. So a bump leaves every SVG and request untouched — if one changes, something else in the tree changed and the bump is not the cause.
- Prove it before pushing: in the LF clone (`make build_test`, then `make test_golden QUIET=1`), expect 1588 passed and the 19 documented `docs/architecture.md` A14 skips, with `Cargo.lock` the only modified file afterwards.
- Sync the WSL clone with git (`git fetch /mnt/<drive>/Github/agere-tui +main:refs/remotes/win/main` then `git reset --hard win/main`), never with rsync: rsync copies the Windows checkout's CRLF bytes over the LF files and breaks the `goldens.lock` hashes.
- A bump does not install itself. `agere` runs whatever `AGERE_TUI_BIN` names (on this machine `D:\Dev\rust\cargo-target\release\agere-tui.exe`), so the installed binary keeps reporting the old version until the release build is rebuilt and swapped in; the in-use file cannot be overwritten, rename it aside first (see the pitfalls below). Already running sessions keep the code they started with.

## Local build and test pitfalls (Windows + WSL)

Learned the hard way on a Windows machine with WSL; check this list before diagnosing a "broken" build or test run.

- **Goldens are POSIX-only.** `e2e/pty/capture.py` imports `fcntl`, so `test_golden.py` cannot even be collected on native Windows (`ModuleNotFoundError: fcntl`). `make test_rust` runs fine on Windows; run `make test_golden`, `make store_golden` and `make test` in WSL, macOS or Linux.
- **Line endings: goldens and `goldens.lock` need an LF checkout.** `e2e/goldens.lock` stores one hash per golden computed over the raw file bytes. A Windows checkout with `core.autocrlf=true` rewrites every golden to CRLF, so `test_golden_lock_is_current` fails with "goldens.lock is stale" for every scenario even though `test_matches_golden` passes (the SVG/request comparison tolerates CRLF, the byte hash does not). Never run `store_golden.py --lock` from a CRLF checkout: it bakes CRLF hashes into the lock. In WSL, clone the repository into the Linux filesystem (`git clone /mnt/<drive>/Github/agere-tui ~/agere-tui`), keep `core.autocrlf` unset there, and run goldens from that clone; `git ls-files --eol e2e/goldens/<scenario>/requests.json` must print `w/lf`. Building on `/mnt/<drive>` is also several times slower than on the Linux filesystem.
- **Missing binaries make goldens skip, not fail.** `test_matches_golden` requires both `target/release/agere-tui` and `target/release/agere-tui-replay` (or both under `target/debug`) in the checkout it runs from; if either is missing it reports `Client binary missing (run `make build_test`)` as a skip. A golden run that finishes in seconds with a huge skip count has tested nothing. The only skips a healthy run may show are the documented `docs/architecture.md` A14 ones (19 today); any other skip reason is a problem.
- **`CARGO_TARGET_DIR` hides binaries from the harness.** The harness looks only at `<checkout>/target/{release,debug}`. A global `CARGO_TARGET_DIR` on the machine (this Windows setup points it at `D:\Dev\rust\cargo-target`) makes every build succeed while the harness finds nothing. Build with a private target dir and copy both binaries into `target/release/`, or unset the variable for the build the goldens consume. Keep Windows and Linux artifacts in separate target dirs; never share one `target/` between the two.
- **Limit cargo parallelism when memory is tight.** The default `-j` equals the logical CPU count. With roughly 10 GB of commit headroom left on the machine, 16 parallel `rustc` processes exhaust the Windows commit limit, and the failures are misleading: the log notes show `failed to mmap file ...: 页面文件太小，无法完成操作 (os error 1455)`, surfaced as `crate X required to be available in rlib format, but was not found in this form` and `E0463: can't find crate for agere_tui`, for a different set of crates on every run. That signature is memory exhaustion, not a stale cache and not rust-analyzer: rebuild with `-j 3` (or `CARGO_BUILD_JOBS=3`; `-j 4` inside WSL) and search the full log for `os error` before blaming anything else.
- **`make` is not on PATH in Git Bash on Windows.** Run the `make` targets from WSL, or run the underlying commands directly: `cargo build --release --no-default-features`, `cargo nextest run --no-default-features -E 'not binary(units)'`, `cargo test --no-default-features -p agere-tui --test units`, then `GOLDEN_CMD` from the Makefile. WSL installs the pinned toolchain from `rust-toolchain.toml` on the first `cargo` invocation, which needs network access.
- **A failing package index breaks `GOLDEN_CMD`.** `uv run --with` resolves `pyte` and `rich` at run time; an index that answers 403 (seen with `pypi.tuna.tsinghua.edu.cn` configured in `%APPDATA%\uv\uv.toml` on Windows) fails with "pyte was not found in the package registry". Retry the command with `--index-url https://pypi.org/simple`. `--offline` only works when every transitive wheel is already cached. Windows and WSL have separate uv configurations.
- **Running the gate in the background (agents).** Poll the process for an explicit end marker (`### EXIT`, the pytest `passed|failed` summary line) and grep the whole log for `os error`, `FAILED` and `exited with code`; never conclude from a "running" status or from the last lines of a truncated page. Report a failure as soon as it is seen.

## other guidelines

- Colors are defined only in `crates/agere-tui/src/ui/theme/` (fixed brand colors in `ui/theme/fixed.rs`); never write a color literal elsewhere
- Keyboard navigation, list scrolling, searchable lists and selection highlights follow the conventions the existing widgets implement; copy them rather than inventing new ones.
- A new command, shortcut or setting users would not find on their own gets a tip in `CATALOG` (`crates/agere-tui/src/user_hints/catalog.rs`), behind a `Gate` when a flag or setting hides the feature; renaming or removing the feature updates its tip.
- Commit trailers name the project address: `Co-Authored-By: Agere <agere@openagere.com>`, never `agere@mistral.ai`.
