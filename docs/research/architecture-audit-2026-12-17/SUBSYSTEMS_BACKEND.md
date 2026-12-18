# Hermes backend

Paths below are relative to B. This checkout is the canonical owner of backend state and policy. Tests listed here are present in the tree. The focused run covers the subset recorded in the validation receipts.

## Unified memory and retrieval

**Implementation and contract.** `doofus_memory/domain/record.py`, `identity.py`, `authority.py` and `lifecycle.py` define records, scope, origin, identities and promotion. `retrieval/eligibility.py:41` applies hard eligibility before `retrieval/funnel.py` ranks candidates. Lexical search uses the SQLite index and BM25. Freshness and other deterministic signals contribute to ranking. Optional embeddings use a cache and fall back to the baseline on failure. The score has no authority to promote a record. `context_builder.py` assembles selected context.

**Assessment.** Improvable. Indexed lexical search depends on term postings and the SQLite plan. Reranking K candidates costs at least O(K) and commonly O(K log K) for a full sort. Embedding cost depends on provider, batch size and cache misses. Scope checks and lifecycle gates should remain shared and fail closed. The scope identity representation joins unescaped key/value text before hashing. The direct probe demonstrated an alias for distinct mappings. Verify legal scope values at the boundary, then test a versioned canonical encoding and migration. The retrieval age helper also raises on a naive timestamp paired with an aware clock. Normal record validation may prevent that input, so the issue is a boundary robustness hypothesis.

**Coverage.** `test_memory_authority_scope.py`, `test_memory_candidate_lifecycle.py`, `test_memory_core.py`, `test_phase2d0_retrieval.py`, `test_memory_provenance.py`. Add recall and isolation tests for ties, unavailable embeddings, old records and scope serialization.

## URNE and graph projections

**Implementation and contract.** `doofus_hermes/services/node_engine.py:71` builds node and edge maps with adjacency. `:128` enumerates containment cycles by simple paths from each start. `:213` implements bounded traversal. `node_projection.py:2890,3397` composes projections from authoritative source stores. Relationships and projections retain source identity. Graph visibility does not grant execution authority.

**Assessment.** Complexity risk. BFS reachability is O(V+E) before sorting and path copying. The containment diagnostic can enumerate exponentially many simple paths in a layered DAG, even when it returns no cycles. A cyclic graph can multiply output further. The [comparison](https://github.com/robertheadley/Hermes-Doofus/blob/2ba7a6a01ac45963031867a4ad4bfdb7edf0becc/docs/benchmarks/urne-2026-12-18.json) exercised this exact implementation. Compare an SCC index plus a bounded witness per component with callers that need the current path output. Preserve determinism and explicit truncation. The Dock UDE has a different edge policy and cannot simply replace this graph.

**Coverage.** `test_node_engine.py`, `test_node_projection.py`, `test_urne_authoritative_projections.py`, `test_urne_budget_accounting.py`, `test_urne_queries.py`. Add layered DAG, self-loop, disconnected and multiple-cycle cases, plus time and output budgets.

## Planning and task compilation

**Implementation and contract.** `services/planning.py` coordinates plan state. `services/task_compiler.py:448` makes action decisions and `:1292,1643` assemble structured context and the compilation wrapper. It distinguishes observation, advice and enforcement. `domain` and store records carry task, plan and requirement identities. Replanning and disposition of steps have explicit lifecycle paths.

**Assessment.** Sufficient for the staged policy model, with an improvement opportunity in dependency tracking. Compilation traverses the selected context and applies policy rules. Repeatedly rebuilding a plan for unchanged inputs creates avoidable work. A cache must include the task, requirement and policy revisions, role, source scope and mode. Preserve the distinction between proposed actions and authorized actions. Stale cached permission decisions are unacceptable.

**Coverage.** `test_lifecycle_planning.py`, `test_plan_lifecycle_contracts.py`, `test_replanning.py`, `test_followup_planning_boundaries.py`. Test revision changes, ordering, retries and concurrent invalidation.

## Requirements and evidence

**Implementation and contract.** `domain/requirements.py:456` classifies obligations and their current authority. `services/requirements_grounding.py`, `services/audit.py` and `domain/audit.py` connect obligations to validation. `services/evidence_recording.py` is the shared write seam. A stable recording ID identifies a retry. Accepted evidence, current requirements, run and step scope, and final claim gates remain distinct. Recording alone cannot mark the task verified.

**Assessment.** Sufficient in the reviewed contract tests. The critical work is join and gate consistency under edits and retirement. A hash of output does not identify a distinct execution. Database joins and audit refreshes may dominate at scale. Test duplicate retries against changed payloads, superseded obligations, wrong steps and evidence retirement. An incremental audit could recompute only affected obligations if its result matches the full audit.

**Coverage.** `test_requirements.py`, `test_evidence.py`, `test_requirement_verification_authority.py`, `test_evidence_task_scope.py`, `test_evidence_retirement.py`, `test_status_audit_consistency.py`.

## Capability reuse and selection

**Implementation and contract.** `services/reuse_planner.py` takes declared needs or falls back to live requirements. `domain/capabilities.py` evaluates stored interfaces, runtime, dependencies, structural fingerprints, provenance, relationships and tests. Results choose REUSE, ADAPT, FORK, COMPOSE or BUILD_NEW. The analysis is recorded as a canonical event and carried into the plan. BUILD_NEW near a plausible candidate requires justification. `services/capability_resolution.py` also observes tool use and positive intent.

**Assessment.** Improvable. Straight comparison across N needs and M capabilities costs O(NM) before signal computation. Structural similarity and labels cannot establish compatibility. Index stable categorical constraints first, then explain the remaining ranking. Empty results after an analysis failure must remain distinguishable from a successful search with no needs. Preserve user and scope authority when sharing candidate scoring with Dock UCM.

**Coverage.** `test_reusable_capabilities.py`, `test_reuse_planner.py`, `test_capability_resolution_observation.py`, `test_urne_reusable_capability_projection.py`. Measure candidate recall, false reuse and rejected compatible candidates on labeled cases.

## Provenance, attribution and similarity

**Implementation and contract.** `domain/provenance.py` and `services/attribution_*.py` extract source and Git information, fingerprints and region mappings. `services/similarity_algorithms.py` contains set-based similarity and local fingerprint methods. Attribution records retain evidence and conclusion separately. Policy gates govern use of source information.

**Assessment.** Sufficient as evidence collection with a material limitation. Jaccard measures overlap of sets. Winnowing selects local fingerprints with detection guarantees only under its window and token assumptions. Common boilerplate, transformations and collisions can mislead. Comparison can grow with the product of candidate counts. Use indexed candidates and preserve exact evidence and licensing uncertainty for review. Similarity does not prove authorship or permission.

**Coverage.** `test_similarity_algorithms.py`, `test_provenance_domain.py`, `test_runtime_provenance.py`, `test_phase2d1_derivation_provenance.py`. Include copied fragments, shared templates, renamed code and adversarial collisions.

## Persistence, lifecycle and operational boundaries

**Implementation and contract.** `storage/db.py` uses SQLite, migrations, foreign keys and WAL. `doofus_memory/store/json_store.py`, `journal.py`, `memory_store.py`, `sqlite_index.py` and `rebuild.py` maintain canonical records, journal and derived indexes. Atomic replacement protects an individual file. The journal links hashes. `services/orchestration.py`, `lifecycle.py`, `execution_envelope.py` and bridge services mediate transitions, retries and execution.

**Assessment.** Improvable at crash boundaries. SQLite has one writer at a time. A filesystem replacement does not make a multi-file update atomic. A hash chain without a trusted external anchor does not authenticate its writer. Process-local locking and caches require separate cross-process tests. Replay and rebuild must preserve identity and authority. Test interrupted writes, stale indexes, concurrent writers and recovery from the last acknowledged event.

**Coverage.** `test_journal.py`, `test_memory_writer_lock.py`, `test_lifecycle_regression.py`, `test_lifecycle_completion_semantics.py`, `test_bridge_lifecycle.py`. Full power-loss and multi-process stress were outside the focused run.

## Adjacent services

`services/graph_explorer.py`, `memory_links.py`, `system_map.py` and `structural_context.py` expose graph and code context. `services/quality.py`, `verification.py`, `release_gate.py` and `implementation_integrity.py` consume recorded evidence. `services/provider.py`, `mcp_*`, `host_execution.py` and `tunnel_principal.py` cross host and trust boundaries. These families should use bounded queries, explicit identity and authenticated authority. A graph projection or model output must not become an authorization decision. Existing lifecycle, bridge and verification suites provide coverage, with cross-host failure injection still needed.
