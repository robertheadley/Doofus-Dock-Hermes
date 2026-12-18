# Project UI grammar and design-drift checks

Status: the Rust core compares supplied declared rules and resolved observations. Source extraction, diff integration, interaction tests and the end-to-end fixture remain open. The existing
[compiler default](DOOFUS_PROMPT_COMPILER.md#built-in-design-grammar-rule)
is provider-independent but only instructs the model. This work adds
a preflight and evidence-based patch check so consistency does not
depend on the model remembering the prompt.

## One grammar, existing sources of truth

| Layer | Read from | Check |
| --- | --- | --- |
| Tokens | Resolved project themes, including variants and semantic roles | An added value uses the right role; existing roles are not silently redefined. |
| Structure | Canonical Dock layout/registered slots or parsed application shell | The added content fits its declared slot without invalidating containment or unrelated chrome. |
| Components and icons | Project exports, component variants and icon registry; Dock UCM and its A2UI catalog where consumed | A canonical primitive is used where it applies, with valid props and icons. |
| Interaction | Typed actions, bindings, keyboard/state contracts and existing tests | The new element preserves applicable focus, state, accessibility, feedback and action conventions. |
| Exemplars | One nearby implementation or fixture pinned to a file, symbol, and revision | A reviewer can see why this was the closest match and compare the relevant states. |

Dock owns its theme and layout compiler inputs, widget contracts and
[generated catalogs](https://github.com/robertheadley/doofusdock/blob/f9ddc49c9d0336cc26d10b35a917e8f82a32c7da/docs/ecosystem/README.md).
Doofus Code owns selecting the relevant contract for an exact task and
recording the check or exception with its evidence. Reuse Git and the code
index for non-Dock source locators. Don't hand-maintain a second widget
library or mirror of token values. A future `.doofus/ui-grammar.json` should
be a rebuildable, versioned projection of these contracts and observations,
not another authority. Prove one adapter and consumer before freezing a
cross-renderer schema. URNE can display relationships; it does not own them.

Distinguish **declared**, **observed**, and **unknown**. A declared rule
requires a source reference, scope, variant, applicable check and stable
ID before enforcement. An observed pattern is a useful candidate, not a
rule: frequency can reflect legacy debt, an exception, or two different
valid conventions. An unrecognized style or binding is unknown, not
passing or failing. Screenshot extraction can suggest tokens, geometry,
and component candidates; it cannot establish action semantics, focus,
hidden states, or permission policy from pixels.

## Before and after a UI edit

1. **Resolve before generation.** Bind to the task's exact base revision,
   target surface and variant. Use committed theme/layout data and typed
   source adapters to select a small relevant set of declarations and
   one anchor. Prefer deterministic composition or an existing variant.
   Only pass the unresolved design choice and the selected facts to the
   model. Scope theme-authoring literals, legitimate overrides, examples
   and separate surfaces explicitly rather than banning primitives or
   literals globally.
2. **Validate the draft diff.** Use the same pinned contract. For call-site
   edits, examine the new or changed UI and its immediate slot rather than
   inherited violations in unrelated files; when a diff modifies a shared
   primitive, component contract or theme token, expand validation to the
   affected variants and consumers. Resolve symbols and role references
   rather than guessing from names or nearest values. Keep structural,
   component, token and interaction findings separate. Run the required
   rendered or interaction checks when available;
   [Albers](DOOFUS_ALBERS.md) can measure resolved color pairs but can't prove
   overall accessibility or that two controls behave alike.
3. **Repair with bounds.** For an exact, unambiguous replacement within
   scope—where role and slot context uniquely resolve a single semantic token
   or primitive—repair deterministically and rerun the check. When multiple
   semantic tokens alias the same resolved value (e.g., identical hex colors
   for distinct roles) or no unique replacement applies, pass the precise
   finding and source reference for at most one targeted model repair or
   author selection, still in the draft, rather than guessing by value. Never
   rewrite the grammar or its golden example to clear a failing check. Report
   unresolved requirements in the ordinary task tree instead of silently
   dropping a finding or looping.
4. **Record evidence.** Put rule ID, relevant source revision/locator,
   checked diff and test result on the existing task requirement. For an
   explicit design change or an accessibility need, record a local
   exception with a reason rather than weakening project-wide defaults.
   An unrun check is neither a pass nor an approved exception.

A2UI's renderer/catalog boundary is a useful comparison, not a replacement
for project policy. Lu et al.'s UI grammar paper is preliminary evidence
for supplying explicit layout structure, not a production adherence target.
Use our own fixtures to measure drift caught, false positives, and context
size. No new external dependency or copied implementation is required
to start.

## First end-to-end fixture

Use the native Workbench title bar as the first adapter fixture. Add a
minimize or maximize control beside Close using the existing chrome
control contract and project theme roles. Preserve keyboard accessibility
and the applicable focus/hover/pressed treatments, while giving the new
control its own action, label and appropriate semantic emphasis. Test that:

- A conforming control passes and does not replace the title bar or alter
  unrelated tabs, geometry or colors.
- A raw color or alternate control introduced at that call site is caught
  against the declared rule, while the same literal in the theme source
  is allowed.
- Incorrect focus or restore behavior is found by an interaction test,
  not inferred from a screenshot or a token check. Missing native test
  access is shown as unverified or blocked.
- The Code preview shows the anchor and the same finding under the task,
  without extra model inference for deterministic checks.

After this fixture passes, add a narrow JSX/TSX project adapter using its
actual component exports and token contract. Add screenshot-to-grammar
candidates and more behavioral rules after the two consumers prove the
shared vocabulary, not as prerequisites for the first check.

Research references: [Lu et al., UI Layout Generation with LLMs Guided by UI Grammar](https://arxiv.org/abs/2310.15455);
[A2UI catalogs](https://a2ui.org/concepts/catalogs/).

Track relationship: this document defines the authoritative **Track 1**
(patch/diff governance) contract and owns the initial Workbench title-bar
fixture within the Phase 0–2 URNE v2 read-only projection boundary. See
[Doofus Computational Design Grammar](research/URNE_COMPUTATIONAL_DESIGN_GRAMMAR_WHITEPAPER.md)
for the companion **Track 2** research architecture and
[ADR_URNE_DESIGN_GRAMMAR_OWNERSHIP.md](architecture/ADR_URNE_DESIGN_GRAMMAR_OWNERSHIP.md)
for the **Option B** phased ownership boundary (URNE v3+ read/write semantic IR
for new cross-cutting design knowledge compiled into Dock's runtime in Phase 3+).
