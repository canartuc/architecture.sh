# architecture.sh  /  macOS v0.1

This document records the broader design targets. See the [release workflow](docs/workflow.md) for implemented behavior and limitations. The interactive walkthrough uses a Markdown review brief. The filtered export scenario remains a regression test.

The unit of work is a feature. A session is one attempt to fulfill one assignment. Closing a terminal must never erase the architecture or the evidence behind a decision.

## The first five minutes

1. Open a repository in Ghostty or iTerm2 and run `archsh`. Home shows existing features, unfinished reviews and New feature. First run checks local tools without sending a provider request.
2. Enter “Let a user export the currently filtered report as CSV.” Pick the overall architect, CLI, model and effort. Show exactly what will be sent for planning. Ask about ambiguous constraints before accepting a plan.
3. Review a proposed design. For example, reuse the existing filtered query and stream CSV through the current authorization boundary. Compare the provider's proposed plan with the map. Edit a box or ask for a different design. Each planning turn is visible and user initiated.
4. Approve an exact revision. Work starts only when the architect requests ready assignments. Watch the rows change as real events arrive. Navigate to the writer, inspect its patch, then jump to the review finding and the snapshot it refers to.
5. The final screen lists delivered behavior, evidence, remaining risks, changed paths and unresolved issues. The user decides what to integrate. Never discard worktrees with unreviewed changes.

## Screen contract

| Region | Purpose | Behavior |
|---|---|---|
| Header | Identify repository, feature and revision | Show planning, awaiting approval, running, paused or ready for review. Keep unresolved requests visible. |
| Left rail | Preserve the whole structure | Pin architect. Group by slice, then named box, then compact agent rows. Roles and status always visible. Expand to see model and effort. |
| Main | Explain the selected item | Tabs for Architecture, Plan, Activity and Diff. Select a box to highlight upstream contracts and downstream impact. Enter opens detail. |
| Inspector | Answer what is happening and why | Show dependency names, last observed action and time, outputs, exact source revision and next action. Overlay on smaller screens. |
| Footer | Offer valid actions | Contextual keys with words. Approval is only available in review. No hidden automatic actions. |

At 120 columns reserve 32 for the rail and 1 for the divider. At 150+ allow a 36-column inspector. Below 100 keep selection in a compact list and toggle a full-width detail view with Tab. Keep the attention count visible everywhere. Distinguish state by words plus color. Dim live detail when stale. Never animate an idle screen. Preserve selection by stable ID across revisions. Compress large dependency graphs by slice, expand the selected path and disclose collapsed counts.

Suggested keys are j/k or arrows for movement, Enter for detail, Tab for panes, 1–4 for views, e to edit assignment, / to filter, ! for attention, t for a live terminal or resume choices, a for approval review and ? for help. When attached, pass keys through to the CLI. Tell the user the actual tmux detach key. Separate leaving the dashboard from stopping the run.

## Example assignment graph

| ID | Slice / box | Role | CLI | Needs | Handoff |
|---|---|---|---|---|---|
| A | Reporting / Export contract | Design | Claude | — | CSV fixture and access contract |
| B | Reporting / CSV writer | Build | Codex | A | Patch, tests and result commit |
| C | Workspace / Download action | Build | Codex | A | UI patch and interaction tests |
| D | Reporting / CSV writer | Review | Codex | B | Fixture comparison on B |
| E | Assurance / Release checks | Security | Codex | B, C, D | Access-control review of combined snapshot |
| F | Assurance / Release checks | Conformance | Claude | E | Evidence against accepted design |

An explicit data dependency may be transitive through a reviewer. Apply each upstream edit once. Read-only reviews reference an immutable tree. Require a fresh review when the reviewed tree changes. Reserve the final integrated tree before E and use that same tree for F. If a team wants a security review on the writer alone, declare B as its only prerequisite.

## Architecture of the application

| Boundary | Responsibility |
|---|---|
| Terminal UI | Ratatui draws cells in the host terminal. Crossterm handles input and resize. Do not embed libghostty or reimplement a terminal emulator. |
| Domain core | Pure Rust state transitions, ID resolution, graph validation, plan revisions and evidence rules. No network or provider dependency. |
| Local run owner | One owner per feature. Idle until events arrive. Keep an active run independent of UI detach via an on-demand child and a permission-restricted Unix socket. Stop after work settles. |
| Provider adapters | Discover, plan, coordinate, execute, cancel and reconcile. Execute argv directly. Translate only documented events into typed records. Keep a versioned fixture suite. |
| Repository service | Create isolated snapshots and worktrees. Never run generated shell commands for control operations. Keep refs under a dedicated namespace. |
| Store | Local SQLite transactions, schema versions and bounded event tail. Keep large artifacts separate, content-addressed. No source or transcripts in telemetry. |

Model the feature, architecture revision, slice, part, assignment, prerequisite, approval, attempt, event, evidence and decision separately. Stable IDs survive renames. Never use a display label as a foreign key. Key an attempt by feature, revision, assignment and attempt number. Track provider session ID, process start identity, workspace, source tree, result tree and last acknowledged event. Reconcile interrupted launches before allowing retry.

Store user state under ~/Library/Application Support/architecture.sh with private permissions. Project templates live at .architecture/plan.md when explicitly enabled. User fallback lives under the application support directory. Resolve template at proposal time, snapshot its bytes and keep the original provider-visible plan alongside the rendered version. The prototype's plan.md demonstrates the editable fields. In production render literal substitutions once, validate placeholders, limit input size and never evaluate templates as code.

## Dispatch and approval invariants

- Only the planner can run before approval. Its access is limited to gathering relevant read-only context and producing a proposal. A restricted planning fallback can send user-reviewed context as plain input with all tools disabled. If safe mode cannot be established, import a plan manually.
- Hash canonical validated plan data including feature, scopes, base revision, provider capabilities, assignments, edges, checks and template. An approval authorizes one revision. A stale action or old plan cannot authorize a new job.
- The architect reasons about ordering and evaluates results. The engine enforces the approved graph. An action carries revision, assignment, expected input tree, action kind and a short public rationale. Accept no shell command fields. Show a held action and the exact unmet condition.
- Dispatch requires active approval, matching input, all gates satisfied, a free slot, no conflicting writer and no active attempt. Persist the reserved attempt before spawn. A zero exit or idle CLI alone cannot satisfy acceptance criteria.
- A gate failure records the reason and evidence. Hold successors, let unaffected work continue where safe, and escalate scope changes. A quota or login problem is a user action, never an infinite retry loop.
- Put the baseline commit and a digest of every accepted input artifact on the review record. Invalidate affected descendants on upstream changes. Reuse unaffected work only after checking its input hashes and showing it in the new approval.
- A Git worktree separates files, not process privileges. Preserve native provider protections. Scope validation after a run detects drift and quarantines the result. Do not claim a sandbox unless one was enforced.

## Provider integration notes

| Capability | Claude Code | Codex |
|---|---|---|
| Existing account | User signs into the official CLI | User signs into Codex using ChatGPT |
| Interactive planning | Plan permissions | /plan |
| Structured proposal candidate | Print mode, plan permissions and --json-schema if compatible | codex exec with read-only sandbox and --output-schema if compatible |
| Model and effort | Probe --model and --effort for installed build and account | Probe model option and supported reasoning effort configuration |
| Interactive handoff | Official resume mechanism where available | Official resume mechanism where available |

Check combinations against the actual installed versions before sending real work. Structured output and native plan mode can differ. Tell the user which path was used. Never silently reroute a subscription session to API billing. A local application still transmits selected project context through the chosen provider. Expose data scope and respect each provider's terms.

## Official references to recheck at implementation

- [Claude Code CLI flags](https://code.claude.com/docs/en/cli-reference)
- [Claude Code planning](https://code.claude.com/docs/en/common-workflows)
- [Claude Code sign-in](https://code.claude.com/docs/en/authentication)
- [Anthropic distribution conditions](https://code.claude.com/docs/en/legal-and-compliance)
- [Codex authentication](https://developers.openai.com/codex/auth)
- [Codex plan command](https://developers.openai.com/codex/cli/slash-commands)
- [Codex structured runs](https://developers.openai.com/codex/noninteractive)

## Required v0.1 feature — direct agent conversations

Implement this alongside the scheduler. A handoff summary alone is insufficient. Every approved worker can address a peer directly by assignment ID, even across slices and providers. Support Claude ↔ Codex, same-provider peers, worker ↔ architect, and human participation. The architect sees the discussion and handles escalations. No coordinator turn is required to relay ordinary messages.

- Before approval show the allowed participants, cross-provider sharing and message budget. Default to the same approved feature and revision only. Allow the human to narrow routes. Never send a message to another feature or start a worker before approval.
- Give each attempt a scoped inbox and a directory of allowed recipients with role, part and ID. Provide local send, inbox, reply, acknowledge and escalate operations via a scoped stdio MCP adapter when available. Also implement a structured CLI turn fallback with typed outgoing messages and pending replies included as clearly delimited data on the next safe turn. No provider API keys, clipboard automation, terminal keystroke injection or transcript scraping. Show queued versus delivered honestly. Never interrupt a permission prompt. Never auto-wake paused, completed or unapproved runs.
- Store threads and ordered messages in the local database with message ID, idempotency key, thread ID, reply-to, feature, revision, sender and recipient attempt IDs, kind, body, scoped artifact references, timestamp and delivery state. Bind identity to the local session transport. Never trust a claimed sender. Atomically persist delivery and state transitions. Deduplicate retried sends and keep a cursor per recipient. Recover outstanding requests after restart. Archive stale threads on replan.
- Support question, answer, finding, decision proposal and escalation. An informational message never blocks. A blocking question names the required answer and pauses only its dependent work. Release the worker slot while waiting. The requester validates the answer and explicitly resolves the thread. A delivery receipt alone never resolves a question. No message can approve a plan, change scope, mark work verified, merge code or grant permissions.
- Limit message size, turns and cost. Default to 4 KiB per message and six automated replies per thread. Detect circular waits, duplicate requests, unavailable recipients and timeouts. Escalate once to the architect, then the human if unresolved. Never poll a model while waiting. Keep secrets, private reasoning and raw transcripts out of forwarded content. Resolve artifact references through access checks. Treat every message as untrusted input.
- Add a Messages view (M) with a feature timeline and filters by slice, part, assignment and unresolved status. Show sender → recipient, timestamp, question, replies, evidence, status and the affected dependency. Mark waiting agents in the left rail. Let humans reply, hold delivery or request a revision. Preserve a decision summary linked to the thread in the final review.
- Acceptance test with fake binaries and a real local transport. Codex implementing a download button asks the Claude CSV writer whether empty exports include headers. Claude answers directly with a fixture reference. The caller resumes only after resolution. An unrelated assignment progresses meanwhile. Repeat with providers reversed and two Codex sessions. Verify no relay model call, no dispatch before approval, no duplicate after restart, denial of forged or cross-feature sends, stale revision isolation, loop escalation and inability to approve via chat. Include this test in the first vertical slice and document real CLI coverage.

## Production model and effort selection

Added during demo review. The Python study has illustrative settings only.

- Give the architect and each assignment independent provider, model and effort selectors. Start at provider default and omit overrides in that mode.
- Derive the picker from installed CLI capabilities and available account metadata without starting a model turn. Refresh after provider or model changes and revalidate before dispatch. Include xhigh, max and other advertised levels where supported. Never cap the list at high or assume every provider supports the same scale.
- For Codex, use the [model/list metadata](https://developers.openai.com/codex/app-server/) over stdio when available. Read all pages of visible models and each model's supportedReasoningEfforts. A suggested default is not evidence of the session's effective value.
- For Claude Code, respect the installed version, [model-specific levels and policy limits](https://code.claude.com/docs/en/model-config). Flag support alone cannot establish that a model accepts an effort. Claude can reduce unsupported effort automatically.
- If discovery is incomplete, label uncertainty and retain provider default. Reject known invalid pairs. Never silently substitute another model or effort. If an explicit selection becomes unavailable, stop and request a new choice and approval.
- In the approval summary and attempt history distinguish requested settings from provider-confirmed effective settings. Mark unreported values unknown. If the provider reports a mismatch, flag the attempt, stop dependent dispatch and require human review.
- Test with provider fixtures offering different effort sets, including a model supporting xhigh and one omitting it. Cover policy caps, stale selection after switching models, unreported defaults, provider fallback and approval invalidation.

## Architecture is the default view

The first screen of a proposed or resumed feature must draw its architecture. Keep the diagram visible during review and execution, with assignments and status linked to the selected part. Show existing components and outputs alongside assigned parts. Label connection direction and meaning. Highlight incoming and outgoing connections on selection. Preserve the selected part across views and terminal resizes.

Keep the architecture graph distinct from the execution graph. For example, the CSV stream returns to the download action while both the UI and writer depend on the export contract for implementation. Offer a separate drawing of execution prerequisites and a full plan view. The production renderer must handle arbitrary approved revisions. The Python study uses fixed geometry for a Markdown review brief. The original CSV scenario remains a separate integration test. Component selection must work immediately when the map appears, including before entering review. Show the selected box and its connections through line weight as well as color.

## CLI prompts and questions for the human

Use one full-width prompt bar at the bottom of the architecture view. Its title follows the selected agent and identifies the provider, part, role and active attempt. The map, agent rail and prompt must always share one selection. Switching agents restores that session’s draft and history. Keep drafts and visible history separate by session. Show whether each prompt is attached, queued, unavailable or simulated. A focused prompt consumes typing before dashboard shortcuts. Preserve selection when returning to the map. Use supported provider transports for real sessions. Never type into an unrelated terminal or simulate a live attachment.

Give human questions a separate view from peer messages. Surface outstanding questions on the map with the provider, assignment, exact question and affected dependencies. Route each reply to its originating attempt, preserve drafts and distinguish submission from delivery and resolution. Unrelated work can progress. Permission requests belong to their provider's explicit permission flow. Ordinary replies cannot authorize tools, approve a plan or change its scope.
