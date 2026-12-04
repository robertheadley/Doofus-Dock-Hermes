# Doofus model-aware prompt compiler preview

Doofus Code should compile one task and its requirements into suitable
instructions for the model that will handle it. Switching models changes
how the prompt is organized, not what the task requires. The long-term
default is automatic selection when the runtime knows the model family.
The preview does not select a model, send a request, or grant permission.

This first native slice follows the original [Prompt Adherence compiler and
service](https://github.com/robertheadley/doofus-code/tree/83f1b1d5070c11b259ac9dabc24ee516bc81627c/src/services/prompt-adherence)
and the [MATC extension point](architecture/AGENT_TASK_CONTRACTS.md#matc-extension-point).
It uses the same revisioned project task ledger rather than creating a
second task or requirements database. The exact task ID and expected
ledger revision select the objective and dependency IDs. Unknown, ambiguous,
or stale selections fail closed. Existing task notes and verification claims
are not inserted into a model prompt.

## Preview one task

Run the installed executable with an absolute project root. Pass JSON to stdin:

    .\hermes-native.exe --doofus-prompt-compile C:\work\my-project

    {
      "schema_version": 1,
      "task_id": "empty-results",
      "expected_ledger_revision": 12,
      "model_family": "gemini",
      "requirements": [
        {
          "id": "empty-message",
          "text": "Show a helpful message when the results list is empty.",
          "verification_method": "Run the empty-results UI test.",
          "mandatory": true
        }
      ]
    }

Choose chatgpt, gemini, deepseek, or generic. These versioned profiles are
formatting defaults, not a claim that one prompt is optimal for every
model in a family. Provider names do not imply model capabilities; for
example, OpenRouter can route to models from several families.

The response keeps a canonical, model-neutral snapshot and separate
rendered prompt. Requirement IDs, text, mandatory flags, and verification
methods survive rendering; the canonical checksum remains the same when
only the family changes. If checks are registered on the
task, the compiler reads them from the ledger and rejects request-level
overrides. On a legacy task, explicit request rows are allowed as preview
inputs only. The preview neither marks a task complete nor treats a rendered
requirement as proof it passed.

## Built-in design grammar rule

Every family profile carries the same versioned `project-ui-grammar-v1`
rule, even if the caller supplies no requirements. It applies whenever work
adds or changes UI. Start with the closest shipped component or documented
variant in that project. Reuse its primitives and semantic theme tokens;
extend its spacing, typography, icons, control states, keyboard behavior, and
motion if the exact component does not exist. For example, adding minimize
and maximize to a window with a close button should reuse its shared
titlebar control rather than invent another button style.

Check the new element next to its reference in relevant states and theme
variants. Record the reference, the actual checks, and any requested,
functional, or accessibility-driven deviations; report missing verification
honestly. For known opaque color pairs, the compiled instructions point to
the [native Albers check](DOOFUS_ALBERS.md). This is a compiler invariant,
not a claim that visual verification ran. The compiler is a preview.
The task planner and runtime still
need to turn the rule into scoped acceptance checks and collect evidence
against them automatically; a preview cannot enforce model behavior.
See [project UI grammar and design-drift checks](DOOFUS_UI_GRAMMAR.md) for
source authority, preflight, and the first patch-verification fixture.

## Register and verify checks on an existing task

The existing lease-aware task writer accepts `task update --requirements-file`
with a bounded JSON array in the same row format, plus an optional
`blocked_reason`. Register requirements before completion. After registration,
update the blocker notes when facts change without changing the requirement
IDs, mandatory flags, or what is being checked. A genuinely changed success
criterion is a scope revision, not a blocker disappearing.

For a registered task, `tested`, `verified`, and `accepted` require a valid
`--requirement-evidence REQUIREMENT_ID=relative-path#locator` for every
mandatory check. A recorded blocker prevents completion until resolved.
Context captures and provenance receipts are not substitutes for evidence
of a requirement's result. The writer checks attribution and reference
existence; it does not yet independently judge whether the referenced test
proves the requirement. `checks_defined` means a verification method is
recorded, not that its prerequisites have been independently established.
Existing tasks without registered checks retain their current completion rules.

## Check a proposed task tree

Pass an optional `proposed_plan` to the same compiler command and pinned
task revision. It can come from a model or a deterministic plan template;
the compiler does not trust it to change registered requirements. For a
task with the registered checks `empty-message` and `keep-results`:

```json
{
  "schema_version": 1,
  "task_id": "empty-results",
  "expected_ledger_revision": 12,
  "model_family": "gemini",
  "proposed_plan": {
    "steps": [
      {"id":"ui","objective":"Deliver the empty-results UI"},
      {"id":"empty","parent_id":"ui","objective":"Show the message","requirement_ids":["empty-message"]},
      {"id":"regression","parent_id":"ui","objective":"Check normal results","depends_on":["empty"],"requirement_ids":["keep-results"]}
    ]
  }
}
```

A step without a parent is directly under the pinned task. Parents and
dependency targets must be step IDs within the proposal. Containment says
what belongs under what; dependencies may cross branches. Follow only
`contains` edges to draw the tree. Completion waits for children and
explicit prerequisites. Cycles, unknown IDs, duplicate IDs and stale
ledger revisions are rejected; the proposal does not replace the task's
existing external dependencies.

Each leaf needs a mandatory acceptance check, and every mandatory task
check must reach at least one leaf. A leaf without a check, a registered
mandatory check without a leaf, or a known blocker results in `blocked`.
Pass an optional bounded `blocked_reason` when a prerequisite is known
to be unavailable. A well-formed tree without known blockers is still
`unverified`: the compiler does not prove that tools, permission, or a
test runner are available. `completion_order` is a deterministic
prerequisite ordering, not an execution schedule.

The output includes the normalized proposal and a read-only `plan_urne`
projection. The same plan has the same canonical identity in every model
family. No task is created, accepted, started or completed by this command.

## Next vertical slices

1. Port grounded requirement capture and stable root/child assignment from
   Prompt Adherence and the legacy
   [requirements domain](https://github.com/robertheadley/Hermes-Doofus/blob/main/doofus_hermes/domain/requirements.py).
   Use the proposed-tree validator above, then extend the existing task
   writer to create the hierarchy from a validated
   proposal under the active lease. Display it in one task tree, not separate
   task and requirement managers.
2. Read the selected model's explicit identity from the runtime and select a
   profile without asking the user to curate a prompt. Use the generic
   profile for unknown families, keep permissions separate, and test output
   contract behavior against representative real models before claiming an
   optimization.
3. Reconcile evidence by requirement ID and verification method. Port the
   legacy final-claim behavior so a partial or blocked result is never
   presented as completion. Prove one unattended local change using the
   [hands-off workflow acceptance criteria](DOOFUS_AUTONOMOUS_WORK.md).
