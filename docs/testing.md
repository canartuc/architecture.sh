# Verification for archsh v0.1.0

Tested 16 December 2026 on Apple Silicon with macOS 27.2.1, Rust 1.100.1, Git 2.56.1 and SQLite 3.50.2. The [doctor output](doctor.txt) records the CLI versions. The release executable is ad-hoc signed. This test environment had no Apple Developer ID notarization step.

## Reproduce the checks

Use a native Apple Silicon shell, Rust with matching LLVM tools and Rust documentation, Git with `merge-tree --write-tree`, Python 3.10 or later, tmux and ShellCheck. Keep tests independent of real subscriptions. The test fixtures run executable processes on a temporary PATH and work in disposable Git repositories. The live smoke commands below are separate and optional.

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
scripts/package.sh
python3 tests/installer.py
python3 scripts/verify-release.py --acceptance
python3 scripts/bench.py
```

To recheck published files, run `python3 scripts/verify-release.py --published` from the directory containing the original build and `dist`. This compares the published assets with that local build before invoking its installer in a temporary prefix.

Repeated packaging in the same checkout produced matching hashes, including after a clean release build. A separate build from the unpacked source passed installation and unit tests with Cargo offline and its dependencies cached. The Mach-O UUID and corresponding code-signature page hash varied across build directories. The other executable bytes matched. Use the published checksums for downloaded artifacts. Independent builds can produce different hashes.

The coverage script builds the product and unit test binary with the Rust compiler's coverage instrumentation. It runs 34 unit tests and the acceptance, export, terminal, CLI and transition suites. The gate checks all Rust source files, including test modules, counts each executable file and line pair once across the two binaries using LLVM's LCOV export, and checks all reported functions. Inspect `target/coverage/coverage.lcov`, `lines.txt` and `report.txt` for the underlying data. `--unit` runs only the Rust unit tests. That shorter run does not include end-to-end paths.

## What was measured

- The [coverage report](coverage.md) records unique Rust source lines, LLVM's function and region counters, and the original Python study's statement coverage. The Python study has a separate coverage.py gate. Neither percentage measures all possible input combinations, operating system failures, branch outcomes, or external provider behavior. The shell installer is tested by executing it against built packages.
- The [subprocess suite](../tests/e2e.py) covers direct Claude-to-Codex and Codex-to-Claude messaging, two Codex sessions, a failed audit and reapproval, a scope violation, an invalid dispatch, a human question, a coordinator hold, an architect question, escalation and a worker question for the architect. It uses real sockets, stdio, PTYs, Git worktrees and SQLite. A fixture CLI invokes the compiled MCP bridge.
- The [filtered export test](../tests/export_case.py) uses each provider fixture as architect. It declines the first proposal and changes the writer to Codex. Another Codex assignment rejects a visibility bug, and Claude checks the approved correction. The test compares the final commit with the input to sign-off, restarts the controller and checks for duplicate dispatch. It applies the patch to a clean clone, verifies every source file against a known fixture, and runs that fixture against visible, hidden, filtered, quoted and empty rows.
- The [terminal suite](../tests/terminal.py) checks keyboard routing, resizing, paste rejection, revisions, skill and template editing, saved drafts, questions, filtering, previews, cancellation and foreground CLI handoffs. The captures below come from actual tmux panes. Colors are omitted in the text files.
- The [CLI tests](../tests/commands.py) use SHA-1 repositories and the [transition tests](../tests/transitions.py) use SHA-256 repositories. Together they cover missing providers, version and billing conflicts, malformed results, output floods, rate limits, pauses, cancelled turns, a changed Git base, explicit model choices and independent work during a human decision.
- The [installer tests](../tests/installer.py) verify the package and license bytes, the embedded hash, offline installation, download behavior using a local fixture, managed upgrades, repeat installation, failure on tampering, preservation of unmanaged files and removal. The source archive is checked against the working files.

| Terminal | Component relationships | Assignment prerequisites |
| --- | --- | --- |
| 80×24 | [Map](terminal/map-80.txt) | [Order](terminal/order-80.txt) |
| 120×36 | [Map](terminal/map-120.txt) | [Order](terminal/order-120.txt) |
| 180×50 | [Map](terminal/map-180.txt) | [Order](terminal/order-180.txt) |

## Live provider checks

Both installed CLIs produced validated plans for a disposable one-file repository and stopped at revision 1 without approval or worker dispatch. The final Claude Code 2.1.348 run reported `claude-opus-5-5` and omitted effective effort. Codex CLI 0.178.0 omitted both settings. Both catalogs advertised `xhigh` for at least one model. Catalog responses vary by account and version.

To repeat a planning check, first inspect [the script](../scripts/live-smoke.sh). Each command sends a small example to the selected provider using the installed CLI's login and consumes quota. It prints the temporary project location and leaves the plan available for local inspection.

```sh
ARCHSH_EXE="$PWD/target/release/archsh" scripts/live-smoke.sh --use-subscription claude
ARCHSH_EXE="$PWD/target/release/archsh" scripts/live-smoke.sh --use-subscription codex
```

Worker edits, coordination, direct peer delivery and interactive resume were exercised with protocol fixtures only. A complete live run needs a human to approve its precise plan in a terminal. No fixture test authenticates with a provider. The tests do not establish service entitlement or future compatibility.

## Dashboard performance

Measurements use the optimized binary in a 120×36 pseudo-terminal. The automated test suite was running concurrently on this Mac. The harness discards the first launch, reports the median of ten warm launches, observes ten seconds of idle time, and measures 100 alternating selections. Frame completion is the final terminal control sequence from Ratatui. Physical display latency is outside the measurement.

| Offline dashboard metric | Target | Observed |
| --- | ---: | ---: |
| Warm first complete frame | <100 ms | 7.67 ms |
| Idle CPU, one core | <0.5% | 0.0% at process clock resolution |
| Idle RSS | <40 MiB | 5.39 MiB |
| Key to complete frame, p95 | <33 ms | 2.11 ms |

Offline peak RSS was 5.91 MiB. The idle process tree contained only the dashboard. In a separate end-to-end run with fixture CLIs the dashboard peaked at 18.73 MiB. Across 55 process-tree samples the maximum sum of resident sizes was 55.59 MiB with up to four processes. Sampling can miss transient children and double-count shared pages. Real CLI resource use varies. See the [raw benchmark](benchmark.json).
