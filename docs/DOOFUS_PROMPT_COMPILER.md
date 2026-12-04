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
only the family changes. Requirement rows in this slice come from the
request, so they are not durable ledger entries. The preview neither
marks a task complete nor treats a rendered requirement as proof it passed.

## Next vertical slices

1. Port grounded requirement capture and stable root/child assignment from
   Prompt Adherence and the legacy
   [requirements domain](https://github.com/robertheadley/Hermes-Doofus/blob/main/doofus_hermes/domain/requirements.py).
   Persist through the existing task writer, revision checks, and lease.
2. Read the selected model's explicit identity from the runtime and select a
   profile without asking the user to curate a prompt. Use the generic
   profile for unknown families, keep permissions separate, and test output
   contract behavior against representative real models before claiming an
   optimization.
3. Reconcile evidence by requirement ID and verification method. Port the
   legacy final-claim behavior so a partial or blocked result is never
   presented as completion. Prove one unattended local change using the
   [hands-off workflow acceptance criteria](DOOFUS_AUTONOMOUS_WORK.md).
