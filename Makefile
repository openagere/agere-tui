# agere-tui build and test helpers; run from the repository root.
# Extra cargo flags, e.g. CARGO_BUILD_FLAGS=--no-default-features to drop `voice`.
CARGO_BUILD_FLAGS ?=
# Cargo flags for the tested binaries: without `voice`, as CI tests it (no audio devices), so goldens compare against the same feature set.
TEST_CARGO_FLAGS ?= --no-default-features
# Set QUIET=1 for quiet test output: nextest prints only failures and the summary, and the golden pytest run gets -q.
QUIET ?=
QUIET_FLAGS = $(if $(QUIET),-q,)
NEXTEST_QUIET = $(if $(QUIET),--status-level none --final-status-level fail,)
# Parallel golden workers (override with E2E_JOBS=N; loadgroup keeps a scenario's steps on one worker).
E2E_JOBS ?= 10

# The golden snapshot pytest run, shared by `test` and `test_golden`. The pins matter: unpinned `pyte` and `rich` render different SVGs.
GOLDEN_CMD = uv run --no-project --with "pyte==0.8.2" --with "rich==15.0.0" --with pytest --with pytest-timeout --with pytest-xdist \
	python -m pytest e2e/test_golden.py -n $(E2E_JOBS) --dist loadgroup --timeout 60 $(QUIET_FLAGS)

# `make run -- --resume`: make turns the args into goals, so swallow them with no-op rules.
RUN_ARGS = $(wordlist 2,$(words $(MAKECMDGOALS)),$(MAKECMDGOALS))
ifneq ($(filter run,$(firstword $(MAKECMDGOALS))),)
$(eval $(RUN_ARGS):;@:)
endif

.PHONY: run build build_test build_debug fmt fmt_check lint lint_test check_deps check_hygiene clean test test_rust test_golden store_golden

run:            ## Debug build + run the terminal UI
	RUST_BACKTRACE=1 cargo run -p agere-tui $(CARGO_BUILD_FLAGS) -- $(RUN_ARGS)

build:          ## Optimized release build of every crate
	cargo build --release $(CARGO_BUILD_FLAGS)

build_test:     ## Release build in the test configuration, used by every test target
	cargo build --release $(TEST_CARGO_FLAGS)

build_debug:    ## Debug build in the test configuration, used by goldens when no release build exists
	cargo build --bins $(TEST_CARGO_FLAGS)

fmt:            ## Format
	cargo fmt --all

fmt_check:      ## Check formatting without writing
	cargo fmt --all --check

lint:           ## Clippy on every crate, warnings as errors
	cargo clippy --workspace --all-targets $(CARGO_BUILD_FLAGS) -- -D warnings

lint_test: fmt_check check_deps check_hygiene ## Format check, crate dependency direction, hygiene, clippy in the test configuration, with and without `voice`
	cargo clippy --workspace --all-targets $(TEST_CARGO_FLAGS) -- -D warnings
	cargo clippy --workspace --all-targets -- -D warnings

check_deps:     ## Crate dependencies follow the layering in AGENTS.md
	python3 scripts/check_crate_deps.py

check_hygiene:  ## Check crate isolation invariants and baseline refactoring metrics
	python3 scripts/check_hygiene.py

check: fmt lint ## Format + lint
	cargo check $(CARGO_BUILD_FLAGS)

clean:
	cargo clean

test_rust:      ## Rust tests: pure `units` in one libtest process, the rest via cargo-nextest
	@cargo nextest --version >/dev/null 2>&1 || { echo "cargo-nextest missing: cargo install cargo-nextest --locked --version 0.9.146"; exit 1; }
	cargo build --bins $(TEST_CARGO_FLAGS)
	cargo nextest run $(TEST_CARGO_FLAGS) -E 'not binary(units)' $(NEXTEST_QUIET)
	cargo test $(TEST_CARGO_FLAGS) -p agere-tui --test units $(QUIET_FLAGS)

test: build_test test_rust  ## Rust tests, then golden snapshots
	rm -rf e2e/goldens/_live
	$(GOLDEN_CMD)

test_golden: build_test ## Golden snapshot tests
	rm -rf e2e/goldens/_live
	$(GOLDEN_CMD)

store_golden: build_test ## Regenerate golden snapshots (all scenarios)
	uv run --no-project --with "pyte==0.8.2" --with "rich==15.0.0" python e2e/store_golden.py --all
