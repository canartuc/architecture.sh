# architecture.sh offline demo

Run `python3 demo/demo.py` from the repository root in an 80 × 24 or larger terminal. This modified copy adds architecture and work order diagrams, step history and per-part skills to the original Python study. All agents, messages and approvals are simulated. No settings survive a reset or exit.

The opening view draws the Markdown review workflow in terminal cells. Numbered boxes are assigned parts. Rounded boxes show the Git snapshot and the REVIEW.md output. Select a part to highlight its connections. The diagram shows simulated status as work advances.

Press **g** for architecture, **o** for the execution prerequisites, or **p** for the full plan. Tab cycles through views. From the opening screen, **1–4** selects a part and **0** returns to the architect. A double border marks the selected part. Its connections use heavier strokes. Press **v** to preview the [sample Markdown brief](REVIEW.md). Use J/K to scroll the lower panel. Below 114 columns the agent rail folds away and the map uses the full width. The diagram layout is specific to the sample feature.

Press Enter for review. Select an agent with ↑/↓ and press **s** to edit skills for its part. From the architect, **s** starts at the first part. Tab moves between parts. All agents in a part share that part's choices.

- ↑/↓ selects a skill. Space toggles it. Enter previews the text. J/K scrolls. Esc returns.
- **+** accepts a name, inline instructions such as `Evidence = Check relative links`, a local UTF-8 Markdown path up to 64 KiB, or an HTTPS reference. Only local files and inline instructions supply custom text. URLs stay offline. Use **d** to remove a custom entry.
- **s** returns to the plan. Press **a** to review assignments and enabled skills. Use **J/K** to scroll and **Y** to approve.
- Space advances, M toggles messages, ←/→ or b/f navigates the simulation, r resets and q exits. Changing skills in review discards future steps. No skill is executed or installed.

Each part starts with [Release It!](https://github.com/wondelai/skills/blob/main/release-it/SKILL.md) and [Tracer Bullets](https://github.com/wondelai/skills/blob/main/plugins/wondelai-skills/skills/pragmatic-programmer/references/tracer-bullets.md) enabled. The latter is a standalone copy of a Pragmatic Programmer reference chapter. Both files are bundled under the [upstream MIT license](skills/LICENSE). The demo uses the [architecture.sh license](../LICENSE).

Run `python3 -m unittest discover -s demo -v` from the project root.

## CLI prompts and questions

One full-width prompt bar follows the selected assignment. Its title identifies the CLI, part and role. Select a part with **1–4**, the architect with **0**, or an individual agent with **↑/↓**. Press **/** to type. While typing, ↑/↓ changes the selection and restores that assignment's own draft and history. Enter records the prompt locally. Page Up/Down scrolls the focused history. Esc returns to the map. Each assignment and CLI pair keeps its own draft and messages in memory. No real process receives input. Prompts cannot change the approved plan, authorize a tool or answer a pending question.

Press **!** for Questions, separate from **M** for agent messages. A question identifies the sender, blocked work and what can still progress. Enter starts a reply, Enter again submits it and Esc preserves an unfinished draft. After submission, use ! or Esc to return to the map.

To start with a simulated question pending, run `python3 demo/demo.py --question`. From a fresh setup, press Enter, a, Y and Space three times. The third step resolves the peer conversation and raises the human question. While it is open, Space can finish Brief assembly. Once you answer, the summary can proceed.
