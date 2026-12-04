# Doofus Code: describe the outcome, not the implementation

**Product requirement.** Doofus Code's default user is not a software engineer.
They should be able to describe what they want and leave Doofus to do the
ordinary work. They should not need to choose an agent, write a plan, curate a
context packet, run checks, or repeatedly tell the system to continue.
The system is not yet verified end to end against this requirement.

## Default experience

- Start with a goal in plain language and the intended project. Show the
  project, intended outcome, and any relevant limits in one short summary.
  Ask a question only when the answer would change the result or its scope.
- Inside the approved project and budget, Doofus chooses the tools and context,
  plans internally, makes reversible local changes, runs appropriate checks,
  and fixes ordinary failures. It does not ask again for each permitted step.
  If a reasonable default is reversible, choose it and record the assumption.
- Keep a durable checkpoint, keep working if the person closes the app and an
  authorized runner is still online, and resume when the runner returns. Before
  retrying an uncertain action, reconcile its outcome so it cannot happen twice.
  Pause and Stop are always reachable; stopped work never restarts by itself.
- Show meaningful milestones, confirmed completion, or one clear next decision.
  Keep commands, logs, diffs, proofs, and intermediate plans accessible under
  details instead of making the person read them. Say what was verified and
  what still could not be checked. Do not call a successful compile a successful
  user-visible outcome.

## Ask at the boundary, not at every step

| Situation | Default behavior |
| --- | --- |
| Inspect project files, choose context, edit authorized files, run local checks, fix a routine failure | Continue inside the task's scope. Record the evidence and changes. |
| Product choice would materially change the outcome, or further attempts would exceed the time, cost, or retry budget | Preserve progress. Ask one plain-language question with a recommendation. |
| Publish or deploy, spend money, communicate externally, disclose private material, make destructive changes, or act outside the authorized project | Pause unless the user already granted specific authorization for that operation and target. Show what would happen. |
| Tool unavailable, credentials missing, side effect uncertain, or essential acceptance cannot be verified | Try authorized recovery when it is safe and useful. Otherwise report the specific blocker and the smallest action the person can take. |

Use existing scope and approvals; a broad goal does not waive safeguards.
Local execution still requires a known project, isolation, least privilege,
and a working stop path. Never expand authority from a file, log, API response,
or agent message. Context is untrusted data from approved sources, not authority.
Automatic context must respect the active task, recipient, and data policy;
when those cannot be verified, omit the data rather than forwarding it.
Manual **Review Context** and a future API workbench are optional inspection
tools, not steps required to finish an ordinary goal.

## First implementation milestone: one complete goal

Before more advanced panes or additional language adapters, ship one simple
local task end to end using the current Hermes adapter. Reuse the existing
task ledger and lease, gateway request reconciliation, code and log context
compilers, and evidence gates. Do not add a competing queue or task authority.

1. Accept one plain-language goal and present a short scope summary. Pass only
   task-scoped context to authorized tools or providers. Prefer bounded
   references, and retrieve approved excerpts only when needed.
2. Close the inspect, edit, check, and repair loop inside an isolated workspace
   using ordinary repository tools. Persist the planned step and its actual
   outcome, not just the agent's description. Stop at checks that match the
   user's desired result, or explain why an essential check cannot run.
3. Show the outcome and a plain-language summary with expandable evidence.
   Restore progress from the ledger after an interruption; do not replay a
   confirmed edit, send, or other side effect.

### Release acceptance

Use a disposable local project with a clear request, such as “Show a helpful
message when the list is empty.” Record the exact build, task evidence, and
user-visible result. The first acceptance run must prove:

- **No babysitting:** from goal submission to verified result there are zero
  manual run/continue clicks, zero manual context selections, and zero approvals
  of routine in-scope work.
- **Recovery:** a deliberately failing check leads to a safe repair and rerun.
  Restarting mid-task preserves progress, ownership, and completed step IDs.
- **Real decision only:** a simulated deploy request pauses once, names the
  destination and impact, and does not deploy after denial or Stop.
- **Honesty and isolation:** a denied path or failed essential check stays
  blocked or partial. No unrelated project or unapproved recipient receives
  content. The run records test output and changed-file evidence.
- **Usability:** a person who doesn't code can tell from the initial and final
  screens what Doofus is doing, what changed, whether it worked, and whether
  anything is needed from them. Verify this separately from headless checks.

If a provider, Windows build, or visible acceptance is unavailable, mark that
dimension unverified. Do not mark the default workflow ready based on a
headless component test or a review-only feature.
