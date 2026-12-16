# architecture.sh

Plan a change, assign work to Claude Code and Codex, then review the result in your terminal. The map shows how components fit together. A separate work order shows which assignments can run in parallel. You control approval and integration.

**v0.2.0 · macOS Apple Silicon · source-available** under the [Community License v1.0](LICENSE). See [enterprise eligibility](ENTERPRISE.md). The executable is `archsh`.

Select a part to highlight its connections. Press **R** to revise the flow with Claude Code or Codex, or **E** for a manual edit. **Ctrl+P** opens a command palette that you can browse by category or search. Each assignment shows its state with a mark, and the mark of a running turn moves. The app bundles [seven fonts](docs/fonts.md) and [ten themes](docs/themes.md). JetBrains Mono Nerd Font is the default.

In this 80 × 24 terminal, part 2 is waiting for you. Press **Enter**, type `main`, then press **Enter** to send.

```text
 architecture.sh   /   Markdown review brief      DEMO · r1 · Running

 g Architecture  o Order  p Plan  M Messages  ! Questions      1 open · !

   ╭───────────────────────────╮               ╔═══════════════════════════╗
   │     1 Brief template      │   sections    ║     2 Change summary      ║
   │         ✅ Passed         │━━━━━━━━━━━━━━▶║       🙋 Needs you        ║
   ╰───────────────────────────╯               ╚═══════════════════════════╝
                                                        ▲    ┃   Markdown
                                        ┏━━feedback━━━━━┛    ┃
                                        ┃                    ┃
                       ┏━━━━━━━━━━━━━━━━┛                    ▼
   ╭───────────────────────────╮               ╭───────────────────────────╮
   │     4 Evidence check      │     links     │     3 Brief assembly      │
   │      claude + codex       │◀──────────────│        🏃 Running         │
   ╰───────────────────────────╯               ╰───────────────────────────╯

 Summarize changes in Markdown. · 💬 Waiting
 Scope SUMMARY.md   ·   Check Link the change
  Claude Code  ·  Change summary / Build  ·  write  ·  offline  ·  turn 1 ─────
 › write asks  Should the summary compare against main or the last release?
 Enter to answer   →   type your reply   →   Enter to send
 Space step   ←/→ history   r reset   ↑/↓ agent   ! questions
 Ctrl+P commands   / prompt   ! questions   M messages   ? keys   q detach
```

## Install

For an offline installation on another Mac, unpack `archsh-v0.2.0-aarch64-apple-darwin-offline.zip`, open the extracted folder in Terminal, run `shasum -a 256 -c SHA256SUMS`, then use the commands below. The installer uses the archive next to it. Fonts, the demo and the gallery are built into the executable.

With a built checkout, run the installer from the project directory. It finds the matching archive in `dist/`. For a downloaded release, place the installer and matching Apple Silicon archive in the same directory.

```sh
less install.sh
sh install.sh
"$HOME/.local/bin/archsh" --theme tokyo-night demo --question
```

The [releases page](https://github.com/canartuc/architecture.sh/releases) lists published installers and checksums. A standalone installer downloads its version from GitHub if a local archive is absent. It verifies the embedded SHA-256 and checks the binary's ad-hoc signature, version and license. A local archive is copied without the quarantine mark of a browser download, so the checksum alone decides whether it is trusted. Use `--prefix /absolute/path` for a custom location. Installation leaves shell profiles alone. If needed, add `$HOME/.local/bin` to PATH.

```sh
sh install.sh --archive archsh-v0.2.0-aarch64-apple-darwin.tar.gz
sh install.sh --uninstall
```

Removal applies to any installed build of the installer's version and preserves any explicitly installed user fonts. It leaves personal history, preferences, caches, worktrees and evidence in `~/Library/Application Support/architecture.sh`. Back up any wanted results before deleting that directory. Builds are ad-hoc signed for Apple Silicon. They have no Apple Developer ID notarization. If your policy requires trusted binaries, build locally with stable Rust, Command Line Tools and Git.

```sh
cargo build --release --locked
./target/release/archsh demo
```

## Try the offline workflow

```sh
archsh --theme tokyo-night demo --question
```

**Answer a question.** Press **Enter** on the map, type `main` or `the last release` in the reply bar and press **Enter** again. The confirmation identifies the requester. Press **Space** to advance the demo. When several questions are open, press **!** and use **↑/↓** to select one before pressing **Enter**. **Esc** keeps a separate draft for each question.

**Try a revision.** Press **r** to reset the demo. Press **R** to see a sample change. **Enter** previews sign-off in its own component, **d** shows the changes, and **g** brings the diagram back. **Esc** returns to the draft. **Enter** saves a revision for approval. The offline demo illustrates one structural change and treats custom text as a literal instruction. Live projects send requests to the selected architect after you confirm.

**Find a command.** Press **Ctrl+P** or **:**. The palette opens on its categories, such as Appearance, Agent and View. **Enter** or **→** opens a category. Some entries are pages with their own list, such as the themes, the fonts and the agent settings. **←** closes an entry or returns to the one above. To search, type `theme`, `font`, `model`, `effort`, `skills` or `questions`. Use **↑/↓** to select, **Enter** to run and **Esc** to dismiss. Searching for a name such as `Nord` or `IBM Plex Mono` jumps to that preview. The palette shows the commands and shortcuts available in the current view. Inside an editor, **Ctrl+P** preserves the draft and **:** stays literal.

**Preview the design.** Run `archsh gallery` or search for `gallery` in the palette. The [offline gallery](docs/terminal/themes.html) shows the map, reply bar and proposed revision. No font downloads or provider logins are needed. In the app, preview a theme or font with **↑/↓** and press **Enter** to save. **Esc** cancels. Automatic colors respect `NO_COLOR`.

**Use the default font on a fresh machine.** Direct Apple Terminal sessions load JetBrains Mono Nerd Font temporarily for the current tab and restore the old font on exit. Elsewhere, open **Change font**, press **i** and confirm to install for your user, then select `JetBrainsMono Nerd Font` in your terminal profile. See [font setup](docs/fonts.md) for SSH, opt-out and manual configuration.

| Keys | Action |
| --- | --- |
| 1–9, 0, ↑/↓ | Select part, architect or agent. The single prompt bar follows that selection. |
| g, o, p | Architecture, execution order, plan |
| /, Esc | Prompt the selected agent during a run, revise an idle live plan, or leave the composer |
| R, E | Revise with AI or edit the plan manually in a live project |
| Ctrl+P, : | Browse commands and settings by category, or search them. Ctrl+P also works while you type. |
| !, M, F, u, h | Human questions, peer messages, filter by name, unresolved, hold queued delivery |
| c, m, e | Cycle provider, advertised model, effort. The message line names the result |
| s, Space, +, d | View skills, toggle, add Markdown or inline instructions, remove custom skill |
| E, T, D, P | Edit plan JSON, edit template, reset template, load project template |
| a, PgUp/PgDn | Inspect approval and scroll. Type the eight displayed characters and Enter. |
| n | Decline the proposal |
| l, d, v | Events, patch, Markdown review |
| z, x, w | Pause new dispatch, cancel, explicitly continue |
| t, q | Resume a stopped session in the foreground, detach the dashboard |
| ? | Key reference |

In the demo, Space simulates each wave, ←/→ navigates previous steps, and the first audit deliberately fails. Press **R**, preview and save the fix with **Enter** twice, then reapprove and finish. The demo has no network access, Git requirement or model charges. For a live project, ←/→ opens saved revisions. Structural JSON edits and CLI handoffs require a live project. The original interaction study is kept in [demo/](demo/).

## Change a flow by prompt

In a live project, select an assignment or press **0** for the whole flow. Press **R** and type a change, such as “Add a read-only documentation review after the writer and before sign-off.” Press **Enter** to inspect the request, including the previous proposal and committed context. Use **Tab** to switch architect, **F2** for the model and **F3** for supported effort. **Y** sends one planning request using your provider quota.

Compare **g** architecture, **o** order, **d** changes and **p** full plan. **Esc** returns to your prompt. **Enter** saves a new revision. Execution needs a separate approval with **a**. The previous revision remains available with **←**. Use **E** to edit the plan directly in your editor. [Workflow details](docs/workflow.md)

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

A proposal alone cannot start workers. Review the architecture and plan. Press **Enter** to answer an open planning question. Preview the payload and press **Y** to request a revised design. Inspect the proposal and save with **Enter** before approving. Customize the assignments and message routes before approving. The CLI equivalent is `archsh review FEATURE_ID` followed by `archsh approve FEATURE_ID` in a local terminal. Keep machine-generated results under review. Scope, path and revision checks are local. Agents receive scoped text files and return structured edits. Semantic checks reported by agents need independent verification. This release does not run arbitrary test commands or edit binary files.

The runner uses a private Git store and independent worktrees. It never pushes or merges into the parent. Inspect the final changes before using them.

```sh
archsh inspect FEATURE_ID
archsh messages FEATURE_ID
archsh diff FEATURE_ID > /tmp/archsh-review.patch
git apply --check /tmp/archsh-review.patch
```

Use `archsh --license` for the bundled terms. Contact [Can Artuc](mailto:c@canartuc.com) for enterprise use.

See [workflow and limitations](docs/workflow.md), [testing](docs/testing.md), [licensing review](docs/licensing-review.md), and [dependency notices](THIRD-PARTY-NOTICES.txt).
