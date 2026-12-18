# Coverage for archsh v0.4.0

Measured on Apple Silicon on 18 December 2026 using Rust 1.100.1 and LLVM 23.1.5. Follow the [test instructions](testing.md) to reproduce the measurements. The two Rust figures in the release gate are **11,689 of 11,689 executable source lines** and **1,167 of 1,167 functions**.

## Rust source lines

`scripts/coverage.sh --require-100` runs the Rust unit tests and the five end-to-end suites against instrumented builds. The [counter](../scripts/count.py) reads LLVM's LCOV file. An executable line is a unique source file and line number with a DA record. A hit means at least one execution in the test or application binary. Every Rust file under `src` is included, including test modules. A missing file, missed line or missed function fails the gate.

| Rust file | Lines hit | Executable lines |
| --- | ---: | ---: |
| [demo.rs](../src/demo.rs) | 137 | 137 |
| [engine.rs](../src/engine.rs) | 417 | 417 |
| [git.rs](../src/git.rs) | 353 | 353 |
| [main.rs](../src/main.rs) | 271 | 271 |
| [model.rs](../src/model.rs) | 685 | 685 |
| [options.rs](../src/options.rs) | 665 | 665 |
| [process.rs](../src/process.rs) | 81 | 81 |
| [provider.rs](../src/provider.rs) | 498 | 498 |
| [state.rs](../src/state.rs) | 449 | 449 |
| [store.rs](../src/store.rs) | 153 | 153 |
| [tests.rs](../src/tests.rs) | 1,343 | 1,343 |
| [transport.rs](../src/transport.rs) | 209 | 209 |
| [ui/board/tests.rs](../src/ui/board/tests.rs) | 259 | 259 |
| [ui/board.rs](../src/ui/board.rs) | 247 | 247 |
| [ui/draw.rs](../src/ui/draw.rs) | 810 | 810 |
| [ui/font/tests.rs](../src/ui/font/tests.rs) | 176 | 176 |
| [ui/font.rs](../src/ui/font.rs) | 506 | 506 |
| [ui/graph.rs](../src/ui/graph.rs) | 335 | 335 |
| [ui/lanes.rs](../src/ui/lanes.rs) | 271 | 271 |
| [ui/palette/tests.rs](../src/ui/palette/tests.rs) | 238 | 238 |
| [ui/palette.rs](../src/ui/palette.rs) | 459 | 459 |
| [ui/revision.rs](../src/ui/revision.rs) | 242 | 242 |
| [ui/tests.rs](../src/ui/tests.rs) | 1,091 | 1,091 |
| [ui/theme.rs](../src/ui/theme.rs) | 358 | 358 |
| [ui.rs](../src/ui.rs) | 1,436 | 1,436 |
| **Total** | **11,689** | **11,689** |

## Other measurements

The [native LLVM report](llvm-report.txt) records 11,946/12,075 line counts across function instances (98.93%), 1,167/1,167 functions (100.00%) and 17,558/18,799 regions (93.40%). One or two of these counts change between runs with the timing of the terminal tests. Its aggregate line counts can count the same source line more than once. Function instances and multiple regions on one source line can have different execution counts. Missed regions include error propagation from Rust's `?` operator. This build emits no branch counters. The source-line result makes no claim of complete branch, path or error coverage.

The [macOS adapter](../src/ui/terminal.js) reached 100% line, branch and function coverage in the [Node.js tests](../tests/terminal-font.mjs). The [browser checks](../tests/gallery.py) exercise the gallery separately across all 210 theme, font and screen combinations at two sizes.

The separate [Python demo suite](../scripts/check-demo.sh) passed 26 tests with 1,097/1,097 statements covered, including its tests. The Rust and demo metrics exclude dependencies, CI configuration, packaging tools, shell scripts and Python acceptance drivers. The separate [installer checks](../tests/installer.py) reached 102/102 shell command lines using macOS `/bin/sh -x` with line numbers. The counter ignores comments, shell closing keywords, a function declaration and a continued argument. Each command line counts once. Multiple outcomes on the same line are not tracked separately. A [second check](../scripts/verify-release.py) installs without tracing into a disposable prefix. Live planning was checked separately from these automated suites.
