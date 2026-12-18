# ADR: URNE Design Grammar Ownership and Compilation Boundary

**Date:** 2026-12-18  
**Status:** Proposed (Option B selected; URNE v3+ write activation gated on Track 1 completion and write-contract specification)  
**Scope:** `Doofus-Dock-Hermes`, `doofusdock`, and `Hermes-Doofus` design-grammar integration

## Context

Shipped Doofus contracts—[DOOFUS_UI_GRAMMAR.md](../DOOFUS_UI_GRAMMAR.md), [DOOFUS_MEMORY_URNE.md](../DOOFUS_MEMORY_URNE.md), [ARCHITECTURE.md](../ARCHITECTURE.md), and `doofusdock/docs/URNE_INTEGRATION.md` (pinned at `f9ddc49c9d0336cc26d10b35a917e8f82a32c7da`)—define **URNE v2** strictly as a deterministic, read-only, rebuildable inspection projection. Under those contracts, Dock owns `LayoutDocument`, theme packages, UCM widget contracts, A2UI surfaces, and capability/permission manifests, while Doofus Code and Hermes-Doofus own `.doofus/task-ledger.json`, provenance receipts, and JSON project memory.

At the same time, the long-term architectural vision in [URNE_COMPUTATIONAL_DESIGN_GRAMMAR_WHITEPAPER.md](../research/URNE_COMPUTATIONAL_DESIGN_GRAMMAR_WHITEPAPER.md) is for Doofus to natively read, write, reason over, and learn cross-cutting design knowledge through URNE. Resolving the tension between today's read-only URNE v2 projection and that long-term capability requires an explicit ownership and compilation boundary before any grammar schema or runtime migration begins—so we neither introduce duplicate persisted authorities nor traverse raw semantic graphs inside the 120 Hz render loop.

## Decision (Option B — Three-Role Separation & Two-Phase Boundary)

We adopt **Option B (Phased Semantic IR + Owner of New Design Knowledge, Compiled to Dock)**, separating three architectural roles:

1. **Semantic Representation & Learning Graph (URNE):** The unified semantic model through which agents, authoring tools, and diagnostics inspect, propose, and (in Phase 3+) store cross-cutting design knowledge.
2. **Authoritative Persistence (Single Owner per Entity Class):** Every durable entity class has exactly one authoritative persisted owner; projections and caches are always rebuildable and never acquire independent write authority.
3. **120 Hz Runtime Execution (Dock Compiled Fast Path):** Dock compiles validated, revision-pinned inputs into its existing fast-path runtime (`ude_procedural.rs`, Taffy layout, resolved theme snapshots, `evaluate_local_formula`, and `wgpu` rendering). Raw URNE graphs are never interpreted per frame on the render loop.

This boundary operates in two explicit phases:

### Phases 0–2: URNE v2 — Read-Only Projection Boundary

- Dock remains the sole persisted owner of `LayoutDocument`, theme packages, UCM widget contracts, A2UI surfaces, and capability/permission manifests.
- Code and Hermes-Doofus remain the sole persisted owners of `.doofus/task-ledger.json`, provenance receipts, and JSON project memory.
- URNE v2 remains strictly a deterministic, read-only, rebuildable inspection and provenance projection (derived completion state `unknown`).
- **Track 1** ([DOOFUS_UI_GRAMMAR.md](../DOOFUS_UI_GRAMMAR.md)) executes entirely within this boundary: pre-edit contract selection, diff-time drift checks, deterministic/bounded repair, and the initial Workbench title-bar fixture.

### Phase 3+: URNE v3+ — Canonical Read/Write Semantic IR for New Design Knowledge, Compiled to Dock

- Activated **only** via an explicit versioned URNE v3+ schema and write-contract specification after Track 1 proves the shared vocabulary across two consumers (native Workbench + narrow JSX/TSX adapter).
- URNE v3+ becomes the canonical read/write semantic graph for **new cross-cutting design knowledge that has no existing owner**:
  - Reusable `DesignRule` modules and `DesignRelationship` declarations;
  - `DesignProfile` compositions and mode axes;
  - Governed `PreferenceModel` priors, application/user deltas, and reviewed research-rule promotions;
  - Typed, revision-fenced agent and Component Studio design proposals.
- Existing `LayoutDocument`, UCM widget contracts, permission manifests, and renderer state **stay owned by Dock** (projected into URNE, never implicitly copied). Existing task ledgers and JSON memory journals **stay owned by Code/Hermes** unless migrated separately by a dedicated ADR.
- **Compilation Boundary:** Dock compiles validated, revision-pinned URNE v3+ grammar snapshots into fast-path UDE/Taffy/theme/`evaluate_local_formula` runtime artifacts. Compilation happens on structural/profile changes (the `4–8 ms` structural edit budget), leaving steady-state 120 Hz rendering (`<1–2 ms` budget) free of URNE graph traversal.

## Ownership Matrix

| Entity / Artifact Class | Phase 0–2 Owner | Phase 3+ Owner | URNE Role |
| --- | --- | --- | --- |
| `LayoutDocument` & panel geometry | Dock (`LayoutDocument`) | Dock (`LayoutDocument`) | Read-only projection (`layout`, `region`, `panel`, `window`) |
| UCM widget contracts & permissions | Dock (`doofus-ucm`, `PermissionManifestEntry`) | Dock (`doofus-ucm`, `PermissionManifestEntry`) | Read-only projection; capability gates remain Dock-enforced |
| Base theme packages & resolved tokens | Dock theme store & compiler | Dock theme store & compiler | Read-only projection (`theme_*` entities) |
| Task ledger, evidence & project memory | Code / Hermes (`.doofus/*.json`, JSON memory) | Code / Hermes (unless separate ADR) | Read-only projection & receipt links |
| New `DesignRule`, `DesignProfile`, `DesignRelationship`, governed `PreferenceModel` knowledge | Track 1 declared rules over existing owners (no new store) | **URNE v3+** (canonical semantic graph) | **v2:** Read-only view · **v3+:** Authoritative read/write IR compiled to Dock |
| Compiled runtime layout, UDE state & derived frame attributes | Dock runtime memory (ephemeral) | Dock runtime memory (ephemeral) | Not persisted in URNE; only compact provenance receipts projected |
| Inspection & counterfactual provenance DAG | Rebuilt on demand | Rebuilt on demand | Exposed via URNE inspection tools |

## Mandatory Activation Gates for URNE v3+ Writes

No URNE v3+ write path may be enabled until all five gates are satisfied and verified:

1. **Revision-fenced atomic persistence:** Compare-and-swap revision fencing, atomic replace, crash-recovery reconciliation (matching `AUD-21` rigor), and verified no-op idempotency (`GetPut` without redundant disk writes).
2. **Capability isolation:** URNE grammar writes cannot mint, alter, or widen execution, filesystem, network, or hardware permissions; `PermissionManifestEntry` and hard invariants `H` remain enforced independently by Dock/Code.
3. **Deterministic conflict & lock handling:** Author locks vs. hard invariants `H` fail closed with explicit conflict diagnostics, retain the last feasible state, and preserve undo/rollback.
4. **Replayable provenance:** Every compiled rule output retains compact rule ID/version, input revision, and receipt references linked to Code's existing task-evidence ledger.
5. **Measured compilation & frame-budget compliance:** Measured compilation round-trip and runtime latency meet declared budgets (`4–8 ms` structural edit / topology switch; `<1–2 ms` steady-state 120 Hz frame budget) without degrading baseline stability.

## Alternatives Considered

- **Option A — Projection-Only Forever:** Keeps URNE permanently limited to read-only inspection while Dock owns executable grammar rules and Code owns preferences/evidence. Avoids migration work, but fragments cross-project design rules and learned aesthetic knowledge across repositories and caps URNE's role as a unified semantic substrate.
- **Option C — Full URNE Single Store:** Migrates `LayoutDocument`, theme definitions, and JSON memory into URNE as a single universal store. High conceptual uniformity, but violates current [ARCHITECTURE.md](../ARCHITECTURE.md) and `URNE_INTEGRATION.md` contracts and creates large blast-radius migration risk before Track 1 ships.

## Consequences & Non-Authorization

- Preserves strict single-owner guarantees and avoids parallel YAML/JSON grammar stores in Phases 0–2.
- Gives URNE a clear, governed path to own cross-cutting design grammar and learning entities in Phase 3+ without putting URNE on the 120 Hz render loop.
- This ADR records the selected architectural direction only; it authorizes no immediate runtime implementation, schema change, or active-delivery backlog interruption until Track 1 exits and the URNE v3+ write-contract specification is reviewed.
