# Doofus Host Integration — 2026-12-02

## Goal and constraints
Evolve the native Rust application into Doofus Agent / Doofus Code, with Doofus owning governance and Hermes becoming an interchangeable backend. Preserve existing UI and working Gateway behavior. Begin inventory and non-disruptive integration now; do not replace the accepted native release workflow or silently expand the historical parity denominator. No wholesale rewrite, duplicate stores, or assumption that a widget implements its domain service. Keep Doofus Rules (orthogonality, idempotency, type safety, atomicity, fail fast, disk authority, auditability, zero trust, pure core/impure shell). Windows first, portable distribution preserved; external agent executables are optional dependencies, not silently bundled.

## Rust-first, not Rust-only implementation policy (owner clarification, 2026-12-02)

Minimize Python dependencies without prohibiting Python. Rust is the default for first-party Doofus Agent core, governance, planning, memory, provenance, persistence, scheduling, adapter host and UI. Prefer existing DoofusDock Rust capabilities, then established Rust crates, then native ports. The original Python Hermes-Doofus plugin is a behavioral reference, not a mandatory runtime dependency. Core startup and non-Python backend workflows should work without Python installed; preserve the portable single-EXE host goal.

Python is a legitimate optional capability for Claude Code-style agent-generated scripts, automation, skills, plugins, data analysis, scientific libraries and external agent runtimes. Agents may use Python or other appropriate languages under the same scoped permissions, sandbox, provenance and execution policies as any other tool. Optional Python runtime discovery, environment management and integrations are lower-priority, demand-driven work; do not bundle an interpreter or build a dedicated Python subsystem without a demonstrated need. Existing Hermes and Python development/handoff tools may continue to operate; replace first-party core dependencies with Rust incrementally where useful, without breaking existing workflows. A Python-backed integration may be retained when it provides meaningful value; document its dependency, rationale, optionality and security boundary. Port legacy test fixtures to Rust where practical; optional differential tests can retain Python. Verify Python-absent core operation on Windows.

## Source inventory / crosswalk
- Legacy source: https://github.com/robertheadley/Hermes-Doofus/blob/main/README.md and docs/orchestration.md, docs/provenance.md, docs/model-capabilities.md, doofus_memory/README.md; inventory all tools, hooks, services, settings, schemas, migrations and contract tests. Preserve original behavioral contracts and history. Use actual source revisions in the crosswalk.
- Native baseline: docs/architecture/AGENT_TASK_CONTRACTS.md, .doofus/task-ledger.json, docs/AGENT_HANDOFF.md, apps/hermes-native/docs/BACKLOG.md. Portable handoff, revisions, leases, typed events, MATC extension point and Gateway adapter already exist; manual handoff is not automated process orchestration.
- Framework: https://github.com/robertheadley/doofusdock/blob/main/docs/ARCHITECTURE.md, capability manifest, integration/doofusdock-status.json in app docs. Check pinned and latest capability evidence; distinguish present, partial, planned, missing, incompatible.
- Related issues #1 (URNE hierarchy/Swarm) and #2 (recursive delegation). Research basis: user-supplied report “Doofus Code: architecture and implementation strategy for a multi-agent coding harness”, 2026-12-02. The report is not independently verified here; revalidate external protocols against supported installed versions.
- For each requirement record legacy file/symbol/test, native implementation/evidence, framework provider/version, reuse/adapt/port/new decision, owner, dependencies, acceptance tests and status. Do not infer parity from filenames.

## Phases and acceptance
### P0 — inventory and foundations (start now)
- [ ] Produce machine-readable legacy/native/Dock crosswalk with evidence, scope and acceptance criteria; map all excluded legacy rows plus newly evolved plugin capabilities; inspect original doofus-code only where needed to recover omitted contracts.
- [ ] Establish canonical task/requirement/evidence/plan/run/permission authority; reconcile existing portable JSON/JSONL contracts and legacy SQLite/event stores. Versioned migration, backup, rollback, import/export, rebuildable URNE projection. No dual writer or duplicate authority.
- [ ] Add adapter boundary around existing Hermes Gateway, capability probe and raw/redacted event contract; keep existing working flow unchanged. Test regression and fail-closed behavior.
- [ ] Decide per capability whether reuse existing Rust infrastructure, port pure logic into Rust, or bridge a legacy implementation where justified under the Rust-first policy above. Preserve original contract fixtures; differential tests before cutover.

### P1 — restore original governance and intelligence
- [ ] Truth Layer: intake authority, stable requirement extraction/reconciliation, exact plan revisions, inspected-plan acceptance, execution evidence, semantic judge availability and final claim gate; verified/partial/blocked/failed/declined truthful disposition.
- [ ] Project safety: scoped permissions, pre-tool hooks, validation preflight, policy observe/advise/enforce, audit, causal trace, activity feed, redacted diagnostics, exact retry/recovery, MCP authenticated bridge and event subscriptions where supported.
- [ ] Task compiler, cognitive modes, role/model profiles, model-aware task compiler (MATC), capability resolution, strategy routing, independent review, decline, bounded subagents, worktrees, Git checkpoints and rollback.
- [ ] Memory: local durable JSON/hash-chained journals, rebuildable SQLite FTS/graph/embeddings, structural code index, watcher, tree-sitter/LSP, conflict and authority-aware recall, transfer hypotheses, reusable capability registry/mining and reuse planner. Preserve provenance and user controls.
- [ ] Software provenance/open-source attribution engine: source/commit/license/modification/evidence lineage, structural matching, attribution ledger, language adapters, evaluation fixtures; preserve uncertainty and avoid false attribution.
- [ ] Vault: scoped encrypted credentials, injection, redaction, authorization and legacy migration; never copy plaintext secrets into event logs. Debugger, task tree, evidence inspector, logs, progress and measured ETA with uncertainty.
- [ ] UI automation: map legacy CDP journeys to native DoofusDock debug/registered actions where supported; preserve browser-specific capabilities separately. Reuse UWS, URNE, UCM, extension registry, layouts, A2UI and dataflow; request generic framework gaps upstream instead of implementing duplicate framework primitives.

### P2 — heterogeneous single-agent host
- [ ] Define versioned AgentAdapter probe/capabilities/create/resume/submit/cancel/events/approval/snapshot contract. Hermes first, then Codex app-server or JSONL, Antigravity structured CLI, Gemini ACP/JSONL; later Claude Code, Copilot CLI, OpenCode, OpenHands, OpenClaw. Verify actual interfaces/auth/service terms. Tier A native protocol, B structured stream, C one-shot JSON, D text, E PTY fallback; explicit unavailable capability.
- [ ] Keep ACP editor-agent, MCP tools/resources, A2A peer agents and OpenTelemetry distinct. Normalize control, not intelligence. Preserve lossless permitted vendor event evidence with mandatory secret redaction and metadata-only sensitive payload policy; schema versions, sequences, task/run IDs, causality, traces and artifact references.
- [ ] Adapter conformance: discovery, unsupported capabilities, stream ordering/partial UTF-8, backpressure, unknown events, session resume, soft/hard cancellation, timeout, approvals, authentication failure, crash, replay, idempotency, workspace/secret isolation. No silent fallback. Record model/provider/harness/adapter identity separately.

### P3 — isolated parallelism and durable execution
- [ ] One owner per task/subtree; immutable base revision, worktree, write scope, lease epoch/fencing and expiry; OS-backed isolation separate from Git worktrees. Reject stale completion. Never race on primary checkout.
- [ ] Durable event journal/checkpoints, atomic transitions, idempotency keys, recovery of ambiguous side effects; cancellation requested/acknowledged/terminated/remote confirmed distinct. Explicit merge gates: build/tests/acceptance/semantic conflicts/review.
- [ ] Independent reviewers receive controlled task/patch/evidence, not persuasive builder transcript; evaluator prompt-injection protection. Preserve least privilege across delegation; prevent authority laundering; per-agent environment/credentials/network policy and typed approvals.
- [ ] UTE for deadlines, leases, retries, wakeups and measured ETA when verified available; otherwise expose explicit gap. UDE for DAG/dependency invalidation when verified available; do not invent second dependency authority.

### P4 — dependency-aware adaptive orchestration
- [ ] Inverse Conway maneuver: communication follows actual technical dependency graph, not a fixed org chart. Stable module ownership plus independent review; artifact-first contracts, typed delta messaging, sparse coordination where possible.
- [ ] Default one agent; additional agents only when specialization, independence or parallelism outweigh coordination, merge, context, latency and cost. Compare supervisor/workers, DAG, blackboard, actor hierarchy, contract-net, independent generate/select; peer chat/debate opt-in only.
- [ ] Host-controlled capability bidding/routing from measured task-class/repo/language/model/harness cost, time, success, intervention and availability. User pins and budget constraints; no invisible provider changes. Nested orchestration only with bounded depth, scope, lease, budget, authority and return contract.
- [ ] Hierarchical URNE task/agent tree, separate dependency edges, timelines, approvals, artifacts, cost and provenance; optional event-grounded reticles per #1, no extra model calls for UI.

### P5 — remote peers and evaluation
- [ ] A2A remote nodes after local adapter and governance conformance; authenticate and constrain remote tasks and distinguish cancellation uncertainty.
- [ ] Benchmark independent/interface/pipeline/shared-state/adversarial tasks, single vs homogeneous/heterogeneous agents, isolated workers, reviewer and artifact-only vs peer chat. Measure correctness, dependency satisfaction, accepted patches, wall time, cost, tokens, turns, merge/semantic conflicts, human interventions, rollback, approval wait, context bytes and synchronization cost; long-horizon compaction and selector quality. No invented performance estimates.

## Definition of done
Each slice has an accepted plan, regression tests, evidence mapped to requirements, source provenance, native/headless and live acceptance as applicable, and an explicit rollback/compatibility path. Preserve existing behavior until equivalent replacement is demonstrated. No production execution or agent spawning authorized merely by this roadmap.
