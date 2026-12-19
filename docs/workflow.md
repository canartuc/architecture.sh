# Working on a feature

## Read the board

Run `archsh demo` in a terminal at least 80 columns wide and 24 lines high. Use `archsh demo --question` to jump to a decision. The dashboard draws cards, boxes, labels and routed connections with Ratatui in the terminal grid. No separate diagram service or image viewer is required.

- **The screen.** The first line names the feature and its revision, with the views at the right. One sentence below it says what the run does or needs now, such as “One step needs your answer.” The next line says what the view shows. The box at the bottom is the one place where you type. The last line names the keys that apply now, and **?** lists each key.
- **The board** is the first view of an approved plan. A plan that waits for your approval opens with its architecture (**g**). A step of the plan is a card. The boxed number is the place of the step in the order of the work, so each step comes after the steps that it waits for. A card is in one of four lanes. **Waiting** holds a step that did not start. **Working** holds a step in a turn, and a step that asked another step and waits for the answer. **Needs you** holds a step with a question for you, and a step that failed or has an unknown result. **Done** holds a step that passed. Each lane counts its steps with a unit, such as “3 steps”, so a count is never read as a step number.
- **A card** shows the number, the task, the agent and one line about the state: “ready to start”, “after step 2”, the turn of a working step, whom it asked, or what it writes. The card of a question shows the question. The selected card has a heavy border.
- **Marks.** ⏳ Waiting, 🏃 Working, 💬 Asking, ✅ Done, ❌ Failed and ❓ Unknown. 🙋 Needs you marks a question for you. While a turn runs, its mark alternates between 🏃 and 🚶, so a working agent is visibly active. During a coordination turn the sentence at the top says “The architect chooses the next step.” Nothing moves while no turn runs.
- **Select.** A digit selects a step by its number, and **0** selects the architect. For step 10 and above, type the two digits quickly. **j** and **k** select the next and the previous step. On the board, **↑/↓** scroll the cards and no other part of the screen. A bar at the right appears when a card is out of view.
- **Ctrl+P** opens the command palette on its categories. **Enter** or **→** opens a category or one of its pages, such as the list of [themes](themes.md), the list of [fonts](fonts.md) or the agent settings. **←** closes it. A category with a single command shows that command directly. Type to search every category for a view, a theme, a font or an agent setting. **↑/↓** selects a line and **Enter** runs a command. **Esc** closes the palette. While browsing you can also press **:**. Inside a draft, colons are ordinary text and **Ctrl+P** preserves your work.
- **g** shows the architecture of the solution, as the architect planned it. A box is a part with its state: new, changed or existing. A box names the steps that work on its part, and a new or changed part with no step says “no step”. An arrow is a relationship, and cycles are allowed. All boxes are on one screen at each size from 80 × 24. The app puts two parts with a relationship next to each other where it can. A large terminal has the state and the steps inside the box and a name on each arrow between neighbours. A small terminal has them in the border of the box, and its arrows have no names. There the relationships of the selected part get the rows below the drawing first, and the name and the purpose of the part take the rows that are left. **↑/↓** go from part to part. A double border marks the selected part, and the lines below the drawing give its purpose, its relationships, its steps and the stack of the chosen option. With no part selected, the lines give the plan of the architect and each relationship. A digit, **j** or **k** selects a step and the box of its part.
- **A high level.** The request tells the architect to return 1 to 9 parts: each component that the feature adds or changes, and each existing component that those parts use. A review or a test is a step on the part that it checks, and never a part. If a plan has more than nine parts, a box is a group of parts: one box for each slice in the order of the plan, and the ninth box takes the slices that are left. A group names its parts in the lines below.
- **Plans of an earlier version.** A plan that v0.4.0 or an earlier version saved has no states. Its boxes show the steps only, and its approval code stays the same. An earlier version cannot read a plan that this version saves, because a part there has a state.
- **o** shows the steps and their order. An arrow goes from a step to the step that waits for it. No step waits in a cycle.
- **Tab** goes through Board, Architecture, Plan and Messages. **Esc** returns to the board. Use **J/K** to scroll a text. A text stops at its last row, so one key goes back at once.
- **←/→** or **b/f** steps through saved revisions. Archived revisions are read-only. In the demo these keys step through simulated events.

In a Git checkout, `archsh` opens the list of the requests of that project. Each row names a request, its state and its ID. Use **n** for a new request, **Enter** for the selected one or **d** for the offline example. Outside a Git repository, `archsh` opens the example directly. A project is identified by its canonical checkout path. A new clone or a moved checkout has separate history.

## Review a planning request

1. Run `archsh doctor` and sign in directly with an installed provider. Run `archsh models claude` or `archsh models codex` to inspect the installed CLI's advertised settings. These operations can contact the provider for account and catalog information.
2. Run `archsh new`. Type the change, then use **Ctrl+P** to find architect settings. The shortcuts are **Tab** to switch architect, **F2** for the model and **F3** for supported effort. Default omits the corresponding override. Choose a model before cycling effort. An effort such as `xhigh` appears only if the CLI advertises it for that model.
3. Press **Enter** to inspect the request. Check the contents before sending anything. The snapshot uses the current committed Git tree. Uncommitted changes and untracked files stay out. On this screen, **m** and **e** also set the model and the effort. **o** switches between a request for three architectures and a request for a plan. Press **Esc** to edit or **Y** to send. This turn consumes provider quota. The direct `archsh options CLI FEATURE` and `archsh plan CLI FEATURE` commands send immediately.
4. With three architectures, [choose one](#choose-an-architecture). The architect then plans the option that you chose.
5. Read the board, **p** for the plan, **g** for the parts and **o** for the order. Use **c/m/e** on the selected step to change its CLI, model or effort. A line above the prompt box then names the settings now requested, such as `Codex / gpt-6-luna / low`. These keys and the keys of the skills change the screen only, and the title says “revision 2 · not saved”. The app saves all of them as one revision when you approve, change the plan or leave, so ten keys are one revision and not ten. The same key again chooses the saved setting, and then nothing is left to save. A saved revision never changes. **R** requests a changed plan. Review the prior proposal and committed context before sending with **Y**. Sending that request also consumes quota. The app preserves the template, budgets, surviving routes and per-part skills by ID. Requested settings follow a job only when its ID and provider still match. **E** edits the full plan in your local editor. Open questions prevent approval until addressed in a revision. **n** declines.

A missing worker CLI leaves the proposal available for reassignment. If the planning CLI cannot meet the required restrictions, import a proposal yourself. Manual proposals use the same schema and approval gate.

```sh
archsh schema > proposal-schema.json
archsh example > proposal.json
# Adapt proposal.json to your repository before importing.
id=$(archsh import codex proposal.json 'Prepare a Markdown review brief')
archsh review "$id"
archsh resume "$id"
```

## Choose an architecture

A new request asks the architect for three solution architectures before it asks for a plan. `archsh demo --options` shows the screen with a fixed sample and no provider.

- **The options.** The architect returns options A, B and C. Each option has a name, a summary of one or two sentences, one sentence each for the gain, the cost and the risk, an effort of small, medium or large, a stack, and parts with their relationships. A part is existing, changed or new. A new stack item is marked.
- **Plain text.** The request tells the architect to write ASD-STE100 Simplified Technical English: short sentences in the active voice, one fact in each sentence, and no words that sell. Vocabulary and voice are the architect's work, and the app does not check them.
- **What the app changes in a reply.** A reply uses quota, so the app does not refuse it for its form. It cuts a text that has more sentences than the limit, and it leaves out a relationship that names an unknown part. A line above the prompt box says what changed, such as `B summary cut to 2 sentences`, and the card of that option gets a mark. A sentence of more than 25 words and two options with the same stack and parts get a note and stay. `archsh options FEATURE_ID` prints the notes. The app refuses a reply that does not hold exactly the options A, B and C, and an option with an empty text, more than 8 stack items, more than 9 parts or no changed or new part. The message names the rule.
- **The screen** has the same frame as the board. The first line names the request, with the pages Options, Compare and Map at the right. The box at the bottom names the selected option and holds your prompt. The last line names the keys.
- **Compare.** **1**, **2**, **3**, **←/→** or **Tab** selects an option. **c** shows one Markdown table of all three. **g** shows the parts of the selected option as a map, where **↑/↓** selects a part. **↑/↓** scrolls the other pages. `archsh compare FEATURE_ID` prints the table, so `archsh compare FEATURE_ID > options.md` saves it. The app writes no file into your checkout.
- **Prompt.** **/** opens a prompt for the selected option. A long prompt goes on in the next row of the box. **Enter** shows a confirmation and **Y** sends the request. While the architect works, the screen counts the seconds, and **Esc** cancels the request. The architect gets the three options and your text, and it returns a changed version of the selected option. The app keeps the other two options as they are, also when the reply changes them. The card then shows what changed. When the architect returns the option as it was, the card says that your prompt changed nothing. You can prompt as often as you want. Each request uses quota.
- **Choose.** **Enter** and then **Y** ask the architect to plan the selected option. The plan holds the whole architecture of the option, with the existing parts. If the architect leaves out a part or a relationship of the option, the app adds it and the review says so. An option is a sketch and a plan holds work, so the two can still differ. The review names each changed or new part with no work in the plan, and each part that the option does not have. The chosen option becomes part of the plan and of the digest that you approve. A revision by the architect keeps it. If the app refuses a plan, the options stay open and the message names the rule.
- **Leave.** **q** or **Esc** saves the options and the selection. The project list shows the request with “3 options · choose one” until a plan exists. **Enter** on that row opens the options again.

A choice is not an approval. It starts one planning request and no worker. After the plan arrives, the review and the eight-character approval are the same as for a plan with no options. A later revision can change the parts, and you approve that revision on its own.

```sh
id=$(archsh options codex 'Add a usage example to README.md')
archsh compare "$id"
archsh prompt "$id" B 'Use one file'
archsh choose "$id" B
archsh resume "$id"
```

`archsh options FEATURE_ID` prints the stored record as JSON, with each prompt that you sent.

## Change the plan with a prompt

Select a step or press **0** for the whole plan. Press **R** to describe a change. **/** opens the same prompt on an idle live project. During a run, **/** writes to the selected agent. Pause with **z** and wait for active turns to finish before you change the plan.

For example, ask “Move sign-off into its own component and require the audit to finish before sign-off.” Press **Enter** to inspect the payload. This includes the original feature, the current committed snapshot, the previous proposal, your prompt and the IDs of the selected step and its part. Your message is kept separately from the original feature. The architect can revise connected components, so inspect the complete proposal. **Y** sends the request and consumes quota.

- The proposal is not saved yet. Inspect its parts with **g**, the order with **o**, the changes with **d**, and the full plan with **p**. **↑/↓** selects a step and **J/K** scrolls. The list of changes names each part by its name and each step by its number in the plan that holds it: the new plan, or the old one for a removed step. A line with **+** is new, a line with **−** is gone, and a line with **~** has a changed value. A list, such as the checks of a step or the risks, shows each item that it got and each that it lost. A new decision shows its new text. The earlier text is in the earlier revision.
- Press **Esc** to discard the proposal and keep the prompt. No project revision changes until you save.
- **Enter** saves a new revision in Review. A changed Git base or an intervening revision invalidates the preview. Workers require a fresh approval.
- The app repairs defects in a plan of the architect, and the review names each repair in a line that starts with `Changed by the app`. A job that has the ID of a part gets `-job` after its ID, in a first plan only. A job that writes and names its files in `outputs` only gets them as its paths. A job that does not write and names no path gets its references as paths, or the files of the jobs that it waits for. A job that writes only reads a file of another writer if it names that file in its references too. Two jobs that write one file become one job, which has the task, the files and the checks of both. The job that the other waits for stays, and the part of the other job can then have no step. A job that reads a file which another job writes waits for that writer when the two have no order. A part with no state gets one from its steps: changed if a step writes in it, existing if not. An existing part that a step writes in becomes a changed part. A part or a relationship of the chosen option that the plan left out goes back into the architecture.
- The review lists each part with its state. A new or changed part with no step has `no step` at the end of its line, so that you see it before you approve.
- A question of the architect about the plan appears in the prompt box and in **!**. Press **Enter**, type the answer and press **Enter** to preview it. **Y** asks the architect for a revised proposal. Save it after review. Further questions can be answered in the same way.

## Edit a revision manually

The exported plan contains the proposal, settings, template, skills, blocked routes, budgets and source information. Keep IDs stable for unchanged parts and jobs. A job is a step of the plan, and the screen shows its number in place of its ID. IDs are unique across parts, jobs and reserved names. Use `proposal.jobs[].cli` to change provider. The corresponding requested model and effort reset when the CLI changes. Set `needs` to the IDs of the jobs whose results a job must see. Explicitly include read-only reference files. A job that reads a file which another job writes needs an order with that writer, directly or transitively, and the paths must match exactly. After the writer, the job reads the new file. When the writer needs that job, the job reads the file as it is before the change. Only one writer may own a path, including case variants and file/directory overlaps.

```sh
archsh export "$id" > plan.json
# Edit plan.json locally.
archsh revise "$id" plan.json
archsh inspect "$id" 1
```

Each accepted change records a new revision. During review or a pause, leaving the editor without a change keeps the current revision, its approval and its progress. After a run has ended, an unchanged edit still starts a fresh revision. If an edited plan is refused, the next edit reopens your text. Approval applies to a single revision, feature, commit and plan digest. Old threads stay with the old revision. Pause before editing running work and let existing turns stop. A changed repository HEAD requires another review. Replanning starts fresh from the selected base commit. Previous unmerged patches remain available in history.

### Skills

Every part initially enables [Release It!](https://github.com/wondelai/skills/blob/main/release-it/SKILL.md) and [Tracer Bullets](https://github.com/wondelai/skills/blob/main/plugins/wondelai-skills/skills/pragmatic-programmer/references/tracer-bullets.md). The [bundled copies](../demo/skills/) are locally stored Markdown under their [own license](../demo/skills/LICENSE). Each step on that part receives its enabled texts.

Press **s** and select a skill. **Space** toggles it. **+** accepts `Name = instructions` or a local UTF-8 Markdown path up to 64 KiB. **d** removes a custom skill. These keys join the agent settings in one revision that is saved when you approve, change the plan or leave. Check the full text before approval. Local file contents are copied into the revision and sent to the assigned provider when enabled. Changes to the original file do not alter an existing revision. Skill instructions have no power to change file scope or grant permissions.

### Templates

The [default template](../templates/plan.md) can be replaced by a user file named `plan.md` under the state directory. **P** explicitly loads `.architecture/plan.md` from the project. **T** edits the current template with `VISUAL` or `EDITOR`, falling back to `vi`. **D** restores the bundled template. **p** previews the result. Templates accept `{feature}`, `{architect}`, `{decision}`, `{parts}`, `{steps}`, `{checks}` and `{questions}`. Use `{{` and `}}` for literal braces. Unknown fields and unbalanced braces are rejected.

## Approve and follow the run

Press **a** or run `archsh approve "$id"` in an interactive terminal. Read the review. It starts with the full code of the revision and your request. Then it lists the chosen architecture, the open questions, each step with its agent, its files, its checks and its skills, the risks, the parts and the relationships. The limits and the providers come last. Type the first eight characters of the code and press Enter. Pasted codes, ordinary messages, previous approvals and program output cannot authorize a revision.

The architect proposes actions. The runner validates them against the approved graph, records dispatch in SQLite and starts at most two workers per wave. A worker sees the approved task, enabled skills, scoped files, direct predecessor paths, the patch of each direct predecessor that wrote files, messages and permitted recipients. A reviewer can then tell a change from the rest of a file. Planning and work use structured, restricted CLI turns in temporary directories. Workers return typed edits and evidence with one result for each requested check. The reply schema of a worker turn fixes that number. A reply that reports no pass, no evidence or another number of results fails the evidence gate. The event keeps the reported verdict, the count and the findings, and it says when the evidence is empty. A reply whose evidence or check results hold a likely secret, a control character or a reasoning marker, or whose check result is empty, is dropped. The event names the kind without repeating the text. The application validates the complete edit set and applies it in a managed worktree. It runs Git scope and whitespace checks. The application never executes command strings proposed by a model.

The private Git store uses the same object format as the parent checkout, SHA-1 or SHA-256. Each predecessor result is an immutable commit in this store. Independent predecessor results are combined using Git's merge machinery. A conflict or missing evidence stops progress. A reviewer works on the exact prepared input and must return zero edits. When there is one final reviewer, the integrated result is the commit that reviewer received. Multiple terminal branches are combined for human inspection. Assign a final review depending on every branch if a single reviewed snapshot is required.

**What the app changes in a reply of a run.** A reply of a step or of the architect uses quota, so one message with a defect does not lose the reply. The app repairs the message where one repair exists, and it leaves the message out where none does. The activity names each change.

- A step that waits on a question with no wanted answer waits for the answer to that question.
- A step waits for one answer at a time. A new question closes the earlier one if its answer came. If not, the new question goes out as a message that needs no answer.
- A message that the step sent before, and returns again in other words, is left out. The first one counts.
- A message that cannot go out, such as one to a name that is not an ID, is left out. The rest of the reply counts.
- An entry that closes a thread does nothing when the sender did not ask that question, or when no answer came.
- A hold of the architect does not pause a run that waits for your answer and has no step that can start. You answer, and the run goes on.

The app still refuses a step that waits and asked no question, and a step that waits and returns edits.

### Talk to an agent

- During a run, **/** opens one full-width prompt for the selected agent. **↑/↓** changes the target and restores its draft. Use **←/→**, **Ctrl+A** and **Ctrl+E** to edit, or **Shift+↑/↓** to browse history. Enter queues a note for the next safe turn. **Esc** preserves the draft in this dashboard session. A note sent as a turn is ending can remain queued indefinitely. Use **M** to check delivery.
- **Enter** on the board opens the question of the selected step, or the next question that waits for you. To choose another, press **!** and use **↑/↓**. Type your answer, then press **Enter** to send it. **Esc** keeps the draft for that question. A line names the step that got your answer. **M** shows delivery. The requester must validate a delivered answer and resolve the thread. A step that read your answer and still waits asks again, and the box says so. The architect cannot answer a question that is addressed or escalated to you. A permission prompt must be handled through the provider's own UI.
- **M** opens the messages. Press Enter on an open blocking question to reply directly, including to a step that needs help. **F** filters by slice, part or job ID, **u** limits the list to open threads and **h** holds or releases a delivery. A hold cannot retract data already sent to a running process.
- **t** requests an interactive CLI resume after a structured session stops and the run lock is free. The dashboard leaves its alternate screen during the handoff. A provider can refuse if the session no longer exists or cannot be resumed in that directory. Returning to the dashboard preserves selection. Interactive results do not count as verification.

Messages stay within one approved feature and revision. All peers, the architect and human may communicate by default. Add directional pairs such as `["write","audit"]` to `denied` to narrow delivery. The architect sees the discussion for coordination. This can share content across providers. Use a single provider if data must stay with one service. The attempt-specific local MCP bridge supports direct delivery and acknowledgment. Structured replies and safe-turn inboxes work when a client does not use MCP.

The defaults are 48 messages per revision, a 4 KiB body and required-answer limit, and six automated replies per thread. The default turn limit is three automated turns per step, with a minimum of 48 and a maximum of 256. The turn limits include the architect. A plan is refused when its limit cannot cover every step, the architect's turns between stages and the final summary. Your answer to a blocking question is accepted after the message limit is reached. There is no currency guarantee. A blocking question releases the worker slot. Cyclic waits, unavailable recipients and timeouts trigger escalation. No model polls the inbox while a feature is idle. After a detached wait, use **w** or `archsh continue "$id"` to reconcile pending work.

### Inspect or stop

**l** shows the activity in plain sentences with the newest line first, **d** the verified patch and **v** the review, which lists each step in order with what it reported. **z** pauses new dispatch. **w** explicitly continues an approved pause or wait. **x** cancels a run. Already launched requests may still use quota. **q** leaves the screen. A started run goes on and can finish independently. Reopen with `archsh resume "$id"`. A turn stopped by a signal reports `Interrupted`. A turn that passes its limit reports `Timed out after N s`. An interrupted turn with no live runner is marked unknown on recovery. Inspect its evidence and worktree before a new revision. Recovery never repeats edits silently.

```sh
archsh messages "$id"
archsh inspect "$id"
archsh diff "$id" > review.patch
git apply --check review.patch
```

Inspect the patch and run the project's own tests before deciding what to integrate. The runner never merges into your parent checkout or pushes commits.

## When a run stops

A run can stop at the events below. Each row says what to do next.

| Event | What to do |
|---|---|
| Evidence gate failed · reported ... | The worker reported no pass, gave no evidence, or returned another number of check results. The event keeps its findings. Press **R** to revise the plan, or **E** to save an unchanged edit and try again in a new revision. |
| The reply was dropped: it holds ... | The reply held a likely secret, a control character, a reasoning marker or an empty check result, and nothing of it was kept. Try again in a new revision. |
| The step waits, but it asked no question. | The worker said that it waits and sent no question. Try again in a new revision. |
| A step that waits must not write files. | The worker said that it waits and returned edits. Try again in a new revision. |
| The architect paused the run. It needs you. | The architect held the run or asked for a change of the plan. The board shows its reason, and **l** shows the full text. Press **w** to continue as approved, or **R** to revise. |
| This run cannot continue. Change the plan and approve the new revision. | You pressed **w** on a run that stopped. Press **R** to change the plan, or **E** to save an unchanged edit, and approve the new revision. |

## Limits of this release

- macOS on Apple Silicon only. Use a trusted repository, trusted editor and trusted binaries on PATH. The tool does not protect against a hostile process running under your own account.
- Structured turns use the installed CLIs. Provider settings, entitlements, authentication providers and version compatibility can change. Explicit model and effort requests require advertised support. The dashboard asks each CLI for its models once per session when you change an agent's CLI, model or effort. A Claude Code alias is offered as the model it stands for, because the CLI can run another model for an alias. Reported settings stay unknown when omitted by the CLI. Planning runs Claude Code with plan permissions. A model under plan permissions refuses to return edits or to dispatch work, although both are only typed data for the application. Coordination and worker turns therefore run without plan permissions, with no built-in tools and with everything that would ask for permission denied. A worker's message bridge is the only tool allowed. Codex structured turns ignore user configuration to limit external integrations. They run in the read-only sandbox without shell, apps, plugins, hooks, image tools and sub-agents, and the message bridge is the only tool approved in advance. A Codex CLI that does not know one of these feature names cannot be restricted. `archsh doctor` then reports `structured false` and turns are refused. CLI authentication, data retention and usage terms still apply.
- Planning includes up to 64 eligible UTF-8 files, at most 32 KiB each and 96,000 bytes combined. Files named in the request come first, then a top-level README, then every directory in turn. The architect also gets a list of up to 1,000 committed paths with their sizes, so it can scope work on files outside the sample. A listed file of at most 32 KiB whose content cannot be shared is named as withheld instead, so a plan does not depend on a file that no worker can receive. Large trees, binary files, links, nonstandard paths, likely credentials and control characters can reduce or prevent coverage. A scoped file that cannot be supplied intact stops the worker. New paths use simple relative file names. Full text replacements are supported. Deletion, renames, arbitrary shell builds, binary editing and general test execution are outside this release.
- The secret filter is heuristic. Inspect planning data and every approved path, skill and message before sharing sensitive material. Provider session data can persist outside this application. Local history is unencrypted and belongs under `~/Library/Application Support/architecture.sh` or `ARCHSH_HOME`, which must be an absolute path. Back it up and restrict access. Uninstall preserves this directory.
- Provider evidence is a report. A successful turn does not prove that the project's build, security review or test suite passed. Verify the patch independently.
