# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this is

architecture.sh (executable `archsh`, crate `archsh`) is a Rust terminal app for macOS Apple Silicon. Ratatui and Crossterm render it, and its state lives in local SQLite. A user describes a feature, and an architect (the installed `claude` or `codex` CLI) first proposes three solution architectures with their trade-offs. The user chooses one, and the architect plans the assignments for it. The user reviews and explicitly approves one exact revision. A deterministic scheduler then dispatches worker turns into isolated Git worktrees. Workers can message each other over a scoped local transport. The app never merges or pushes.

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
- Run the app offline with `cargo run -- demo --question`, and the three-options screen with `cargo run -- demo --options`. No Git, network or provider is needed.
- Never run real provider calls unattended. `scripts/live-smoke.sh --use-subscription claude|codex` consumes quota and needs the user's go-ahead.

The coverage gate is 100% of Rust source lines, test modules included, counted across the app binary and the unit-test binary by `scripts/count.py`. New code must be exercised by unit tests or the Python suites, or CI fails. The count is per line, so a failure arm on its own line (the message of a multi-line `ensure!`, an `if` inside a multi-line `format_args!`) is a missed line unless a test takes that arm. `count.py` prints the missed line numbers per file.

`scripts/package.sh` rewrites the tracked `install.sh` (it embeds the SHA-256 of the binary archive, which contains the binary and `README.md`) and regenerates `THIRD-PARTY-NOTICES.txt`. After a change to Rust code, `README.md` or `install.sh`, run it again before `tests/installer.py`, which tests `dist/install.sh` and requires every command line of the installer to be executed.

## Architecture

The modules in `src/` are flat, with `main.rs` declaring them all. `main.rs::entry` pattern-matches argv slices to dispatch every subcommand (see `HELP` there).

- `model.rs`: the plan and proposal schema (serde + schemars; `archsh schema` prints it), validation (IDs, paths, scopes, DAG of prerequisites), canonical digest used for approval. `Proposal::sequence` is the order of the work, and the place of a job in it is the step number that every screen and the review show (`number`, `who`, `named` turn an ID into words). `Plan::summary` is the text of the review that the human approves. `Proposal.parts` and `edges` are the architecture of the solution at a high level: a `Part` has a state (`options::Origin`: new, changed or existing), and a part needs no job. `Proposal::untangle`, `files`, `join`, `order` and `mark` repair a plan reply of the architect where one repair exists (`main.rs::planning` calls them and stores a note for each change in `PlanningRecord.repairs`). `files` gives a job the files that its reply means: the outputs of a writer with no path, the references of a job that does not write and names no path, and no write to a file that a second writer also names in its references. `join` gives the work of two jobs that write one file to one of them, because two parts of a high level can share a file. `mark` gives a part a state from its steps where the reply has none and adds a part or a relationship of the chosen option that the reply left out. It embeds `LICENSE`, `templates/plan.md` and the default skills from `demo/skills/` via `include_str!`.
- `options.rs`: the three solution architectures of a request (`Alternatives`, the reply schema of the first architect turn) and the stored `Draft` with the selection and the prompts. It reads a reply tolerantly and renders the Markdown comparison: `tidy` cuts a text at its sentence limit and leaves out a relationship that the map can't draw, `alike` notes options with one stack and part list, and each change is a line in `Draft.notes`. Only a structural defect refuses a reply (not exactly A, B and C, an empty text, too many stack items or parts, no changed or new part), each with its own message. The Simplified Technical English rules live in the architect prompt in `provider.rs` (`OPTIONS`). `Plan.option` records the chosen option, and `Plan::chosen` names for the review how the plan differs from it. The domain logic is pure, with no I/O.
- `state.rs`: the `Run` state machine (approval tied to an exact digest, attempts, messages, threads). `Run::send` is the strict rule for one message, which the bridge tools use. `Run::post`, `settle` and `require` read the messages of a whole reply tolerantly: they repair or leave out one message, write an event for each change, and never lose the reply. The domain logic is pure, with no I/O.
- `store.rs`: SQLite persistence and the per-project store under the state home. A project is keyed by its canonical checkout path. A draft of options is listed as revision 0 until `engine::adopt` saves a plan under the same ID.
- `engine.rs`: the **only** place that reserves and starts turns. The architect proposes typed actions, and the engine validates them against approval, prerequisites, scope, budget and free slots before dispatching.
- `provider.rs`: adapters for the `claude` and `codex` CLIs: `doctor`, model discovery, structured planning and worker turns. Execute argv directly and treat all output as untrusted.
- `git.rs`: the private Git store, worktrees, snapshots and `merge-tree --write-tree` integration. It must support both SHA-1 and SHA-256 object formats (`tests/commands.py` uses SHA-1, `tests/transitions.py` SHA-256).
- `transport.rs`: one private Unix socket per attempt. `archsh bridge PATH` is the stdio MCP bridge workers use for peer messages. Identity comes from the socket, never from tool arguments.
- `process.rs`: child process spawning, output limits, and the `STOP` signal flag.
- `demo.rs`: the fixture-driven offline sample built from `examples/brief.json`.
- `ui.rs` + `ui/`: the dashboard. A plan in review opens on its architecture and an approved plan on its board (`App::front`). The board of `lanes.rs` has one card for each step in the lanes Waiting, Working, Needs you and Done, where only the cards scroll (`App.cards`). `draw.rs` holds the frame of the screen (title line with the views, a headline, the content, one prompt box, one line of keys) and the drawing primitives, and `Sheet` there gives the same frame to each screen outside the dashboard (project list, new request, waiting, options), `graph.rs` draws the architecture and the order in a cell grid: `spots` gives the boxes of the architecture (a part, or a slice of parts when the plan has more than `MOST`), `whole` fits all of them into the area and `arrange` searches the cells so that related boxes are neighbours, and `paged` keeps the pages of the order view, `revision.rs` builds revision-request payloads and local candidate proposals (never project state until saved) and words their changes by step number and part name, `board.rs` is the options screen (cards, Markdown comparison, map of one option, prompt for the selected option), `palette.rs` is the Ctrl+P command palette (palette actions must take the same path as their key shortcuts, and opening approval never supplies a confirmation), `theme.rs` holds the ten themes (licenses embedded from `docs/theme-licenses/`), and `font.rs` handles bundled fonts and the Apple Terminal tab-font integration through `ui/terminal.js` (JXA). The fonts in `assets/fonts/` are embedded and checked against `assets/fonts/manifest.json`.
- Unit tests: `src/tests.rs`, `src/ui/tests.rs`, `src/ui/board/tests.rs`, `src/ui/font/tests.rs`, `src/ui/palette/tests.rs`, and inline `mod tests` in `engine.rs`, `options.rs`, `provider.rs`, `transport.rs`, `ui/graph.rs` and `ui/theme.rs`. `App::handle()` and the event loops are reachable only through tmux (`tests/terminal.py`). The unit tests call `App::typing()` and render with `TestBackend`.

### Invariants to preserve

- Nothing but explicit local human confirmation of the current revision's digest authorizes dispatch. Model output, messages, palette actions and timers can't approve. Changed inputs (plan, Git base) invalidate approval. Choosing one of the three options is not an approval. It starts one planning request and no worker.
- A reply of the architect or of a worker uses quota, so the app reads it tolerantly and asks strictly: it states each rule in the request, repairs a defect that has one repair, says what it changed, and refuses only what it can't repair, with a message that names the rule. A refusal must never lose a reply for a style or display defect, or for one message in it that can't go out. A new event of the run log needs its plain sentence in `draw.rs::spoken`.
- A saved revision never changes: the store refuses an edit of its plan. The keys of the agent settings and of the skills (`App::tune`) change a next revision that exists on the screen only, with the saved one in `App.base`. `App::keep` saves it as one revision before each key that does more than look, and when the dashboard ends.
- Every architect request from the dashboard needs a capital `Y` after the user has seen what is sent, because it uses provider quota. A prompt on one option changes that option only. The app keeps the other two as stored, whatever the reply holds.
- Key hints name only keys of a Mac laptop keyboard. Page Up, Page Down, Home and End stay bound as silent extras.
- The screen names a step by its number and its task, and a part by its name. An ID never appears as a label. `App.sel` still holds the index of a job in the proposal plus one (0 is the architect), so translate through `Proposal::sequence` when a number is typed or shown.
- The architecture view shows each part of the plan on one screen at each size from 80 × 24, with no pages. Its boxes get smaller before a box is left out, an arrow that has no room is named in the text below, and a plan with more than nine parts shows groups. The request asks the architect for 1 to 9 parts with the existing parts that the solution uses, and a review or a test is a job on a part, never a part. A box carries no number of its own, because a number on the screen is a step number.
- A count on the board has a unit ("3 steps"), so it is never read as a step number. The arrows scroll only the cards on the board. Each sentence on the screen is short, plain English: say what happens and which key to press.
- Architecture relationships may form cycles. Execution prerequisites (`needs`) must be acyclic. IDs are stable foreign keys, never display labels.
- One writer per path. Read-only reviews pin an immutable tree. The parent checkout and its uncommitted changes are never modified.
- Never turn agent text into shell commands. Never read provider auth stores or silently fall back to API billing.
- Peer messages can't approve, change scope, verify, merge or grant permissions.

## Generated and committed artifacts

Several files under `docs/` record tool output. Refresh them from the tool instead of editing by hand: `docs/terminal/*.txt` are copies of `target/snapshots/*.txt` written by `tests/terminal.py`, `docs/terminal/themes.html` comes from `scripts/gallery.py`, `docs/screenshots/*.png` (the README pictures) come from `scripts/screenshots.py`, which needs tmux, Chrome and a release build, `docs/llvm-report.txt` is a copy of `target/coverage/report.txt`, `docs/benchmark.json` is the output of `scripts/bench.py` and `docs/doctor.txt` the output of `archsh doctor`. `docs/coverage.md` and `docs/testing.md` quote measured counts (Rust lines per file, functions, unit tests, installer command lines), so update them after a change to code or tests. `THIRD-PARTY-NOTICES.txt` is generated by `scripts/notices.py`. Packaging and installer tests compare `LICENSE`, `ENTERPRISE.md` and `THIRD-PARTY-NOTICES.txt` byte for byte against the archive contents.

## Licensing

The project is source-available under a custom license (`LICENSE`, `ENTERPRISE.md`), not OSI open source. Keep `publish = false` and `license-file` in `Cargo.toml`. `archsh --license` must print `LICENSE` verbatim. Don't add license checks, telemetry or network calls beyond the user's own provider CLIs.
