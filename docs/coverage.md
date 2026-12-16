# Coverage for archsh v0.2.0

Measured on Apple Silicon on 16 December 2026 using Rust 1.100.1 and LLVM 23.1.5. Follow the [test instructions](testing.md) to reproduce the measurements. The two Rust figures in the release gate are **8,542 of 8,542 executable source lines** and **792 of 792 functions**.

## Rust source lines

`scripts/coverage.sh --require-100` runs the Rust unit tests and the five end-to-end suites against instrumented builds. The [counter](../scripts/count.py) reads LLVM's LCOV file. An executable line is a unique source file and line number with a DA record. A hit means at least one execution in the test or application binary. Every Rust file under `src` is included, including test modules. A missing file, missed line or missed function fails the gate.

| Rust file | Lines hit | Executable lines |
| --- | ---: | ---: |
| [demo.rs](../src/demo.rs) | 137 | 137 |
| [engine.rs](../src/engine.rs) | 412 | 412 |
| [git.rs](../src/git.rs) | 353 | 353 |
| [main.rs](../src/main.rs) | 214 | 214 |
| [model.rs](../src/model.rs) | 508 | 508 |
| [process.rs](../src/process.rs) | 81 | 81 |
| [provider.rs](../src/provider.rs) | 477 | 477 |
| [state.rs](../src/state.rs) | 390 | 390 |
| [store.rs](../src/store.rs) | 136 | 136 |
| [tests.rs](../src/tests.rs) | 988 | 988 |
| [transport.rs](../src/transport.rs) | 189 | 189 |
| [ui/draw.rs](../src/ui/draw.rs) | 592 | 592 |
| [ui/font/tests.rs](../src/ui/font/tests.rs) | 176 | 176 |
| [ui/font.rs](../src/ui/font.rs) | 506 | 506 |
| [ui/graph.rs](../src/ui/graph.rs) | 312 | 312 |
| [ui/palette/tests.rs](../src/ui/palette/tests.rs) | 237 | 237 |
| [ui/palette.rs](../src/ui/palette.rs) | 455 | 455 |
| [ui/revision.rs](../src/ui/revision.rs) | 210 | 210 |
| [ui/tests.rs](../src/ui/tests.rs) | 577 | 577 |
| [ui/theme.rs](../src/ui/theme.rs) | 347 | 347 |
| [ui.rs](../src/ui.rs) | 1,245 | 1,245 |
| **Total** | **8,542** | **8,542** |

## Other measurements

The [native LLVM report](llvm-report.txt) records 8,665/8,783 line counts across function instances (98.66%), 792/792 functions (100.00%) and 12,177/13,237 regions (91.99%). Its aggregate line counts can count the same source line more than once. Function instances and multiple regions on one source line can have different execution counts. Missed regions include error propagation from Rust's `?` operator. This build emits no branch counters. The source-line result makes no claim of complete branch, path or error coverage.

The [macOS adapter](../src/ui/terminal.js) reached 100% line, branch and function coverage in the [Node.js tests](../tests/terminal-font.mjs). The [browser checks](../tests/gallery.py) exercise the gallery separately across all 210 theme, font and screen combinations at two sizes.

The separate [Python demo suite](../scripts/check-demo.sh) passed 26 tests with 1,095/1,095 statements covered, including its tests. The Rust and demo metrics exclude dependencies, CI configuration, packaging tools, shell scripts and Python acceptance drivers. The separate [installer checks](../tests/installer.py) reached 86/86 shell command lines using macOS `/bin/sh -x` with line numbers. The counter ignores comments, shell closing keywords, a function declaration and a continued argument. Each command line counts once. Multiple outcomes on the same line are not tracked separately. A [second check](../scripts/verify-release.py) installs without tracing into a disposable prefix. Live planning was checked separately from these automated suites.
