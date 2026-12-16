# Coverage for archsh v0.1.0

Measured on Apple Silicon on 16 December 2026 using Rust 1.100.1 and LLVM 23.1.5. Follow the [test instructions](testing.md) to reproduce the measurements. The two Rust figures in the release gate are **5,426 of 5,426 executable source lines** and **509 of 509 functions**.

## Rust source lines

`scripts/coverage.sh --require-100` runs the Rust unit tests and the five end-to-end suites against instrumented builds. The [counter](../scripts/count.py) reads LLVM's LCOV file. An executable line is a unique source file and line number with a DA record. A hit means at least one execution in the test or application binary. Every Rust file under `src` is included, including test modules. A missing file, missed line or missed function fails the gate.

| Rust file | Lines hit | Executable lines |
| --- | ---: | ---: |
| [demo.rs](../src/demo.rs) | 99 | 99 |
| [engine.rs](../src/engine.rs) | 394 | 394 |
| [git.rs](../src/git.rs) | 264 | 264 |
| [main.rs](../src/main.rs) | 197 | 197 |
| [model.rs](../src/model.rs) | 441 | 441 |
| [process.rs](../src/process.rs) | 68 | 68 |
| [provider.rs](../src/provider.rs) | 464 | 464 |
| [state.rs](../src/state.rs) | 370 | 370 |
| [store.rs](../src/store.rs) | 126 | 126 |
| [tests.rs](../src/tests.rs) | 678 | 678 |
| [transport.rs](../src/transport.rs) | 170 | 170 |
| [ui/draw.rs](../src/ui/draw.rs) | 416 | 416 |
| [ui/graph.rs](../src/ui/graph.rs) | 302 | 302 |
| [ui/tests.rs](../src/ui/tests.rs) | 371 | 371 |
| [ui.rs](../src/ui.rs) | 1,066 | 1,066 |
| **Total** | **5,426** | **5,426** |

## Other measurements

The [native LLVM report](llvm-report.txt) records 5,504/5,595 line counts across function instances (98.37%), 509/509 functions (100.00%) and 7,419/8,137 regions (91.18%). Its aggregate line counts can count the same source line more than once. Function instances and multiple regions on one source line can have different execution counts. Missed regions include error propagation from Rust's `?` operator. This build emits no branch counters. The source-line result makes no claim of complete branch, path or error coverage.

The separate [Python demo suite](../scripts/check-demo.sh) passed 26 tests with 1,095/1,095 statements covered, including its tests. The Rust and demo metrics exclude dependencies, CI configuration, packaging tools, shell scripts and Python acceptance drivers. The separate [installer checks](../tests/installer.py) reached 78/78 shell command lines using macOS `/bin/sh -x` with line numbers. The counter ignores comments, shell closing keywords, a function declaration and a continued argument. Each command line counts once. Multiple outcomes on the same line are not tracked separately. A [second check](../scripts/verify-release.py) installs without tracing into a disposable prefix. Live planning was checked separately from these automated suites.
