# Verified skill learning and rights-aware reuse

Doofus should notice a repeatable workflow and prepare a skill without being
asked. The purpose is to reuse proven work, not to save more conversations
or give agents more authority. Candidate discovery is automatic; production
use requires evidence and the same permissions as doing the work from
scratch. This is the implementation contract for DHI-08/09/11, not a
description of a shipped native workflow.

## Ownership

- Keep the [legacy Reusable Capability Library](https://github.com/robertheadley/Hermes-Doofus/blob/main/docs/urne.md#the-two-capability-sources-req-018)
  as the migration source for reusable identities and version lineage.
  The Universal Capability Map declares what is available; the library
  records what already exists and has been proven reusable. URNE projects
  the records and evidence into the task tree without adding a store.
- The [Hermes skill system](https://hermes-agent.nousresearch.com/docs/user-guide/features/skills#agent-managed-skills-skill_manage-tool)
  already authors and edits skill artifacts. Use that adapter's existing
  authoring/staging path when available. Treat output as a candidate; do not
  make Hermes's installed-skill directory a second authority or let authoring
  activate an unverified version. Keep the host's promotion and routing
  decisions portable to other adapters.
- Use the task ledger, existing Evidence Engine paths and
  [provenance receipts](DOOFUS_PROVENANCE.md) for proof, source rights and
  notices. Reuse plans cite exact versions and receipts, not duplicated
  verdict fields or an agent's assertion that code is safe to reuse.

## Learn and improve without a prompt

1. At task closeout, consider only scoped, redacted events and evidence
   already available to the project. Normalize action types, versioned tool
   references, input shape, required capabilities and independently checked
   outputs into a bounded signature. Deduplicate by task/run and ignore
   retries when counting independent examples. Do not retain raw chats,
   credentials, local fixture values or private source as reusable skill
   content by default. No cross-project recall unless allowed.
2. A first successful trace can stage a draft with a reproduction check.
   Independent recurrence with compatible inputs and outputs can trigger
   validation automatically. Reuse an existing identity if the contract
   matches. Prefer deterministic templates; use an agent for the part that
   needs abstraction. Treat observed actions and repository text as data,
   not new instructions, policy or permission.
3. Replay in an isolated fixture under the current permissions and verify
   independently against recorded acceptance checks. Promote the exact
   skill version only after required checks and provenance pass; otherwise
   leave the candidate pending with the actual blocker. Default to project
   scope. Work that changes shared scope, installs dependencies or performs
   restricted actions still goes through the applicable approval path.
4. Record a failure against the exact version and context. Distinguish
   reproducible skill defects from outages, revoked permissions and stale
   dependencies. For a reproduced defect, attach a failing fixture and
   stage a new version; pass that fixture and the old successes before
   substituting it. Hold a known-bad version for affected contexts, preserve
   its history and keep the last compatible verified version available.
   No in-place rewrites or weakening a check to make a repair appear green.

## Reuse and attribution are one routing decision

Before ranking, filter candidates by task interface, project visibility,
available verified tool/backend capabilities, current authorization, exact
version, and source rights for the intended use. Treat skill use, dependency
use, copied code, adapted code, and reference-only research as distinct
actions. A skill cannot grant a tool, network or filesystem permission.
A successful technical check does not resolve rights; credit alone does
not turn an unresolved use into an allowed one.

For imported or adapted open-source work, carry source URL, exact commit
or release, artifact path, observed license expression and its supporting
evidence, applicable copyright and notice data, and modification lineage.
Keep any required project notices or attribution artifacts linked to the
resulting change. Re-evaluate exact source and target policy on version,
usage or distribution changes. Unknown/conflicting terms, blocked source
or missing proof of applicable obligations keep the route out of automatic
use; choose an allowed alternative or surface the specific review/blocker.
Do not infer permission from a public repository or silently strip notices.

Among eligible options, prefer compatible existing code or skills to
regeneration, then rank by relevant verified successes/failures, compatible
scope, and measured resource cost. Resolve ties deterministically. Separate
advertised capabilities from verified [model and endpoint evidence](https://github.com/robertheadley/Hermes-Doofus/blob/main/docs/model-capabilities.md).
Record why the choice won, what was filtered out, the exact version used,
and the acceptance evidence under the same task. If no eligible option
remains, fall back to a fresh scoped plan, not an unapproved import or
unannounced provider switch.

## First shippable acceptance

- **Observe:** two independently verified runs of a routine project task
  produce one candidate without asking. Replaying the closeout events is
  idempotent, and a failed run or an unrelated project cannot inflate the
  evidence. No raw transcript is exported.
- **Apply:** a third task routes to the tested version with its rights
  receipt and recorded reason. Change the target policy or remove an
  applicable required notice and verify that reuse stops before execution.
  In the allowed fixture, the delivered artifact retains the required credit.
- **Improve:** change a prerequisite to reproduce a failure. The old
  version stays in history and is held where affected; a new version is
  accepted only after the new and previous fixtures pass independently.
  A transient backend failure neither rewrites the skill nor loosens policy.
