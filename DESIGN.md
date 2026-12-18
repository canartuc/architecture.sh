# architecture.sh  /  macOS v0.1

This document records the broader design targets. See the [release workflow](docs/workflow.md) for implemented behavior and limitations. The interactive walkthrough uses a Markdown review brief. The filtered export scenario remains a regression test.

The unit of work is a feature. A session is one attempt to fulfill one assignment. Closing a terminal must never erase the architecture or the evidence behind a decision.

## The first five minutes

1. Open a repository in Ghostty or iTerm2 and run `archsh`. Home lists the requests of the project, each with its state, and **n** starts a new one. First run checks local tools without sending a provider request.
2. Enter “Let a user export the currently filtered report as CSV.” Pick the overall architect, CLI, model and effort. Show exactly what will be sent for planning. Ask about ambiguous constraints before accepting a plan.
3. Review a proposed design. For example, reuse the existing filtered query and stream CSV through the current authorization boundary. Compare the provider's proposed plan with the map. Edit a box or ask for a different design. Each planning turn is visible and user initiated.
4. Approve an exact revision. Work starts only when the architect requests ready assignments. Watch the rows change as real events arrive. Navigate to the writer, inspect its patch, then jump to the review finding and the snapshot it refers to.
5. The final screen lists delivered behavior, evidence, remaining risks, changed paths and unresolved issues. The user decides what to integrate. Never discard worktrees with unreviewed changes.

## Screen contract

| Region | Purpose | Behavior |
|---|---|---|
| Title line | Identify the feature and its revision | Name the feature, the revision and the project. Show the views at the right, with the open one marked. |
| Headline | Say what the run does or needs now | One sentence, such as “One step needs your answer.” A second line says what the view shows. An open question stays visible in each view. |
| Board | Show the whole work at a glance | One card for each step in four lanes: Waiting, Working, Needs you and Done. A boxed number is the place of the step in the order of the work. Each lane counts its steps with a unit, so a count is never read as a step number. Only the cards scroll. |
| Other views | Explain the structure and the detail | Map, Order, Plan, Messages, Questions, Skills, Activity, Patch and Review. The map and the order describe the selected step in the lines below the drawing. |
| Prompt box | The one place to type | Its title names the target: a step, the architect, an answer or an approval. |
| Hint line | Offer valid actions | Contextual keys with words. Approval is only available in review. No hidden automatic actions. |

The dashboard fits 80 × 24. Below 100 columns the board takes the full width and a card puts its number at the start of its title. The screen names a step by its number and its task, and a part by its name. An ID is a foreign key and never a label. Distinguish state by words plus color. Never animate an idle screen. Preserve selection by stable ID across revisions. A map with more parts than the screen holds shows a page of them and says which.

A digit selects a step, and two digits typed quickly select a step from 10. j and k move to the next and the previous step. The arrows scroll the cards on the board and select in the other views. Tab goes through Board, Map, Plan and Messages, and Esc returns to the board. / writes to an agent, ! lists the questions for the human, t opens the session of a step in its CLI, a opens the approval review and ? lists each key. A key hint names only keys of a Mac laptop keyboard. Separate leaving the dashboard from stopping the run.

- Test with provider fixtures offering different effort sets, including a model supporting xhigh and one omitting it. Cover policy caps, stale selection after switching models, unreported defaults, provider fallback and approval invalidation.

## The board is the first view, and the architecture is one key away

The first screen of a proposed or resumed feature is the board of its steps, because the first question of a human is what happens now and what needs an answer. The architecture is one key away, with g or Tab. The map draws the parts and the relationships that the architect named. A box names the steps that work on its part and shows the state of those steps that needs the most care. Label connection direction and meaning. Highlight incoming and outgoing connections on selection. Preserve the selected step across views and terminal resizes.

Keep the architecture graph distinct from the execution graph. For example, the CSV stream returns to the download action while both the UI and writer depend on the export contract for implementation. Offer a separate drawing of execution prerequisites and a full plan view. The production renderer must handle arbitrary approved revisions. The Python study uses fixed geometry for a Markdown review brief. The original CSV scenario remains a separate integration test. Component selection must work immediately when the map appears, including before entering review. Show the selected box and its connections through line weight as well as color.

## CLI prompts and questions for the human

Use one full-width prompt bar at the bottom of the architecture view. Its title follows the selected agent and identifies the provider, part, role and active attempt. The map, agent rail and prompt must always share one selection. Switching agents restores that session’s draft and history. Keep drafts and visible history separate by session. Show whether each prompt is attached, queued, unavailable or simulated. A focused prompt consumes typing before dashboard shortcuts. Preserve selection when returning to the map. Use supported provider transports for real sessions. Never type into an unrelated terminal or simulate a live attachment.

Give human questions a separate view from peer messages. Surface outstanding questions on the map with the provider, assignment, exact question and affected dependencies. Route each reply to its originating attempt, preserve drafts and distinguish submission from delivery and resolution. Unrelated work can progress. Permission requests belong to their provider's explicit permission flow. Ordinary replies cannot authorize tools, approve a plan or change its scope. A reply of an agent with one message that cannot go out is not lost: the app repairs that message or leaves it out, and the activity says which. A run that waits for an answer of the human shows the question on the board. A pause of the architect shows its reason there.
