# architecture.sh

**Describe a change. Choose one of three architectures. Approve one exact plan. Claude Code and Codex do the work in isolated worktrees, and you review the patch.**

[![macOS](https://github.com/canartuc/architecture.sh/actions/workflows/check.yml/badge.svg)](https://github.com/canartuc/architecture.sh/actions/workflows/check.yml)

**v0.5.0 · macOS Apple Silicon · source-available** under the [Community License v1.0](LICENSE). See [enterprise eligibility](ENTERPRISE.md). The executable is `archsh`.

![The board of the offline demo. Four lanes hold six numbered cards. Step 2 is selected and waits for an answer.](docs/screenshots/board.png)

This is the offline demo, `archsh demo --question`. Each step of the plan is a card, and the boxed number is its place in the order. A card moves to the right as its step makes progress: Waiting, Working, Needs you, Done. Step 2 waits for you. Press **Enter**, type `main`, then press **Enter** to send. The demo needs no network, no Git and no provider login.

## What you get

- **Three architectures to choose from.** The architect proposes options A, B and C. Each option says what you gain, what you pay and what can go wrong, in one or two short sentences.
- **A board you can read at a glance.** Each step is a numbered card in one of four lanes. One sentence at the top says what the run does or needs now. The order shows which step waits for which.
- **The architecture of the solution on one screen.** The architect returns it with the plan: at most nine parts, each new, changed or existing, and what goes from one part to the other. A plan that waits for your approval opens with it.
- **Nothing starts without you.** You approve one exact revision by typing its eight characters. A changed plan or a moved Git base cancels the approval.
- **Two providers in one run.** Give each step to Claude Code or Codex. Agents can ask each other, the architect or you.
- **Your checkout stays as it is.** Results land in isolated Git worktrees. The app never merges and never pushes.
- **All of it in the terminal.** One prompt bar, a command palette, [ten themes](docs/themes.md) and [seven bundled fonts](docs/fonts.md). It fits a terminal of 80 × 24 and uses the room of a larger one.

## How it works

1. **Describe the change.** Run `archsh new` in a Git checkout and check the exact request before you send it.
2. **Choose an architecture.** The Claude Code or Codex CLI that you already use returns three options. Compare them, change one with a prompt, and choose.
3. **The architect plans.** It returns the parts, the relationships and the steps for the option that you chose.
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

### Watch the work on the board

The board at the top of this page is the first screen of a plan. It has four lanes, and each lane counts its steps:

| Lane | What is in it |
| --- | --- |
| **Waiting** | A step that did not start. Its card says “ready to start” or names the steps that it waits for, such as “after step 2”. |
| **Working** | A step in a turn. The mark of a working step moves between 🏃 and 🚶, so you see that it is active. |
| **Needs you** | A step with a question for you, and a step that failed or has an unknown result. The card of a question shows the question. |
| **Done** | A step that passed its checks. |

The count of a lane has its unit, such as “3 steps”, so you do not read it as a step number. Press a digit to select a step. For step 10 and above, type the two digits quickly. **j** and **k** select the next and the previous step. **↑/↓** scroll the cards and nothing else, and the bar at the right shows where you are. **Enter** answers the question that waits for you.

### See the architecture and what runs when

![The architecture of the offline demo. Five parts with their states, their steps and their relationships. The part of step 2 is selected.](docs/screenshots/map.png)

**g** shows the architecture of the solution, as the architect planned it. Each box is a part: new, changed or existing. A box names the steps that work on its part, and an arrow says what goes from one part to the other. All parts are on one screen at each terminal size. A small terminal has short boxes with the state and the steps in the border, and its arrows have no names. **↑/↓** go from part to part, and the lines under the drawing give the purpose, the relationships and the steps of the selected part.

The architect keeps the architecture at a high level: at most nine parts, with the existing parts that the solution uses. A review or a test is a step on the part that it checks, and never a box. If a plan has more than nine parts, each box is a group of parts.

![The order of the steps. Six boxes with arrows from a step to the step that waits for it.](docs/screenshots/order.png)

**o** shows the order. An arrow goes from a step to the step that waits for it. Each box has a state: ⏳ Waiting, 🏃 Working, 💬 Asking, ✅ Done, ❌ Failed and ❓ Unknown. 🙋 Needs you marks a question for you. **Tab** goes through Board, Architecture, Plan and Messages, and **Esc** returns to the board.

### Change the plan with a prompt

![A proposed revision. A new Handoff part is highlighted and the changes are listed below the architecture.](docs/screenshots/revision.png)

In a live project, select a step or press **0** for the whole plan. Press **R** and type a change, such as “Add a read-only documentation review after the writer and before sign-off.” Press **Enter** to inspect the request, including the previous proposal and committed context. Use **Tab** to switch architect, **F2** for the model and **F3** for supported effort. **Y** sends one planning request using your provider quota.

The proposal is not saved yet. Compare **g** architecture, **o** order, **d** changes and **p** plan. The list of changes names each step by its number and each part by its name. **Esc** returns to your prompt. **Enter** saves a new revision. The previous revision remains available with **←**. Use **E** to edit the plan directly in your editor. [Workflow details](docs/workflow.md)

### Approve one exact revision

![The approval screen. It lists the steps of the plan and asks for eight characters.](docs/screenshots/approval.png)

Press **a**. Read the review: your request, each step with its agent, its files and its checks, then the risks, the parts and the limits. Type the eight displayed characters and press **Enter**. Pasted codes, ordinary messages, earlier approvals and program output cannot authorize a revision. Saving a new revision always needs a fresh approval.

### Follow the conversation

![The message list. A question between two steps, its answer and a question for the human.](docs/screenshots/messages.png)

**M** opens the messages between the steps, the architect and you. **F** filters by name, **u** limits the list to open threads and **h** holds or releases a delivery. **!** lists the questions that wait for you. Press **Enter** on one to answer it. A message cannot approve a revision, change a scope or grant a permission.

### Find any command

![The command palette, open on the Appearance category.](docs/screenshots/palette.png)

Press **Ctrl+P** or **:**. The palette opens on its categories, such as Appearance, Agent and View. **Enter** or **→** opens a category. Some entries are pages with their own list, such as the themes, the fonts and the agent settings. **←** closes an entry or returns to the one above. To search, type `theme`, `font`, `model`, `effort`, `skills` or `questions`. Use **↑/↓** to select, **Enter** to run and **Esc** to dismiss. Searching for a name such as `Nord` or `IBM Plex Mono` jumps to that preview. The palette shows the commands and shortcuts available in the current view. Inside an editor, **Ctrl+P** preserves the draft and **:** stays literal.

### Pick a look

![Six of the ten themes: Catppuccin Mocha, Dracula, Nord, Gruvbox Dark, Solarized Light and GitHub Light.](docs/screenshots/themes.png)

Run `archsh gallery` or search for `gallery` in the palette. The [offline gallery](docs/terminal/themes.html) shows the board, the answer to a question and a proposed revision in every theme and font. No font downloads or provider logins are needed. In the app, preview a theme or font with **↑/↓** and press **Enter** to save. **Esc** cancels. Automatic colors respect `NO_COLOR`.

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

To remove the app, add `-s -- --uninstall` to the end of the line. Your project history stays on your Mac.

[Install details](docs/install.md) has the offline package, a different folder, the checks that the installer does, and a build from source.

## Update

Paste the install line again. It always gets the latest version:

```sh
curl -fsSL https://github.com/canartuc/architecture.sh/releases/latest/download/install.sh | sh
```

Your projects and plans stay as they are, and the new version reads them. If a check of the download fails, the version that you have stays in place.

The app makes no network calls of its own, so it does not tell you about a new version. `archsh --version` shows the version that you have, and the [releases page](https://github.com/canartuc/architecture.sh/releases) shows the latest one and what it changes. To hear about each release, choose **Watch**, **Custom**, **Releases** on the GitHub page.

## Try the offline demo

```sh
archsh --theme tokyo-night demo --question
```

**Answer a question.** Press **Enter** on the board, type `main` or `the last release` and press **Enter** again. A line names the step that got your answer. Press **Space** for the next step of the demo. When several questions are open, press **!** and use **↑/↓** to select one before you press **Enter**. **Esc** keeps a separate draft for each question.

**Try a revision.** Press **r** to reset the demo. Press **R** to see a sample change. **Enter** shows a proposal with sign-off in a part of its own, **d** shows the changes, and **g** brings the architecture back. **Esc** returns to the draft. **Enter** saves a revision for approval. The offline demo shows one change and keeps other text as a note. A live project sends the request to the architect after you confirm.

**Finish the run.** In the demo, **Space** goes to the next step, **←/→** go back and forward, and the first check of step 5 fails on purpose. Press **R**, show and save the fix with **Enter** twice, then approve again and finish. The demo has no network access, no Git requirement and no model charges. In a live project, **←/→** open saved revisions. An edit of the plan as JSON and the session of a step in its CLI need a live project. The original interaction study is kept in [demo/](demo/).

## Keys

| Keys | Action |
| --- | --- |
| 1–9, 0 | Select a step by its number, or the architect with 0. For step 10 and above, type the two digits quickly. |
| j, k | Next or previous step |
| ↑/↓ | Scroll the cards of the board. In a list, select. In the architecture, select a part. In the order, select a step. |
| J, K | Scroll a text |
| Tab, Esc | Next view: Board, Architecture, Plan, Messages. Esc returns to the board. |
| g, o, p | Architecture, order, plan |
| Enter | Answer the question that waits for you |
| / | Write to the selected step during a run. On an idle live plan, change the plan. |
| R, E | Change the plan with a prompt, or edit it as JSON in a live project |
| Ctrl+P, : | Browse commands and settings by category, or search them. Ctrl+P also works while you type. |
| !, M, F, u, h | Questions for you, messages, filter by name, open threads only, hold a delivery |
| c, m, e | Agent, model and effort of a step. A line names the result. |
| s, Space, +, d | Skills of a step: on or off, add a Markdown file or a line of instructions, remove |
| T, D, P | Edit the template, the default template, the project template |
| a | Approve: read the review, type the eight displayed characters, press Enter |
| n | Decline the plan |
| l, d, v | Activity, patch, review as Markdown |
| z, w, x | Pause, continue, cancel |
| t, q | Open the session of a step in its CLI. Leave the screen: a started run goes on. |
| ←, → | Earlier and later revisions |
| ? | All keys |

The keys of the settings and of the skills change the screen only. The app saves all of them as one revision when you approve, change the plan or leave.


## Work on a repository

Outside a Git repository, running `archsh` opens the offline sample. In a checkout, the same command lists the requests of that project. Press **n** to describe a change, **Enter** to open a request or **d** for the demo.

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

A proposal alone cannot start workers. Review the architecture, the board and the plan. Press **Enter** to answer an open question of the architect. Check the request and press **Y** to ask for a changed plan. Inspect the proposal and save with **Enter** before approving. Set the agent, the model and the skills of a step before approving. The CLI equivalent is `archsh review FEATURE_ID` followed by `archsh approve FEATURE_ID` in a local terminal. Keep machine-generated results under review. Scope, path and revision checks are local. Agents receive scoped text files and return structured edits. Semantic checks reported by agents need independent verification. This release does not run arbitrary test commands or edit binary files.

The runner uses a private Git store and independent worktrees. It never pushes or merges into the parent. Inspect the final changes before using them.

```sh
archsh inspect FEATURE_ID
archsh messages FEATURE_ID
archsh diff FEATURE_ID > /tmp/archsh-review.patch
git apply --check /tmp/archsh-review.patch
```

## Know the limits

- The architecture is the architect's proposal for one change. It is not derived from your code. A plan that an earlier version saved has no states, and its boxes show the steps only. An earlier version cannot read a plan that this version saves.
- Agents edit whole text files of up to 32 KiB. The app does not run builds or tests, and it does not edit binary files.
- An agent reports its own checks. Verify them yourself before you integrate a patch.
- Live requests use your provider quota. Each provider has its own terms and limits.

The [workflow guide](docs/workflow.md) has the full list, and a table of what to do [when a run stops](docs/workflow.md#when-a-run-stops).

## License

Use `archsh --license` for the bundled terms. Contact [Can Artuc](mailto:c@canartuc.com) for enterprise use.

See [workflow and limitations](docs/workflow.md), [testing](docs/testing.md), [licensing review](docs/licensing-review.md), and [dependency notices](THIRD-PARTY-NOTICES.txt).
