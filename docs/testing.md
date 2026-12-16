# Verification for archsh v0.2.0

Tested 16 December 2026 on Apple Silicon with macOS 27.2.1, Rust 1.100.1, Git 2.56.1 and SQLite 3.50.2. The [doctor output](doctor.txt) records the CLI versions. The release executable is ad-hoc signed. This test environment had no Apple Developer ID notarization step.

## Reproduce the checks

Use a native Apple Silicon shell, Rust with matching LLVM tools and Rust documentation, Git with `merge-tree --write-tree`, Python 3.10 or later, tmux and ShellCheck. Keep tests independent of real subscriptions. The test fixtures run executable processes on a temporary PATH and work in disposable Git repositories. They ignore your Git and tmux configuration and keep their tmux sockets in the temporary directory. The live smoke commands below are separate and optional.

```sh
rustup component add clippy rustfmt llvm-tools-preview rust-docs
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
shellcheck install.sh scripts/*.sh
ARCHSH_HOME="$PWD/target/unit-home" cargo test --locked
python3 -m venv target/qa-tools
target/qa-tools/bin/python -m pip install 'coverage>=7.6,<8'
PATH="$PWD/target/qa-tools/bin:$PATH" scripts/check-demo.sh
scripts/coverage.sh --require-100
node --test --experimental-test-coverage --test-coverage-include=src/ui/terminal.js \
  --test-coverage-lines=100 --test-coverage-functions=100 --test-coverage-branches=100 tests/terminal-font.mjs
scripts/package.sh
ARCHSH_EXE="$PWD/target/release/archsh" python3 scripts/gallery.py --check
python3 tests/gallery.py
python3 tests/installer.py
python3 scripts/verify-release.py --acceptance
ARCHSH_THEME=tokyo-night TERM_PROGRAM=Apple_Terminal python3 scripts/bench.py
```

To recheck published files, run `python3 scripts/verify-release.py --published` from the directory containing the original build and `dist`. This compares the published assets with that local build before invoking its installer in a temporary prefix.

Packaging the same files twice in one checkout produced matching hashes. A separate build from the unpacked source passed installation and unit tests with Cargo offline and its dependencies cached. The Mach-O UUID and corresponding code-signature page hash varied across build directories. The other executable bytes matched. Use the published checksums for downloaded artifacts. Independent builds can produce different hashes.

The coverage script builds the product and unit test binary with the Rust compiler's coverage instrumentation. It runs 65 unit tests and the acceptance, export, terminal, CLI and transition suites. The gate checks all Rust source files, including test modules, counts each executable file and line pair once across the two binaries using LLVM's LCOV export, and checks all reported functions. Inspect `target/coverage/coverage.lcov`, `lines.txt` and `report.txt` for the underlying data. `--unit` runs only the Rust unit tests. That shorter run does not include end-to-end paths.

The terminal adapter tests use Node.js with built-in test coverage. The offline preview tests use Chrome. Set `CHROME` to another Chromium executable if needed. `python3 scripts/screenshots.py` renders the README pictures from frames of the offline demo with tmux and Chrome. The gallery test checks that every picture in the README exists. Both tools are used only for development. The packaged dashboard has no Node.js, Python or Homebrew dependency.

To repeat the desktop check on an unlocked Mac, run the following command. It opens a dedicated Apple Terminal window, changes the tab’s font, verifies that the profile and font size stay intact, then exits the demo and checks restoration. The last argument must be a new test directory. macOS may request Automation access.

```sh
osascript -l JavaScript tests/apple-terminal.js "$PWD/target/release/archsh" "$(mktemp -d)/state"
```

## What was measured

- The [coverage report](coverage.md) records unique Rust source lines, LLVM's function and region counters, and the original Python study's statement coverage. The Python study has a separate coverage.py gate. Neither percentage measures all possible input combinations, operating system failures, branch outcomes, or external provider behavior. The shell installer is tested by executing it against built packages.
- The [subprocess suite](../tests/e2e.py) covers direct Claude-to-Codex and Codex-to-Claude messaging, two Codex sessions, a failed audit and reapproval, a scope violation, an invalid dispatch, a human question, a coordinator hold, an architect question, escalation and a worker question for the architect. It uses real sockets, stdio, PTYs, Git worktrees and SQLite. A fixture CLI invokes the compiled MCP bridge. The fixture refuses a turn unless only planning runs with plan permissions and a Claude Code worker has nothing but the bridge allowed, a Codex turn turns off every restricted feature and sub-agents, each prerequisite that wrote files arrives as a patch, the reply schema of a worker fixes the number of check results, the planning lists never offer a withheld file, and the instructions state the number of check results and the single-action rule for the architect.
- The [filtered export test](../tests/export_case.py) uses each provider fixture as architect. It declines the first proposal and changes the writer to Codex. Another Codex assignment rejects a visibility bug, and Claude checks the approved correction. The test compares the final commit with the input to sign-off, restarts the controller and checks for duplicate dispatch. It applies the patch to a clean clone, verifies every source file against a known fixture, and runs that fixture against visible, hidden, filtered, quoted and empty rows.
- The [terminal suite](../tests/terminal.py) checks the palette's categories and pages, filtered commands, direct font and theme search, the moving mark of a running turn, the settings named after **c**, **m** or **e**, drafts across palette navigation, a blocked font cache, explicit installation in a private home, keyboard routing, Ctrl and Alt chords, resizing, paste rejection, oversized pastes, revisions, skill and template editing, an edit without changes, a refused edit reopened with its text, saved drafts, questions, filtering, previews, cancellation and foreground CLI handoffs. It checks that approval is refused while the terminal is too small to show the review, that SIGTERM and SIGHUP end the dashboard through its normal cleanup, that a dashboard whose terminal is closed does not keep running, and that unreadable history is reported without closing the dashboard. It checks color codes, temporary and saved themes, monochrome mode, reply recipients, planning questions, revision scope, discarding suggestions and a changed Git base between preview and save. A maximum-size case exercises 24 components, 96 connections and 48 assignments at 80×24, 114×24, 120×36 and 180×50. It checks the last assignment, theme changes and prompt drafts without sending any model requests. The captures below come from actual tmux panes. Colors are omitted in the text files.
- The [CLI tests](../tests/commands.py) use SHA-1 repositories and the [transition tests](../tests/transitions.py) use SHA-256 repositories. Together they cover missing providers, version and billing conflicts, malformed results, output floods, rate limits, pauses, a pause while the architect reads a question, cancelled turns, a changed Git base, explicit model choices and independent work during a human decision. They also cover a Codex CLI that lacks a feature the app turns off, a signal that stops a planning turn in flight and a reply dropped for a secret-like value. The CLI tests also send blank, malformed, oversized and unanswerable requests to the MCP bridge, close the reader of a command's output, and use a relative state directory and a checkout path that ends in a space.
- The [installer tests](../tests/installer.py) verify the package and license bytes, the embedded hash, extraction of the self-contained ZIP, installation of both JetBrains Mono Nerd Font faces in a fresh home, download behavior using a local fixture, managed upgrades, repeat installation, failure on tampering, preservation of unmanaged files and removal. They install from an archive that carries a browser quarantine mark and check that no installed file inherits it. They also check that the installer can remove a different build of its own version. The ZIP test runs the default installer with Homebrew, download tools, Git, Cargo and both provider CLIs blocked. It checks that installing the app alone leaves the user’s font directory untouched and that explicitly installed fonts survive uninstall. The source archive is checked against the working files. An additional upgrade check created a project with v0.1.0, installed v0.2.0 over it and saved a theme. Inspection, exported JSON and approval review stayed byte-identical.

| Terminal | Component relationships | Assignment prerequisites | Answer field |
| --- | --- | --- | --- |
| 80×24 | [Map](terminal/map-80.txt) | [Order](terminal/order-80.txt) | [Reply](terminal/reply-80.txt) |
| 120×36 | [Map](terminal/map-120.txt) | [Order](terminal/order-120.txt) | [Reply](terminal/reply-120.txt) |
| 180×50 | [Map](terminal/map-180.txt) | [Order](terminal/order-180.txt) | [Reply](terminal/reply-180.txt) |

The [proposed revision](terminal/change-120.txt) moves sign-off into a separate handoff component. The [command palette](terminal/commands-120.txt) and [font chooser](terminal/fonts-120.txt) show how preferences work inside the terminal.

The [offline gallery](terminal/themes.html) uses captures of the map, reply and revision screens. [Browser checks](../tests/gallery.py) loaded all 14 local font files and exercised all 210 combinations of three views, seven families and ten themes at 1360×820 and 530×850. The same checks passed for an exported gallery from the installed executable. Unit tests check each foreground against both backgrounds in all ten RGB and 256-color palettes.

The [desktop check](../tests/apple-terminal.js) selected all seven families through the palette in a fresh user state directory. Two were already installed on this machine. The other five registered from the bundle and disappeared after exit. A [separate test](../tests/terminal-font.mjs) simulates absent fonts, registration failure, user changes, and profile preservation without desktop access. Font integrity checks compare each embedded file against the [source manifest](../assets/fonts/manifest.json).

## Live provider checks

For v0.2.0, each CLI revised a one-part proposal in a disposable one-file repository. Each added a second component and a read-only reviewer that depends on the writer. Inspection still showed revision 1 while the preview was open. Saving produced revision 2 in Review, with an empty approval and no worker dispatch. The tracked README remained unchanged. The final Claude Code 2.1.348 run reported `claude-opus-5-5` and omitted effective effort. Codex CLI 0.178.0 omitted both settings. Both catalogs advertised `xhigh` for at least one model. Catalog responses vary by account and version.

To repeat a planning check, first inspect [the script](../scripts/live-smoke.sh). Each command sends a small example to the selected provider using the installed CLI's login and consumes quota. It prints the temporary project location and leaves the plan available for local inspection.

```sh
ARCHSH_EXE="$PWD/target/release/archsh" scripts/live-smoke.sh --use-subscription claude
ARCHSH_EXE="$PWD/target/release/archsh" scripts/live-smoke.sh --use-subscription codex
```

Worker edits, coordination, direct peer delivery and interactive resume were exercised with protocol fixtures only. A complete live run needs a human to approve its precise plan in a terminal. No fixture test authenticates with a provider. The tests do not establish service entitlement or future compatibility.

## Dashboard performance

Measurements use the optimized binary in a 120×36 pseudo-terminal with Tokyo Night and the Apple Terminal 256-color path. The automated test suite was running concurrently on this Mac. The benchmark uses `--font terminal` to isolate the renderer from desktop automation in a synthetic terminal. In a separate Apple Terminal run, the first dashboard was observed after 161 ms and the default font after 279 ms. Those observations include shell startup, application launch and polling in 60 ms intervals. The harness discards the first launch, reports the median of ten warm launches, observes ten seconds of idle time, and measures 100 alternating selections. Frame completion is the final terminal control sequence from Ratatui. Physical display latency is outside the measurement.

| Offline dashboard metric | Target | Observed |
| --- | ---: | ---: |
| Warm first complete frame | <100 ms | 6.19 ms |
| Idle CPU, one core | <0.5% | 0.1%, one tick of the process clock |
| Idle RSS | <40 MiB | 5.56 MiB |
| Key to complete frame, p95 | <33 ms | 0.85 ms |

Offline peak RSS was 6.08 MiB. The idle process tree contained only the dashboard. In a separate end-to-end run with fixture CLIs the dashboard peaked at 19.00 MiB. Across 53 process-tree samples the maximum sum of resident sizes was 41.28 MiB with up to 4 processes. Sampling can miss transient children and double-count shared pages. Real CLI resource use varies. See the [raw benchmark](benchmark.json).
