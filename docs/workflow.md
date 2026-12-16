# Working on a feature

## Read the map

Run `archsh demo` in a terminal at least 80 columns wide and 24 lines high. Use `archsh demo --question` to jump to a decision. The dashboard draws boxes, labels and routed connections with Ratatui in the terminal grid. No separate diagram service or image viewer is required.

- **g** shows components and their relationships. Cycles are allowed. A double border indicates selection. The details list names the incoming and outgoing links, including links outside the visible page.
- **o** shows assignments and their prerequisites. Arrows point from a prerequisite to the job that consumes it. Every job must be reachable without a cycle.
- **1–9** selects the first assignment of a part. **↑/↓** walks all assignments, including secondary reviewers and parts beyond the first nine. **0** selects the architect. **Tab** cycles the map, order and plan. Use **Page Up/Down** or **J/K** to scroll text.
- **←/→** or **b/f** steps through saved revisions. Archived revisions are read-only. In the demo these keys step through simulated events.

In a Git checkout, `archsh` opens the project's history. Use **n** for a new plan, Enter for the selected revision or **d** for the offline example. Outside a Git repository, `archsh` opens the example directly. A project is identified by its canonical checkout path. A new clone or a moved checkout has separate history.

## Review a planning request

1. Run `archsh doctor` and sign in directly with an installed provider. Run `archsh models claude` or `archsh models codex` to inspect the installed CLI's advertised settings. These operations can contact the provider for account and catalog information.
2. Run `archsh new`. Type the change, use **Tab** to switch architect, **F2** for the model and **F3** for supported effort. Default omits the corresponding override. Choose a model before cycling effort. An effort such as `xhigh` appears only if the CLI advertises it for that model.
3. Press **Enter** to inspect the planning payload. Check the contents before sending anything. The snapshot uses the current committed Git tree. Uncommitted changes and untracked files stay out. Press **Esc** to edit or **Y** to send. This turn consumes provider quota. The direct `archsh plan CLI FEATURE` command sends immediately.
4. Read **p** for the plan, **g** for structure and **o** for order. Use **c/m/e** on the selected agent to change its CLI, model or effort. **R** requests a new design. Review the prior proposal and committed context before sending with **Y**. Sending that request also consumes quota. The app preserves the template, budgets, surviving routes and per-part skills by ID. Requested settings follow a job only when its ID and provider still match. **E** edits the full plan in your local editor. Open questions prevent approval until addressed in a revision. **n** declines.

A missing worker CLI leaves the proposal available for reassignment. If the planning CLI cannot meet the required restrictions, import a proposal yourself. Manual proposals use the same schema and approval gate.

```sh
archsh schema > proposal-schema.json
archsh example > proposal.json
# Adapt proposal.json to your repository before importing.
id=$(archsh import codex proposal.json 'Prepare a Markdown review brief')
archsh review "$id"
archsh resume "$id"
```

## Edit a revision

The exported plan contains the proposal, settings, template, skills, blocked routes, budgets and source information. Keep IDs stable for unchanged parts and assignments. IDs are unique across parts, jobs and reserved names. Use `proposal.jobs[].cli` to change provider. The corresponding requested model and effort reset when the CLI changes. Set `needs` to the IDs of the assignments whose results a job must see. Explicitly include read-only reference files. If a job reads another job’s output, its dependencies must include the writer directly or transitively, and the paths must match exactly. Only one writer may own a path, including case variants and file/directory overlaps.

```sh
archsh export "$id" > plan.json
# Edit plan.json locally.
archsh revise "$id" plan.json
archsh inspect "$id" 1
```

Each accepted change records a new revision. Approval applies to a single revision, feature, commit and plan digest. Old threads stay with the old revision. Pause before editing running work and let existing turns stop. A changed repository HEAD requires another review. Replanning starts fresh from the selected base commit. Previous unmerged patches remain available in history.

### Skills

Every part initially enables [Release It!](https://github.com/wondelai/skills/blob/main/release-it/SKILL.md) and [Tracer Bullets](https://github.com/wondelai/skills/blob/main/plugins/wondelai-skills/skills/pragmatic-programmer/references/tracer-bullets.md). The [bundled copies](../demo/skills/) are locally stored Markdown under their [own license](../demo/skills/LICENSE). All assignments on that part receive its enabled texts.

Press **s** and select a skill. **Space** toggles it. **+** accepts `Name = instructions` or a local UTF-8 Markdown path up to 64 KiB. **d** removes a custom skill. Check the full text before approval. Local file contents are copied into the revision and sent to the assigned provider when enabled. Changes to the original file do not alter an existing revision. Skill instructions have no power to change file scope or grant permissions.

### Templates

The [default template](../templates/plan.md) can be replaced by a user file named `plan.md` under the state directory. **P** explicitly loads `.architecture/plan.md` from the project. **T** edits the current template with `VISUAL` or `EDITOR`, falling back to `vi`. **D** restores the bundled template. **p** previews the result. Templates accept `{feature}`, `{architect}`, `{decision}`, `{parts}`, `{steps}`, `{checks}` and `{questions}`. Use `{{` and `}}` for literal braces. Unknown fields and unbalanced braces are rejected.

## Approve and follow the run

Press **a** or run `archsh approve "$id"` in an interactive terminal. Inspect the mandatory summary and full digest. Type the eight requested characters and press Enter. Pasted codes, ordinary messages, previous approvals and program output cannot authorize a revision.

The architect proposes actions. The runner validates them against the approved graph, records dispatch in SQLite and starts at most two workers per wave. A worker sees the approved task, enabled skills, scoped files, direct predecessor paths, messages and permitted recipients. Planning and work use structured, restricted CLI turns in temporary directories. Workers return typed edits and evidence. The application validates the complete edit set and applies it in a managed worktree. It runs Git scope and whitespace checks. The application never executes command strings proposed by a model.

The private Git store uses the same object format as the parent checkout, SHA-1 or SHA-256. Each predecessor result is an immutable commit in this store. Independent predecessor results are combined using Git's merge machinery. A conflict or missing evidence stops progress. A reviewer works on the exact prepared input and must return zero edits. When there is one final reviewer, the integrated result is the commit that reviewer received. Multiple terminal branches are combined for human inspection. Assign a final review depending on every branch if a single reviewed snapshot is required.

### Talk to an agent

- **/** opens one full-width prompt for the selected agent. **↑/↓** changes the target and restores its draft. Use **←/→**, Home and End to edit, or Page Up and Page Down to browse history. Enter queues a note for the next safe turn. **Esc** preserves the draft in this dashboard session. A note sent as a turn is ending can remain queued indefinitely. Use **M** to check delivery.
- **!** opens human questions. Select one, press Enter, type an answer and press Enter again. Each draft is bound to the original question. The requester must validate a delivered answer and resolve the thread. A permission prompt must be handled through the provider's own UI.
- **M** opens the timeline. Press Enter on an open blocking question to reply directly, including to a peer who needs help. **F** filters by slice, part or assignment, **u** limits it to unresolved threads and **h** holds or releases queued delivery. A hold cannot retract data already sent to a running process.
- **t** requests an interactive CLI resume after a structured session stops and the run lock is free. The dashboard leaves its alternate screen during the handoff. A provider can refuse if the session no longer exists or cannot be resumed in that directory. Returning to the dashboard preserves selection. Interactive results do not count as verification.

Messages stay within one approved feature and revision. All peers, the architect and human may communicate by default. Add directional pairs such as `["write","audit"]` to `denied` to narrow delivery. The architect sees the discussion for coordination. This can share content across providers. Use a single provider if data must stay with one service. The attempt-specific local MCP bridge supports direct delivery and acknowledgment. Structured replies and safe-turn inboxes work when a client does not use MCP.

The defaults are 48 automated turns and 48 messages per revision, a 4 KiB body and required-answer limit, and six automated replies per thread. The turn limits include the architect. There is no currency guarantee. A blocking question releases the worker slot. Cyclic waits, unavailable recipients and timeouts trigger escalation. No model polls the inbox while a feature is idle. After a detached wait, use **w** or `archsh continue "$id"` to reconcile pending work.

### Inspect or stop

**l** shows recent events, **d** the verified patch and **v** the review brief. **z** pauses new dispatch. **w** explicitly continues an approved pause or wait. **x** cancels a run. Already launched requests may still use quota. **q** detaches the UI. A detached runner can finish independently. Reopen with `archsh resume "$id"`. An interrupted turn with no live runner is marked unknown on recovery. Inspect its evidence and worktree before a new revision. Recovery never repeats edits silently.

```sh
archsh messages "$id"
archsh inspect "$id"
archsh diff "$id" > review.patch
git apply --check review.patch
```

Inspect the patch and run the project's own tests before deciding what to integrate. The runner never merges into your parent checkout or pushes commits.

## Limits of this release

- macOS on Apple Silicon only. Use a trusted repository, trusted editor and trusted binaries on PATH. The tool does not protect against a hostile process running under your own account.
- Structured turns use the installed CLIs. Provider settings, entitlements, authentication providers and version compatibility can change. Explicit model and effort requests require advertised support. Reported settings stay unknown when omitted by the CLI. Codex structured turns ignore user configuration to limit external integrations. CLI authentication, data retention and usage terms still apply.
- Planning includes up to 64 eligible UTF-8 files, at most 32 KiB each and 96,000 bytes combined. Large trees, binary files, links, nonstandard paths, likely credentials and control characters can reduce or prevent coverage. A scoped file that cannot be supplied intact stops the worker. New paths use simple relative file names. Full text replacements are supported. Deletion, renames, arbitrary shell builds, binary editing and general test execution are outside this release.
- The secret filter is heuristic. Inspect planning data and every approved path, skill and message before sharing sensitive material. Provider session data can persist outside this application. Local history is unencrypted and belongs under `~/Library/Application Support/architecture.sh` or `ARCHSH_HOME`. Back it up and restrict access. Uninstall preserves this directory.
- Provider evidence is a report. A successful turn does not prove that the project's build, security review or test suite passed. Verify the patch independently.
