# architecture.sh

**Describe a change. Choose one of three architectures. Approve one exact plan. Claude Code and Codex do the work in isolated worktrees, and you review the patch.**

[![macOS](https://github.com/canartuc/architecture.sh/actions/workflows/check.yml/badge.svg)](https://github.com/canartuc/architecture.sh/actions/workflows/check.yml)

**v0.3.0 · macOS Apple Silicon · source-available** under the [Community License v1.0](LICENSE). See [enterprise eligibility](ENTERPRISE.md). The executable is `archsh`.

![The architecture map of the offline demo. Part 2 is selected and waits for an answer.](docs/screenshots/map.png)

This is the offline demo, `archsh demo --question`. Part 2 is waiting for you. Press **Enter**, type `main`, then press **Enter** to send. Press **1–4** to select a part and highlight its connections. The demo needs no network, no Git and no provider login.

## What you get

- **Three architectures to choose from.** The architect proposes options A, B and C. Each option says what you gain, what you pay and what can go wrong, in one or two short sentences.
- **A plan you can read.** The map shows the parts that a change works on and the relationships that the architect names between them. A separate work order shows which assignments can run in parallel.
- **Nothing starts without you.** You approve one exact revision by typing its eight characters. A changed plan or a moved Git base cancels the approval.
- **Two providers in one run.** Give each assignment to Claude Code or Codex. Agents can ask each other, the architect or you.
- **Your checkout stays as it is.** Results land in isolated Git worktrees. The app never merges and never pushes.
- **All of it in the terminal.** One prompt bar, a command palette, [ten themes](docs/themes.md) and [seven bundled fonts](docs/fonts.md). It fits a terminal of 80 × 24 and uses the room of a larger one.

## How it works

1. **Describe the change.** Run `archsh new` in a Git checkout and check the exact request before you send it.
2. **Choose an architecture.** The Claude Code or Codex CLI that you already use returns three options. Compare them, change one with a prompt, and choose.
3. **The architect plans.** It returns the parts, relationships and assignments for the option that you chose.
4. **You review and approve.** Change models, effort, skills and message routes first. A choice or a proposal alone cannot start workers.
5. **Workers run.** The runner checks every dispatch against the approved plan. Each agent gets scoped text files and returns edits and evidence.
6. **You inspect the patch.** `archsh diff` prints it. You decide what to integrate.

## A tour

Every picture below is a frame of the offline demo, so you can reach each one yourself.

### Choose one of three architectures

![Three options side by side. Option A is selected and recommended.](docs/screenshots/options.png)

Run `archsh demo --options` to open this screen offline. Each card has a summary, then **+** the gain, **-** the cost and **!** the risk, then the stack and the parts. Press **1**, **2** or **3** to select an option, and **g** to see its parts as a map.

![The comparison of the three options as a Markdown table.](docs/screenshots/compare.png)

**c** compares the options in one Markdown table. `archsh compare FEATURE_ID > options.md` writes the same table to a file. To change an option, select it, press **/** and type, such as “Use SQLite and no server.” The architect changes that option only. **Enter** asks the architect to plan the selected option. Each request needs a capital **Y** because it uses your provider quota. A choice is not an approval.

### See what runs when

![The execution order. Six assignments with their prerequisites and a status mark each.](docs/screenshots/order.png)

**o** shows assignments and their prerequisites. An arrow points from a prerequisite to the job that consumes it. Each assignment carries a mark: ⏳ Pending, 🏃 Running, 💬 Waiting, ✅ Passed, ❌ Failed and ❓ Unknown. 🙋 marks a question for you. The mark of a running turn moves, so a working agent is visibly active.

### Change the flow with a prompt

![A proposed revision. A new Handoff part is highlighted and the changes are listed below the map.](docs/screenshots/revision.png)

In a live project, select an assignment or press **0** for the whole flow. Press **R** and type a change, such as “Add a read-only documentation review after the writer and before sign-off.” Press **Enter** to inspect the request, including the previous proposal and committed context. Use **Tab** to switch architect, **F2** for the model and **F3** for supported effort. **Y** sends one planning request using your provider quota.

Compare **g** architecture, **o** order, **d** changes and **p** full plan. **Esc** returns to your prompt. **Enter** saves a new revision. The previous revision remains available with **←**. Use **E** to edit the plan directly in your editor. [Workflow details](docs/workflow.md)

### Approve one exact revision

![The approval screen. It lists the plan and asks for eight characters.](docs/screenshots/approval.png)

Press **a**. Read the summary and the full digest, type the eight displayed characters and press **Enter**. Pasted codes, ordinary messages, earlier approvals and program output cannot authorize a revision. Saving a new revision always needs a fresh approval.

### Follow the conversation

![The message timeline. A peer question, its answer and a question for the human.](docs/screenshots/messages.png)

**M** opens the timeline of messages between agents, the architect and you. **F** filters by name, **u** limits the list to unresolved threads and **h** holds or releases queued delivery. **!** lists the questions that wait for you. Press **Enter** on one to answer it. A message cannot approve a revision, change a scope or grant a permission.

### Find any command

![The command palette, open on the Appearance category.](docs/screenshots/palette.png)

Press **Ctrl+P** or **:**. The palette opens on its categories, such as Appearance, Agent and View. **Enter** or **→** opens a category. Some entries are pages with their own list, such as the themes, the fonts and the agent settings. **←** closes an entry or returns to the one above. To search, type `theme`, `font`, `model`, `effort`, `skills` or `questions`. Use **↑/↓** to select, **Enter** to run and **Esc** to dismiss. Searching for a name such as `Nord` or `IBM Plex Mono` jumps to that preview. The palette shows the commands and shortcuts available in the current view. Inside an editor, **Ctrl+P** preserves the draft and **:** stays literal.

### Pick a look

![Six of the ten themes: Catppuccin Mocha, Dracula, Nord, Gruvbox Dark, Solarized Light and GitHub Light.](docs/screenshots/themes.png)

Run `archsh gallery` or search for `gallery` in the palette. The [offline gallery](docs/terminal/themes.html) shows the map, reply bar and proposed revision in every theme and font. No font downloads or provider logins are needed. In the app, preview a theme or font with **↑/↓** and press **Enter** to save. **Esc** cancels. Automatic colors respect `NO_COLOR`.

Direct Apple Terminal sessions load JetBrains Mono Nerd Font temporarily for the current tab and restore the old font on exit. Elsewhere, open **Change font**, press **i** and confirm to install for your user, then select `JetBrainsMono Nerd Font` in your terminal profile. See [font setup](docs/fonts.md) for SSH, opt-out and manual configuration.

## Install

Paste this line in Terminal on an Apple Silicon Mac:

```sh
curl -fsSL https://github.com/canartuc/architecture.sh/releases/latest/download/install.sh | sh
```

The installer prints the next step. Then open the offline sample:

```sh
archsh demo --question
```

To update, paste the same line again. To remove the app, add `-s -- --uninstall` to the end of the line. Your project history stays on your Mac.

[Install details](docs/install.md) has the offline package, a different folder, the checks that the installer does, and a build from source.

## Try the offline demo

```sh
archsh --theme tokyo-night demo --question
```

**Answer a question.** Press **Enter** on the map, type `main` or `the last release` in the reply bar and press **Enter** again. The confirmation identifies the requester. Press **Space** to advance the demo. When several questions are open, press **!** and use **↑/↓** to select one before pressing **Enter**. **Esc** keeps a separate draft for each question.

**Try a revision.** Press **r** to reset the demo. Press **R** to see a sample change. **Enter** previews sign-off in its own component, **d** shows the changes, and **g** brings the diagram back. **Esc** returns to the draft. **Enter** saves a revision for approval. The offline demo illustrates one structural change and treats custom text as a literal instruction. Live projects send requests to the selected architect after you confirm.

**Finish the run.** In the demo, Space simulates each wave, ←/→ navigates previous steps, and the first audit deliberately fails. Press **R**, preview and save the fix with **Enter** twice, then reapprove and finish. The demo has no network access, Git requirement or model charges. For a live project, ←/→ opens saved revisions. Structural JSON edits and CLI handoffs require a live project. The original interaction study is kept in [demo/](demo/).

## Keys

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
| a, ↑/↓ | Inspect approval and scroll. Type the eight displayed characters and Enter. |
| n | Decline the proposal |
| l, d, v | Events, patch, Markdown review |
| z, x, w | Pause new dispatch, cancel, explicitly continue |
| t, q | Resume a stopped session in the foreground, detach the dashboard |
| ? | Key reference |


## Work on a repository

Outside a Git repository, running `archsh` opens the offline sample. In a checkout, the same command opens project history. Press **n** to describe a feature or **d** for the demo.

Use a trusted Git repository with a commit and an up-to-date Git supporting `merge-tree --write-tree`. Sign in to your installed CLI. Each provider has separate usage terms and limits. Model requests use quota. Run `archsh doctor` to check availability, then `archsh new`. Use Tab to choose the architect and Enter to inspect the exact request. On that screen, **m** and **e** set the model and the effort, and **o** skips the three options. Y sends the request. The commands below send immediately.

```sh
archsh doctor
archsh models codex
archsh preview 'Add a usage example to README.md'
archsh options codex 'Add a usage example to README.md'
archsh compare FEATURE_ID
archsh prompt FEATURE_ID B 'Use one file'
archsh choose FEATURE_ID B
archsh list
archsh resume FEATURE_ID
```

`archsh plan codex 'FEATURE'` asks for a plan with no options first.

A proposal alone cannot start workers. Review the architecture and plan. Press **Enter** to answer an open planning question. Preview the payload and press **Y** to request a revised design. Inspect the proposal and save with **Enter** before approving. Customize the assignments and message routes before approving. The CLI equivalent is `archsh review FEATURE_ID` followed by `archsh approve FEATURE_ID` in a local terminal. Keep machine-generated results under review. Scope, path and revision checks are local. Agents receive scoped text files and return structured edits. Semantic checks reported by agents need independent verification. This release does not run arbitrary test commands or edit binary files.

The runner uses a private Git store and independent worktrees. It never pushes or merges into the parent. Inspect the final changes before using them.

```sh
archsh inspect FEATURE_ID
archsh messages FEATURE_ID
archsh diff FEATURE_ID > /tmp/archsh-review.patch
git apply --check /tmp/archsh-review.patch
```

## Know the limits

- The map is the architect's proposal for one change. It is not derived from your code, and it draws only parts that an assignment works on.
- Agents edit whole text files of up to 32 KiB. The app does not run builds or tests, and it does not edit binary files.
- An agent reports its own checks. Verify them yourself before you integrate a patch.
- Live requests use your provider quota. Each provider has its own terms and limits.

The [workflow guide](docs/workflow.md) has the full list, and a table of what to do [when a run stops](docs/workflow.md#when-a-run-stops).

## License

Use `archsh --license` for the bundled terms. Contact [Can Artuc](mailto:c@canartuc.com) for enterprise use.

See [workflow and limitations](docs/workflow.md), [testing](docs/testing.md), [licensing review](docs/licensing-review.md), and [dependency notices](THIRD-PARTY-NOTICES.txt).
