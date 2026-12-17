# Working on a feature

## Read the map

Run `archsh demo` in a terminal at least 80 columns wide and 24 lines high. Use `archsh demo --question` to jump to a decision. The dashboard draws boxes, labels and routed connections with Ratatui in the terminal grid. No separate diagram service or image viewer is required.

- **Ctrl+P** opens the command palette on its categories. **Enter** or **→** opens a category or one of its pages, such as the list of [themes](themes.md), the list of [fonts](fonts.md) or the agent settings. **←** closes it. A category with a single command shows that command directly. Type to search every category for a view, a theme, a font or an agent setting. **↑/↓** selects a line and **Enter** runs a command. **Esc** closes the palette. While browsing you can also press **:**. Inside a draft, colons are ordinary text and **Ctrl+P** preserves your work.
- Each assignment shows its state with a mark: ⏳ Pending, 🏃 Running, 💬 Waiting, ✅ Passed, ❌ Failed and ❓ Unknown. 🙋 marks a question for you. While a turn runs, its mark alternates between 🏃 and 🚶, so a working agent is visibly active. The architect row shows the same mark during a coordination turn, and the status line says `running`. Nothing moves while no turn runs.
- **g** shows components and their relationships. Cycles are allowed. A double border indicates selection. The details list names the incoming and outgoing links, including links outside the visible page.
- **o** shows assignments and their prerequisites. Arrows point from a prerequisite to the job that consumes it. Every job must be reachable without a cycle.
- **1–9** selects the first assignment of a part. **↑/↓** walks all assignments, including secondary reviewers and parts beyond the first nine. **0** selects the architect. **Tab** cycles the map, order and plan. Use **J/K** to scroll text.
- **←/→** or **b/f** steps through saved revisions. Archived revisions are read-only. In the demo these keys step through simulated events.

In a Git checkout, `archsh` opens the project's history. Use **n** for a new plan, Enter for the selected revision or **d** for the offline example. Outside a Git repository, `archsh` opens the example directly. A project is identified by its canonical checkout path. A new clone or a moved checkout has separate history.

## Review a planning request

1. Run `archsh doctor` and sign in directly with an installed provider. Run `archsh models claude` or `archsh models codex` to inspect the installed CLI's advertised settings. These operations can contact the provider for account and catalog information.
2. Run `archsh new`. Type the change, then use **Ctrl+P** to find architect settings. The shortcuts are **Tab** to switch architect, **F2** for the model and **F3** for supported effort. Default omits the corresponding override. Choose a model before cycling effort. An effort such as `xhigh` appears only if the CLI advertises it for that model.
3. Press **Enter** to inspect the request. Check the contents before sending anything. The snapshot uses the current committed Git tree. Uncommitted changes and untracked files stay out. On this screen, **m** and **e** also set the model and the effort. **o** switches between a request for three architectures and a request for a plan. Press **Esc** to edit or **Y** to send. This turn consumes provider quota. The direct `archsh options CLI FEATURE` and `archsh plan CLI FEATURE` commands send immediately.
4. With three architectures, [choose one](#choose-an-architecture). The architect then plans the option that you chose.
5. Read **p** for the plan, **g** for structure and **o** for order. Use **c/m/e** on the selected agent to change its CLI, model or effort. The message line then names the settings now requested, such as `Codex / gpt-6-luna / low`. **R** requests a new design. Review the prior proposal and committed context before sending with **Y**. Sending that request also consumes quota. The app preserves the template, budgets, surviving routes and per-part skills by ID. Requested settings follow a job only when its ID and provider still match. **E** edits the full plan in your local editor. Open questions prevent approval until addressed in a revision. **n** declines.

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
- **What the app changes in a reply.** A reply uses quota, so the app does not refuse it for its form. It cuts a text that has more sentences than the limit, and it leaves out a relationship that names an unknown part. A line below the cards says what changed, such as `B summary cut to 2 sentences`, and the card of that option gets a mark. A sentence of more than 25 words and two options with the same stack and parts get a note and stay. `archsh options FEATURE_ID` prints the notes. The app refuses a reply that does not hold exactly the options A, B and C, and an option with an empty text, more than 8 stack items, more than 9 parts or no changed or new part. The message names the rule.
- **Compare.** **1**, **2**, **3**, **←/→** or **Tab** selects an option. **c** shows one Markdown table of all three. **g** shows the parts of the selected option as a map, where **↑/↓** selects a part. **↑/↓** scrolls the other pages. `archsh compare FEATURE_ID` prints the table, so `archsh compare FEATURE_ID > options.md` saves it. The app writes no file into your checkout.
- **Prompt.** **/** opens a prompt for the selected option. **Enter** shows a confirmation and **Y** sends the request. The architect gets the three options and your text, and it returns a changed version of the selected option. The app keeps the other two options as they are, also when the reply changes them. The card then shows what changed. When the architect returns the option as it was, the card says that your prompt changed nothing. You can prompt as often as you want. Each request uses quota.
- **Choose.** **Enter** and then **Y** ask the architect to plan the selected option. An option is a sketch and a plan holds work, so the two can differ. The plan leaves out each part of the option that gets no job. The review then names each changed or new part with no work in the plan, and each part that the option does not have. The chosen option becomes part of the plan and of the digest that you approve. A revision by the architect keeps it. If the app refuses a plan, the options stay open and the message names the rule.
- **Leave.** **q** or **Esc** saves the options and the selection. The project list shows the request as `options` until a plan exists. **Enter** on that row opens the options again.

A choice is not an approval. It starts one planning request and no worker. After the plan arrives, the review and the eight-character approval are the same as for a plan with no options. A later revision can change the parts, and you approve that revision on its own.

```sh
id=$(archsh options codex 'Add a usage example to README.md')
archsh compare "$id"
archsh prompt "$id" B 'Use one file'
archsh choose "$id" B
archsh resume "$id"
```

`archsh options FEATURE_ID` prints the stored record as JSON, with each prompt that you sent.

## Revise the flow with a prompt

Select an assignment or press **0** for the whole flow. Press **R** to describe a change. **/** opens the same composer on an idle live project. During execution, **/** addresses the current agent. Pause dispatch with **z** and wait for active attempts to finish before changing the flow.

For example, ask “Move sign-off into its own component and require the audit to finish before sign-off.” Press **Enter** to inspect the payload. This includes the original feature, the current committed snapshot, the previous proposal, your prompt and the selected assignment and part IDs. Your message is kept separately from the original feature. The architect can revise connected components, so inspect the complete proposal. **Y** sends the request and consumes quota.

- Inspect the proposed architecture with **g**, prerequisites with **o**, additions and removals with **d**, and the full plan with **p**. **↑/↓** selects agents and **J/K** scrolls.
- Press **Esc** to discard the proposal and keep the prompt. No project revision changes until you save.
- **Enter** saves a new revision in Review. A changed Git base or an intervening revision invalidates the preview. Workers require a fresh approval.
- The app repairs two defects in a plan of the architect, and the review names each repair in a line that starts with `Changed by the app`. A job that has the ID of a part gets `-job` after its ID, in a first plan only. A job that reads a file which another job writes waits for that writer when the two have no order.
- A question during planning appears on the map and in **!**. Press **Enter**, type the answer and press **Enter** to preview it. **Y** asks the architect for a revised proposal. Save it after review. Further questions can be answered in the same way.

## Edit a revision manually

The exported plan contains the proposal, settings, template, skills, blocked routes, budgets and source information. Keep IDs stable for unchanged parts and assignments. IDs are unique across parts, jobs and reserved names. Use `proposal.jobs[].cli` to change provider. The corresponding requested model and effort reset when the CLI changes. Set `needs` to the IDs of the assignments whose results a job must see. Explicitly include read-only reference files. A job that reads a file which another job writes needs an order with that writer, directly or transitively, and the paths must match exactly. After the writer, the job reads the new file. When the writer needs that job, the job reads the file as it is before the change. Only one writer may own a path, including case variants and file/directory overlaps.

```sh
archsh export "$id" > plan.json
# Edit plan.json locally.
archsh revise "$id" plan.json
archsh inspect "$id" 1
```

Each accepted change records a new revision. During review or a pause, leaving the editor without a change keeps the current revision, its approval and its progress. After a run has ended, an unchanged edit still starts a fresh revision. If an edited plan is refused, the next edit reopens your text. Approval applies to a single revision, feature, commit and plan digest. Old threads stay with the old revision. Pause before editing running work and let existing turns stop. A changed repository HEAD requires another review. Replanning starts fresh from the selected base commit. Previous unmerged patches remain available in history.

### Skills

Every part initially enables [Release It!](https://github.com/wondelai/skills/blob/main/release-it/SKILL.md) and [Tracer Bullets](https://github.com/wondelai/skills/blob/main/plugins/wondelai-skills/skills/pragmatic-programmer/references/tracer-bullets.md). The [bundled copies](../demo/skills/) are locally stored Markdown under their [own license](../demo/skills/LICENSE). All assignments on that part receive its enabled texts.

Press **s** and select a skill. **Space** toggles it. **+** accepts `Name = instructions` or a local UTF-8 Markdown path up to 64 KiB. **d** removes a custom skill. Check the full text before approval. Local file contents are copied into the revision and sent to the assigned provider when enabled. Changes to the original file do not alter an existing revision. Skill instructions have no power to change file scope or grant permissions.

### Templates

The [default template](../templates/plan.md) can be replaced by a user file named `plan.md` under the state directory. **P** explicitly loads `.architecture/plan.md` from the project. **T** edits the current template with `VISUAL` or `EDITOR`, falling back to `vi`. **D** restores the bundled template. **p** previews the result. Templates accept `{feature}`, `{architect}`, `{decision}`, `{parts}`, `{steps}`, `{checks}` and `{questions}`. Use `{{` and `}}` for literal braces. Unknown fields and unbalanced braces are rejected.

## Approve and follow the run

Press **a** or run `archsh approve "$id"` in an interactive terminal. Inspect the mandatory summary and full digest. Type the eight requested characters and press Enter. Pasted codes, ordinary messages, previous approvals and program output cannot authorize a revision.

The architect proposes actions. The runner validates them against the approved graph, records dispatch in SQLite and starts at most two workers per wave. A worker sees the approved task, enabled skills, scoped files, direct predecessor paths, the patch of each direct predecessor that wrote files, messages and permitted recipients. A reviewer can then tell a change from the rest of a file. Planning and work use structured, restricted CLI turns in temporary directories. Workers return typed edits and evidence with one result for each requested check. The reply schema of a worker turn fixes that number. A reply that reports no pass, no evidence or another number of results fails the evidence gate. The event keeps the reported verdict, the count and the findings, and it says when the evidence is empty. A reply whose evidence or check results hold a likely secret, a control character or a reasoning marker, or whose check result is empty, is dropped. The event names the kind without repeating the text. The application validates the complete edit set and applies it in a managed worktree. It runs Git scope and whitespace checks. The application never executes command strings proposed by a model.

The private Git store uses the same object format as the parent checkout, SHA-1 or SHA-256. Each predecessor result is an immutable commit in this store. Independent predecessor results are combined using Git's merge machinery. A conflict or missing evidence stops progress. A reviewer works on the exact prepared input and must return zero edits. When there is one final reviewer, the integrated result is the commit that reviewer received. Multiple terminal branches are combined for human inspection. Assign a final review depending on every branch if a single reviewed snapshot is required.

### Talk to an agent

- During a run, **/** opens one full-width prompt for the selected agent. **↑/↓** changes the target and restores its draft. Use **←/→**, **Ctrl+A** and **Ctrl+E** to edit, or **Shift+↑/↓** to browse history. Enter queues a note for the next safe turn. **Esc** preserves the draft in this dashboard session. A note sent as a turn is ending can remain queued indefinitely. Use **M** to check delivery.
- **Enter** on the map opens the next pending human question. To choose another, press **!** and use **↑/↓**. Press **Enter** to open the reply field, type your answer, then press **Enter** to send it. **Esc** keeps the draft for that question. The confirmation names the recipient. **M** shows delivery. The requester must validate a delivered answer and resolve the thread. The architect cannot answer a question that is addressed or escalated to you. A permission prompt must be handled through the provider's own UI.
- **M** opens the timeline. Press Enter on an open blocking question to reply directly, including to a peer who needs help. **F** filters by slice, part or assignment, **u** limits it to unresolved threads and **h** holds or releases queued delivery. A hold cannot retract data already sent to a running process.
- **t** requests an interactive CLI resume after a structured session stops and the run lock is free. The dashboard leaves its alternate screen during the handoff. A provider can refuse if the session no longer exists or cannot be resumed in that directory. Returning to the dashboard preserves selection. Interactive results do not count as verification.

Messages stay within one approved feature and revision. All peers, the architect and human may communicate by default. Add directional pairs such as `["write","audit"]` to `denied` to narrow delivery. The architect sees the discussion for coordination. This can share content across providers. Use a single provider if data must stay with one service. The attempt-specific local MCP bridge supports direct delivery and acknowledgment. Structured replies and safe-turn inboxes work when a client does not use MCP.

The defaults are 48 messages per revision, a 4 KiB body and required-answer limit, and six automated replies per thread. The default turn limit is three automated turns per assignment, with a minimum of 48 and a maximum of 256. The turn limits include the architect. A plan is refused when its limit cannot cover every assignment, the architect's turns between stages and the final summary. Your answer to a blocking question is accepted after the message limit is reached. There is no currency guarantee. A blocking question releases the worker slot. Cyclic waits, unavailable recipients and timeouts trigger escalation. No model polls the inbox while a feature is idle. After a detached wait, use **w** or `archsh continue "$id"` to reconcile pending work.

### Inspect or stop

**l** shows recent events, **d** the verified patch and **v** the review brief. **z** pauses new dispatch. **w** explicitly continues an approved pause or wait. **x** cancels a run. Already launched requests may still use quota. **q** detaches the UI. A detached runner can finish independently. Reopen with `archsh resume "$id"`. A turn stopped by a signal reports `Interrupted`. A turn that passes its limit reports `Timed out after N s`. An interrupted turn with no live runner is marked unknown on recovery. Inspect its evidence and worktree before a new revision. Recovery never repeats edits silently.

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
| No approved route from A to B | A message was addressed to a name that is not an ID, or to a denied route. Try again in a new revision or change the denied routes. |
| Architect Hold ... or Architect RequestRevision ... | The run is paused with the architect's reason. Press **w** to continue as approved, or **R** to revise. |

## Limits of this release

- macOS on Apple Silicon only. Use a trusted repository, trusted editor and trusted binaries on PATH. The tool does not protect against a hostile process running under your own account.
- Structured turns use the installed CLIs. Provider settings, entitlements, authentication providers and version compatibility can change. Explicit model and effort requests require advertised support. The dashboard asks each CLI for its models once per session when you change an agent's CLI, model or effort. A Claude Code alias is offered as the model it stands for, because the CLI can run another model for an alias. Reported settings stay unknown when omitted by the CLI. Planning runs Claude Code with plan permissions. A model under plan permissions refuses to return edits or to dispatch work, although both are only typed data for the application. Coordination and worker turns therefore run without plan permissions, with no built-in tools and with everything that would ask for permission denied. A worker's message bridge is the only tool allowed. Codex structured turns ignore user configuration to limit external integrations. They run in the read-only sandbox without shell, apps, plugins, hooks, image tools and sub-agents, and the message bridge is the only tool approved in advance. A Codex CLI that does not know one of these feature names cannot be restricted. `archsh doctor` then reports `structured false` and turns are refused. CLI authentication, data retention and usage terms still apply.
- Planning includes up to 64 eligible UTF-8 files, at most 32 KiB each and 96,000 bytes combined. Files named in the request come first, then a top-level README, then every directory in turn. The architect also gets a list of up to 1,000 committed paths with their sizes, so it can scope work on files outside the sample. A listed file of at most 32 KiB whose content cannot be shared is named as withheld instead, so a plan does not depend on a file that no worker can receive. Large trees, binary files, links, nonstandard paths, likely credentials and control characters can reduce or prevent coverage. A scoped file that cannot be supplied intact stops the worker. New paths use simple relative file names. Full text replacements are supported. Deletion, renames, arbitrary shell builds, binary editing and general test execution are outside this release.
- The secret filter is heuristic. Inspect planning data and every approved path, skill and message before sharing sensitive material. Provider session data can persist outside this application. Local history is unencrypted and belongs under `~/Library/Application Support/architecture.sh` or `ARCHSH_HOME`, which must be an absolute path. Back it up and restrict access. Uninstall preserves this directory.
- Provider evidence is a report. A successful turn does not prove that the project's build, security review or test suite passed. Verify the patch independently.
