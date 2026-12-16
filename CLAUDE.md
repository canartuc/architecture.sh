# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this is

architecture.sh (executable `archsh`, crate `archsh`) is a Rust terminal app for macOS Apple Silicon. Ratatui and Crossterm render it, and its state lives in local SQLite. A user describes a feature, and an architect (the installed `claude` or `codex` CLI) proposes an architecture and an assignment plan. The user reviews and explicitly approves one exact revision. A deterministic scheduler then dispatches worker turns into isolated Git worktrees. Workers can message each other over a scoped local transport. The app never merges or pushes.

Read `README.md` for user-facing behavior, `docs/workflow.md` for implemented behavior and limits, and `DESIGN.md` for design targets and invariants. `CODEX-PROMPT.md` is the original (gitignored) build brief. It also states the license and packaging requirements.

## Commands

The CI gates are in `.github/workflows/check.yml` and `docs/testing.md`:

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
shellcheck install.sh scripts/*.sh
ARCHSH_HOME="$PWD/target/unit-home" cargo test --locked      # Rust unit tests
scripts/coverage.sh --require-100       # instrumented build + unit tests + all Python e2e suites; 100% line gate
scripts/coverage.sh --unit              # unit tests only, with coverage
node --test --experimental-test-coverage --test-coverage-include=src/ui/terminal.js \
  --test-coverage-lines=100 --test-coverage-functions=100 --test-coverage-branches=100 tests/terminal-font.mjs
PATH="$PWD/target/qa-tools/bin:$PATH" scripts/check-demo.sh   # Python interaction study in demo/ (needs coverage.py in target/qa-tools venv)
scripts/package.sh                      # release build + dist/ archives (must be reproducible: CI packages twice and compares SHA256SUMS)
python3 tests/installer.py
ARCHSH_EXE="$PWD/target/release/archsh" python3 scripts/gallery.py --check && python3 tests/gallery.py   # needs Chrome
python3 scripts/verify-release.py
python3 scripts/bench.py
```

- Single Rust test: `ARCHSH_HOME="$PWD/target/unit-home" cargo test --locked <name_substring>`. Always set `ARCHSH_HOME`, which redirects the state dir (`store::home()`, default `~/Library/Application Support/architecture.sh`), so tests don't touch real user state.
- The Python suites (`tests/e2e.py`, `export_case.py`, `terminal.py`, `commands.py`, `transitions.py`) are standalone scripts that drive the compiled binary. Build first (`cargo build --locked`), then run one with `python3 tests/terminal.py`. They read `ARCHSH_EXE` (default `target/debug/archsh`) and use fake provider CLIs (`tests/fake_cli.py`) on a temporary PATH with disposable Git repos. `terminal.py` needs tmux.
- Run the app offline with `cargo run -- demo --question`. No Git, network or provider is needed.
- Never run real provider calls unattended. `scripts/live-smoke.sh --use-subscription claude|codex` consumes quota and needs the user's go-ahead.

The coverage gate is 100% of Rust source lines, test modules included, counted across the app binary and the unit-test binary by `scripts/count.py`. New code must be exercised by unit tests or the Python suites, or CI fails. The count is per line, so a failure arm on its own line (the message of a multi-line `ensure!`, an `if` inside a multi-line `format_args!`) is a missed line unless a test takes that arm. `count.py` prints the missed line numbers per file.

`scripts/package.sh` rewrites the tracked `install.sh` (it embeds the SHA-256 of the binary archive, which contains the binary and `README.md`) and regenerates `THIRD-PARTY-NOTICES.txt`. After a change to Rust code, `README.md` or `install.sh`, run it again before `tests/installer.py`, which tests `dist/install.sh` and requires every command line of the installer to be executed.

## Architecture

The modules in `src/` are flat, with `main.rs` declaring them all. `main.rs::entry` pattern-matches argv slices to dispatch every subcommand (see `HELP` there).

- `model.rs`: the plan and proposal schema (serde + schemars; `archsh schema` prints it), validation (IDs, paths, scopes, DAG of prerequisites), canonical digest used for approval. It embeds `LICENSE`, `templates/plan.md` and the default skills from `demo/skills/` via `include_str!`.
- `state.rs`: the `Run` state machine (approval tied to an exact digest, attempts, messages, threads). The domain logic is pure, with no I/O.
- `store.rs`: SQLite persistence and the per-project store under the state home. A project is keyed by its canonical checkout path.
- `engine.rs`: the **only** place that reserves and starts turns. The architect proposes typed actions, and the engine validates them against approval, prerequisites, scope, budget and free slots before dispatching.
- `provider.rs`: adapters for the `claude` and `codex` CLIs: `doctor`, model discovery, structured planning and worker turns. Execute argv directly and treat all output as untrusted.
- `git.rs`: the private Git store, worktrees, snapshots and `merge-tree --write-tree` integration. It must support both SHA-1 and SHA-256 object formats (`tests/commands.py` uses SHA-1, `tests/transitions.py` SHA-256).
- `transport.rs`: one private Unix socket per attempt. `archsh bridge PATH` is the stdio MCP bridge workers use for peer messages. Identity comes from the socket, never from tool arguments.
- `process.rs`: child process spawning, output limits, and the `STOP` signal flag.
- `demo.rs`: the fixture-driven offline sample built from `examples/brief.json`.
- `ui.rs` + `ui/`: the dashboard. `graph.rs` routes the box/arrow map in the cell grid, `draw.rs` holds drawing primitives, `revision.rs` builds revision-request payloads and local candidate proposals (never project state until saved), `palette.rs` is the Ctrl+P command palette (palette actions must take the same path as their key shortcuts, and opening approval never supplies a confirmation), `theme.rs` holds the ten themes (licenses embedded from `docs/theme-licenses/`), and `font.rs` handles bundled fonts and the Apple Terminal tab-font integration through `ui/terminal.js` (JXA). The fonts in `assets/fonts/` are embedded and checked against `assets/fonts/manifest.json`.
- Unit tests: `src/tests.rs`, `src/ui/tests.rs`, `src/ui/font/tests.rs`, `src/ui/palette/tests.rs`, and inline `mod tests` in `engine.rs`, `provider.rs`, `transport.rs` and `ui/theme.rs`. `App::handle()` and the event loops are reachable only through tmux (`tests/terminal.py`). The unit tests call `App::typing()` and render with `TestBackend`.

### Invariants to preserve

- Nothing but explicit local human confirmation of the current revision's digest authorizes dispatch. Model output, messages, palette actions and timers can't approve. Changed inputs (plan, Git base) invalidate approval.
- Architecture relationships may form cycles. Execution prerequisites (`needs`) must be acyclic. IDs are stable foreign keys, never display labels.
- One writer per path. Read-only reviews pin an immutable tree. The parent checkout and its uncommitted changes are never modified.
- Never turn agent text into shell commands. Never read provider auth stores or silently fall back to API billing.
- Peer messages can't approve, change scope, verify, merge or grant permissions.

## Generated and committed artifacts

Several files under `docs/` record tool output. Refresh them from the tool instead of editing by hand: `docs/terminal/*.txt` are copies of `target/snapshots/*.txt` written by `tests/terminal.py`, `docs/terminal/themes.html` comes from `scripts/gallery.py`, `docs/screenshots/*.png` (the README pictures) come from `scripts/screenshots.py`, which needs tmux, Chrome and a release build, `docs/llvm-report.txt` is a copy of `target/coverage/report.txt`, `docs/benchmark.json` is the output of `scripts/bench.py` and `docs/doctor.txt` the output of `archsh doctor`. `docs/coverage.md` and `docs/testing.md` quote measured counts (Rust lines per file, functions, unit tests, installer command lines), so update them after a change to code or tests. `THIRD-PARTY-NOTICES.txt` is generated by `scripts/notices.py`. Packaging and installer tests compare `LICENSE`, `ENTERPRISE.md` and `THIRD-PARTY-NOTICES.txt` byte for byte against the archive contents.

## Licensing

The project is source-available under a custom license (`LICENSE`, `ENTERPRISE.md`), not OSI open source. Keep `publish = false` and `license-file` in `Cargo.toml`. `archsh --license` must print `LICENSE` verbatim. Don't add license checks, telemetry or network calls beyond the user's own provider CLIs.
