# Architecture audit implementation — 2026-12-18

## Scope and evidence

The prior audit inventories the working copies as of 17 December. The copied inventories and findings are historical snapshots. Their original byte hashes and limitations are recorded in [snapshot provenance](snapshot-provenance.json). The original large inventories and raw AGY transcripts remain in the local audit workspace.

AGY supplied the initial research and was used again for bounded backend and Dock reviews. Both follow-up reviews timed out with partial output. Codex independently checked actionable claims against source and tests. The Dock review identified restricted providers reached through dependencies and target-name normalization. Both received regression coverage. Broader suggestions concerning algorithm costs and identity stability remain unproven or require compatibility design.

Primary publications, licensing notes, conflicting evidence and applicability limits are in [Research](RESEARCH.md). The implementation inventories are [backend](SUBSYSTEMS_BACKEND.md), [Dock](SUBSYSTEMS_DOCK.md), and [native and audio](SUBSYSTEMS_HOST_AUDIO.md). These files describe the historical snapshot. Current source and the receipts below govern implementation status.

- Backend [commit 2ba7a6a](https://github.com/robertheadley/Hermes-Doofus/commit/2ba7a6a01ac45963031867a4ad4bfdb7edf0becc) passed 482 scoped tests. [URNE benchmark](https://github.com/robertheadley/Hermes-Doofus/blob/2ba7a6a01ac45963031867a4ad4bfdb7edf0becc/docs/benchmarks/urne-2026-12-18.json) compares different diagnostic contracts on synthetic graphs. Production speedup is unverified.
- Dock [commit f9ddc49](https://github.com/robertheadley/doofusdock/commit/f9ddc49c9d0336cc26d10b35a917e8f82a32c7da) passed locked offline UCM and theme-compiler suites. The UDE measurement excludes cached-count maintenance and supports no production speedup claim.
- Native pins the published Dock revision and mirrors the UCM source and tests. The prior pinned planner matched upstream before the update. Other vendored local overlays are retained.
- Cuivr and the original Dock task checkout were left untouched. A daily local follow-up checks for explicit handoff and a stable published revision. Stopped or idle tasks do not establish handoff. The follow-up never restarts those tasks.

## Findings and owners

| Finding | Status | Canonical owner | Evidence or next gate |
| --- | --- | --- | --- |
| AUD-01 | Implemented in backend | URNE owner, docs/urne.md and .roo/knowledge/followups.md | SCC witness and random oracle tests. Recheck consumers that counted paths. |
| AUD-02 | Implemented in Dock | UCM-16, docs/ucm/UCM_REQUIREMENTS.csv | Reorder repeated tags with different sensitivities and units. |
| AUD-03 | Implemented in backend | Memory identity and .roo/knowledge/followups.md | Canonical encoding, legacy collision checks and retained references. |
| AUD-04 | Implemented in backend | Memory retrieval and provider | Compare full trusted scope with missing and forged dimensions. |
| AUD-05 | Implemented in backend | Memory retrieval | Test naive, aware, missing and malformed timestamps. |
| AUD-06 | Exploratory measurement only | Dock docs/BACKLOG.md, UDE | Compare counted edges and early rejection against full recomputation with saturation and rollback. The original dirty snapshot differs from published Dock. |
| AUD-07 | Implemented in Dock | UCM-16 | Exercise missing, restricted and nondeterministic transitive dependencies. |
| AUD-08 | Experimental candidate only | Native docs/BACKLOG.md, memory URNE | Compare forward-order fast path with DFS fallback on identical ordered edges. Retain exact cycle decisions on generated graphs. |
| AUD-09 | Pending benchmark | Native docs/BACKLOG.md, code context | Compare syntax coordinates with parser/compiler facts on Unicode, aliases, dynamic references and changed blobs. |
| AUD-10 | Pending benchmark | Backend lifecycle boundaries plan | Compare full compilation and revision-keyed reuse under policy, evidence and requirement changes. |
| AUD-11 | Pending benchmark | Backend lifecycle boundaries plan | Enumerate bounded write and retry interleavings against the full audit oracle. |
| AUD-12 | Pending benchmark | Backend follow-up ledger | Separate malformed or failed analysis from valid empty results; measure false reuse. |
| AUD-13 | Pending benchmark | Dock docs/BACKLOG.md, UWS | Measure retained bytes and undo p95 over nested layouts, preserving ownership and replay. |
| AUD-14 | Pending benchmark | Dock docs/BACKLOG.md, UTE | Compare clock conversions and cancellation against stream clock and Cuivr sample-clock fixtures. |
| AUD-15 | Pending benchmark | Dock docs/BACKLOG.md, theme | Compare incremental and full candidate evaluation at equal budgets and identical seeds. |
| AUD-16 | Pending benchmark | Dock docs/BACKLOG.md, application compilation | Compare changed-component lowering with full compilation and verify package equality. |
| AUD-17 | Pending benchmark | Dock docs/BACKLOG.md, geometry | Measure forward residual and ambiguity on noisy, rotated and degenerate fixtures. |
| AUD-18 | Pending hardware benchmark | Dock docs/BACKLOG.md, renderer | Compare CPU reference error, GPU frame p99, memory and device-loss recovery. |
| AUD-19 | Deferred until Cuivr handoff | Cuivr rust-port/PORT_PLAN.md and benchmark ledger | Measure callback deadlines, allocation and stage parity at 44.1/48/96 kHz on actual audio hardware. |
| AUD-20 | Pending benchmark | Native docs/BACKLOG.md, prompt compiler | Compare full compilation with revision-keyed reuse, including policy and ledger changes. |
| AUD-21 | Pending fault experiment | Backend persistence owner | Inject crashes between journal, file and index writes. Measure logical and host writes and recovery. |
| AUD-22 | Pending benchmark | Backend provenance status ledger | Evaluate labeled overlap pairs. Keep license and authorship claims grounded in independent evidence. |
| AUD-23 | Deferred until Cuivr handoff | Cuivr rust-port/PORT_PLAN.md | Separate parameter-validation errors from first-event sequence zero and verify error attribution. |
| AUD-24 | Deferred until Cuivr handoff | Cuivr rust-port/PORT_PLAN.md | Compare bounded queue removal strategies with owned-event removal and ordering parity. |

## Experiment rules

Keep permissions and provenance as hard constraints. Compare identical inputs, seeds, outputs and failure cases. Report cold and warm latency, p95, CPU and peak memory where measurable. Include logical and host writes for persistence. Device wear and audio/GPU deadlines require hardware telemetry. A passing fixture does not establish live acceptance.

Native cycle-decision experiments exercise the existing DFS kernel and a test-only forward-order shortcut. The candidate falls back to DFS after an accepted backward edge. Retain the production algorithm until representative workloads and end-to-end correctness justify a change.


The [native cycle receipt](../../benchmarks/native-urne-cycle-2026-12-18.json)
records the five debug-build samples for each synthetic size. The native
library suite passed 592 tests with 2 ignored. The separate benchmark ran
successfully. The vendored UCM suite passed 29 unit and 9 planner tests.
