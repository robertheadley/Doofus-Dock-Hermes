# Native host and Cuivr

Paths are relative to N or C as marked. Source inspection covers the working copies. These components have independent versions and authority boundaries.

## N — Source context and code analysis

**Implementation and contract.** `apps/hermes-native/src/context_code_index.rs` reads committed Git blobs. The `context_*_modules.rs`, `context_rust_*.rs`, `context_python*.rs` and `context_script*.rs` modules extract syntax facts. `context_code_graph.rs:200,265` builds bounded adjacency and breadth-first neighborhoods. `context_packet.rs` selects role-scoped context under byte budgets. These facts describe syntax and repository state.

**Assessment.** Sufficient for bounded context discovery. Syntax edges can be incomplete for dynamic dispatch, aliases and generated code. BFS with ordered maps and sets incurs logarithmic lookups. Evaluate dense index vectors and immutable parsed facts keyed by blob hash. Preserve ordering and budget accounting. Test Unicode, BOM, final newline and long lines against parser column conventions. A compiler or language server may supply stronger facts at greater cost.

**Coverage.** Inline context tests and source parser fixtures cover extraction and graph behavior. Add differential tests against compiler facts on a labeled corpus. File changes outside committed Git objects need explicit handling.

## N — Prompt compilation

**Implementation and contract.** `context_prompt_compiler.rs:176` validates the task ledger revision, requirements and optional plan before serializing a structured packet. It fingerprints canonical input and formats escaped model-family text. Preview inputs can be supplied without a ledger. The output carries no execution authorization.

**Assessment.** Sufficient as a deterministic compiler boundary. Repeated serialization and packet assembly scale with input size. Cache only against complete ledger, policy, context and formatter versions. Test output stability, escaping, stale revisions and truncation while preserving mandatory requirements. Text formatting cannot establish that a model followed the instructions.

**Coverage.** Inline compiler tests cover revision and serialization contracts. Backend task compilation has its own authority model. Cross-validate shared fields before aligning implementations.

## N — Local memory and URNE projection

**Implementation and contract.** `memory_store_read.rs`, `memory_legacy.rs`, `memory_neighbors.rs` and `memory_task_links.rs` read and project local memory. `memory_urne.rs:191-265` constructs visible nodes, typed candidate edges and a bounded acyclic projection. Each new endpoint pair checks reachability with `closes_cycle`. Parent and child lists are sorted and deduplicated. `memory_journal.rs:163` checks hash links and monotonic state against a trusted tip.

**Assessment.** Improvable at scale. Per-edge reachability can cost O(E(V+E)) after candidate construction. Greedy cycle removal and edge caps depend on candidate ordering. The graph is a projection and can omit relationships. Preserve typed edges, visibility, truncation indicators and deterministic priority. The later adjacency deduplication prevents the duplicate child-list issue suggested in the partial AGY review. Journal integrity depends on trust in the tip and recovery state.

**Coverage.** Inline memory graph and journal tests cover bounded projection and recovery. Compare candidate ordering, parallel edge kinds, cycles and caps against a reference implementation.

## N — Provenance and persistence

**Implementation and contract.** `provenance_scan.rs` reads bounded committed Git objects. `provenance_gate.rs`, `provenance_policy.rs`, `provenance_receipt.rs`, `provenance_headers.rs`, `provenance_license_files.rs` and `provenance_manifests.rs` collect and evaluate source evidence. `session_peer_sync.rs` exchanges bounded hints. Local persistence and gateway event deduplication maintain separate identities and ownership.

**Assessment.** Sufficient for evidence collection with explicit unknowns. Content hashes establish equality of bytes. They do not establish licensing, source authority or remote identity. Reject stale or untrusted hints at the owning gate. Measure Git object read amplification and test missing objects, symlinks, repository changes and replay.

**Coverage.** Inline provenance, scan and gateway dedup tests exist. Integration with a live provider and full host recovery remain unverified.

## N — Gateway, workspace and UI

**Implementation and contract.** `gateway_runtime.rs`, `gateway_attach.rs`, `gateway_event_dedup.rs` and `session_owner.rs` manage connections and session ownership. `layout.rs`, `app.rs`, `native_window.rs`, `workbench_theme.rs`, `reasoning.rs` and the context review UI render and edit host state. `plugin_catalog.rs`, `skill_catalog.rs` and `repo_discovery.rs` expose catalogs and discovery.

**Assessment.** Sufficient as a host integration boundary. Session ownership and idempotency require tests across reconnects, duplicate events and cancellation. Catalog entries remain descriptive until the execution owner grants authority. Local UI state and backend records have separate lifecycle ownership. The workspace view design documents include planned behavior that is not fully implemented.

**Coverage.** Native inline tests and automation cover routing, UI and ownership. Full desktop and external-service journeys were not run in this audit.

## C — Audio synthesis and numerical DSP

**Implementation and contract.** `rust-port/synth-core/src/engine.rs:601` renders into caller buffers. `dsp.rs:178,193,261` includes fractional delay, filtering and waveguide updates. `voice.rs`, `divisi.rs` and `math.rs` manage voice routing and numerical primitives. `src/audio/brassDspCore.ts` and `brassWorkletCode.ts` provide TypeScript reference and worklet paths. Fixed sample rates, seed and parameter trajectories determine parity.

**Assessment.** Sufficient for the tested core. Work scales with frames, active voices and modulation routes. Delay-line memory depends on maximum delay and sample rate. Floating-point behavior, interpolation, denormals and unstable feedback deserve explicit bounds. Measure callback worst-case latency and allocation at 44.1, 48 and 96 kHz. A bitwise fixture on one path cannot establish all platform parity.

**Coverage.** The Rust core library run passed 165 tests with one ignored in the private source snapshot. `parity.rs` and `performance.rs` contain harness support. Existing parity receipts cover specific fixtures and conditions. Cuivr changed during review. The source inventory and snapshot test differ for four files, as listed in the snapshot receipt. Live device underruns and cross-platform accuracy remain unmeasured here.

## C — Clock, scheduling and transport

**Implementation and contract.** `runtime.rs:15,82,276` defines the sample-frame clock, tempo map and bounded event queue. `scheduled.rs:526` dispatches events into rendered blocks. `live_score.rs`, `ensemble.rs`, `realtime_host.rs` and `midi.rs` support live transport and routing. Stable ordering at equal frames is important for reproducibility.

**Assessment.** Improvable with end-to-end deadline measurements. Tempo conversion must preserve monotonicity across tempo changes and seeks. Queue capacity and late event behavior are part of the contract. Precompute work outside the callback and test simultaneous events, overflow, seek, pause and restart. Dock timing consumers may share a time representation while retaining their own clock authority.

**Coverage.** Core unit tests cover scheduling and transport. Measure maximum callback time and underruns on real devices with contention and buffer-size variation.

## C — Scores, interpretation and effects

**Implementation and contract.** `musicxml.rs`, `score_playback.rs`, `score_directions.rs` and `performance.rs` parse and plan notation and performance directions. TypeScript counterparts include `musicXmlParser.ts`, `directionTimeline.ts`, `ornaments.ts` and `scoreFollow.ts`. `postfx.rs` implements effect processing and convolver-related paths. `BrassEngine.ts` hosts WebAudio effects and control.

**Assessment.** Improvable at semantic boundaries. Score notation needs rational beat relationships, tempo integration and explicit ornament timing. XML parsing requires bounded input and unsupported-feature reporting. Effect parity depends on impulse response, normalization, seed and browser implementation. Compare stage outputs with fixed inputs and tolerances. A dry PCM match cannot establish full effect parity.

**Coverage.** Rust core tests include pinned Chromium response and effect-stage fixtures. `rust-port/PORT_PLAN.md` and `rust-port/docs/BENCHMARKS.md` record further parity status. Browser and complete score journeys were not rerun.

## C — Rendering and Dock integration

**Implementation and contract.** `src/components/AcousticStage.tsx` draws time, spectrum and bore views. `ScoreView.tsx` follows score positions with SVG rendering. `rust-port/application-package`, `themes` and `doofusdock-synth-adapter` define native packaging, style and Dock capability boundaries. The adapter depends on Dock contracts.

**Assessment.** Sufficient as a consumer integration. Frame loops should reuse buffers and avoid unnecessary geometry regeneration. FFT display is a sampled visualization, with resolution and latency governed by window length and update rate. Compare frame time and visual residuals under fixed audio input. Keep user interaction and real-time synthesis on separate schedules.

**Coverage.** Existing browser and Rust fixtures support individual paths. Visual parity, GPU behavior and native adapter integration were outside the focused run.
