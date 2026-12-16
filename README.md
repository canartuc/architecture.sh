# architecture.sh

Plan a change, assign work to Claude Code and Codex, then review the result in your terminal. The map shows how components fit together. A separate work order shows which assignments can run in parallel. You control approval and integration.

**v0.1.0 · macOS Apple Silicon · source-available** under the [Community License v1.0](LICENSE). See [enterprise eligibility](ENTERPRISE.md). The executable is `archsh`.

Select a part to highlight its connections. Press **/** to write to its agent or **!** to answer a question. This is the 80 × 24 terminal view with part 2 selected.

```text
 architecture.sh   /   Markdown review brief      DEMO · r1 · Running

 g Architecture  o Order  p Plan  M Messages  ! Questions      1 needs you

   ╭───────────────────────────╮               ╔═══════════════════════════╗
   │     1 Brief template      │   sections    ║     2 Change summary      ║
   │          Passed           │━━━━━━━━━━━━━━▶║         Needs you         ║
   ╰───────────────────────────╯               ╚═══════════════════════════╝
                                                        ▲    ┃   Markdown
                                        ┏━━feedback━━━━━┛    ┃
                                        ┃                    ┃
                       ┏━━━━━━━━━━━━━━━━┛                    ▼
   ╭───────────────────────────╮               ╭───────────────────────────╮
   │     4 Evidence check      │     links     │     3 Brief assembly      │
   │      claude + codex       │◀──────────────│          Running          │
   ╰───────────────────────────╯               ╰───────────────────────────╯

 write → You   Should the summary compare against main or the last release?
 Enter reply
  Claude Code  ·  Change summary / Build  ·  write  ·  offline  ·  turn 1 ─────
 › Press / to prompt this agent
 Message #3 write → human · Question
 Space step   Enter reply   ←/→ history   r reset   ↑/↓ agent
 / prompt  ! questions  M messages  J/K scroll  ? keys  Esc map  q detach
```

## Install

Download the versioned installer, inspect it, and run it without sudo.

```sh
curl -fsSL https://github.com/canartuc/architecture.sh/releases/download/v0.1.0/install.sh -o install-archsh.sh
less install-archsh.sh
sh install-archsh.sh
"$HOME/.local/bin/archsh" demo --question
```

The [release page](https://github.com/canartuc/architecture.sh/releases/tag/v0.1.0) includes the installer, binary, source and checksums. The installer verifies the archive against the SHA-256 embedded in the script and checks the binary's ad-hoc signature, version and license. Use `--prefix /absolute/path` for a custom location. It leaves shell profiles alone. If needed, add `$HOME/.local/bin` to PATH. For offline use, download both release files first.

```sh
sh install-archsh.sh --archive archsh-v0.1.0-aarch64-apple-darwin.tar.gz
sh install-archsh.sh --uninstall
```

Removal leaves personal history, worktrees and evidence in `~/Library/Application Support/architecture.sh`. Back up any wanted results before deleting that directory. Builds are ad-hoc signed for Apple Silicon. They have no Apple Developer ID notarization. If your policy requires trusted binaries, build locally with stable Rust, Command Line Tools and Git.

```sh
cargo build --release --locked
./target/release/archsh demo
```

## Try the offline workflow

`archsh demo --question` opens at a human question. Press **!** to see it, **Enter** to type an answer, and **Enter** again to submit. Space advances unrelated work. For a fresh review, press **r**.

| Keys | Action |
| --- | --- |
| 1–9, 0, ↑/↓ | Select part, architect or agent. The single prompt bar follows that selection. |
| g, o, p | Architecture, execution order, plan |
| /, Esc | Compose a prompt or return to navigation |
| !, M, F, u, h | Human questions, peer messages, filter by name, unresolved, hold queued delivery |
| c, m, e | Cycle provider, advertised model, effort |
| s, Space, +, d | View skills, toggle, add Markdown or inline instructions, remove custom skill |
| E, T, D, P | Edit plan JSON, edit template, reset template, load project template |
| a, PgUp/PgDn | Inspect approval and scroll. Type the eight displayed characters and Enter. |
| n, R | Decline or request changes |
| l, d, v | Events, patch, Markdown review |
| z, x, w | Pause new dispatch, cancel, explicitly continue |
| t, q | Resume a stopped session in the foreground, detach the dashboard |
| ? | Key reference |

In the demo, Space simulates each wave, ←/→ navigates previous steps, and the first audit deliberately fails. Press R, inspect the new revision, approve and finish. The demo has no network access, Git requirement or model charges. For a live project, ←/→ opens saved revisions. Structural JSON edits and CLI handoffs require a live project. The original interaction study is kept in [demo/](demo/).

## Work on a repository

Outside a Git repository, running `archsh` opens the offline sample. In a checkout, the same command opens project history. Press **n** to describe a feature or **d** for the demo.

Use a trusted Git repository with a commit and an up-to-date Git supporting `merge-tree --write-tree`. Sign in to your installed CLI. Each provider has separate usage terms and limits. Model requests use quota. Run `archsh doctor` to check availability, then `archsh new`. Use Tab to choose the architect, F2 and F3 to configure it, and Enter to inspect the exact planning context. Y requests a plan. The optional CLI path sends immediately.

```sh
archsh doctor
archsh models codex
archsh preview 'Add a usage example to README.md'
archsh plan codex 'Add a usage example to README.md'
archsh list
archsh resume FEATURE_ID
```

A proposal alone cannot start workers. Review the architecture and plan. Resolve open questions through a revised design. Customize the assignments and message routes before approving. The CLI equivalent is `archsh review FEATURE_ID` followed by `archsh approve FEATURE_ID` in a local terminal. Keep machine-generated results under review. Scope, path and revision checks are local. Agents receive scoped text files and return structured edits. Semantic checks reported by agents need independent verification. This release does not run arbitrary test commands or edit binary files.

The runner uses a private Git store and independent worktrees. It never pushes or merges into the parent. Inspect the final changes before using them.

```sh
archsh inspect FEATURE_ID
archsh messages FEATURE_ID
archsh diff FEATURE_ID > /tmp/archsh-review.patch
git apply --check /tmp/archsh-review.patch
```

Use `archsh --license` for the bundled terms. Contact [Can Artuc](mailto:c@canartuc.com) for enterprise use.

See [workflow and limitations](docs/workflow.md), [testing](docs/testing.md), [licensing review](docs/licensing-review.md), and [dependency notices](THIRD-PARTY-NOTICES.txt).
