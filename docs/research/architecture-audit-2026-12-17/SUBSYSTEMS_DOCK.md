# DoofusDock

Paths are relative to D. The source inventory also lists host, demo, test, example and tooling files. Named test modules are present in the source. The [implementation record](IMPLEMENTATION.md) identify the suites actually run.

## UDE dependency and invalidation

**Implementation and contract.** `crates/doofusdock-core/src/ude_procedural.rs:243` stores nodes and directed adjacency in ordered sets and maps, with edge metadata and generations. `:561` checks insertion and invalidation cycles. `:822,908` use breadth-first search and iterative strongly connected components. `:1003` propagates multiple dirty roots, then orders work topologically. Feedback edges have a different policy from invalidating edges.

**Assessment.** Sufficient as a deterministic reactive DAG. The graph already limits several operations and supports atomic batches. Tree operations add logarithmic factors to graph traversal. Edge insertion sums adjacency sizes and can run a cycle search before rejecting an over-budget addition. A stored edge count and early capacity check could reduce rejected work if mutation paths preserve the count. Check root creation and batch rollback against all advertised bounds. Compare full recomputation with dirty propagation on identical edits.

**Coverage.** Inline tests around `:1285,1428,1776` cover graph contracts and bounded atomic batches. The UDE filtered run passed 13 tests. Test duplicate edges, saturated budgets and fan-out under repeated insertion.

## UCM capability and widget contracts

**Implementation and contract.** `crates/doofus-ucm/src/semantics.rs` validates semantic regions, components and claims. `capability_planner.rs:641-848` derives requirements, scans capability specs, applies domain, unit and sensitivity constraints and ranks with fixed weights. `:851-920` builds a dependency order. `compiler.rs` selects implementations and emits derived evidence. `widget.rs`, `ecosystem.rs`, `a2ui_catalog.rs` maintain typed properties, schemas, manifests and catalog projections.

**Assessment.** Improvable. Requirement derivation deduplicates by tag before inspecting later components with the same tag. Different units, streaming roles or sensitivity can be lost. The planner also has a mixed-domain exception and reports fixed algorithm estimates. Topological ordering ignores absent dependencies while its emitted dependency list can retain them. The toolkit fallback needs a missing-target test. The [direct probe](ucm-probe.json) produced ExactMatch for play-first and Restricted for capture-first with the same hint. The fixture is structurally valid and deliberately uses the same hint for both roles. These are selection-contract risks. A downstream permission gate may still reject an operation. No hardware or destructive operation was attempted. Scan cost grows with requirements times library size, plus filtering and sorting. Group complete constraints before ranking and reject unresolved dependencies explicitly.

**Coverage.** The UCM library run passed 32 tests. Add paired same-tag components with conflicting units and sensitivity, reorder them, and check order independence. Verify missing target implementations and compare declared cost with measured latency.

## UWS workspace and layout

**Implementation and contract.** `crates/doofusdock-core/src/workspaces.rs` holds workspace-keyed maps, document contexts and bounded history. `workspaces/catalog.rs` owns workspace identity and lifecycle. Layout ownership stays in the layout document. `model.rs`, `operations.rs`, `constraints.rs`, `layout_ir.rs` and `box_layout.rs` represent and transform layout trees. `persistence.rs` validates bounded documents and uses temporary files, sync and replacement.

**Assessment.** Sufficient for explicit document ownership. Workspace context history can retain multiple owned documents, so memory scales with document size times retained revisions. Repeated tree scans and clones can dominate large layouts. Benchmark move, undo, restore and focus operations under nested splits. Consider shared immutable snapshots or compact deltas only if memory savings justify replay and migration complexity. Atomic replacement does not authenticate a document or guarantee a multi-file transaction.

**Coverage.** Workspace tests live in `workspaces/tests.rs` and inline modules. Layout, persistence and operations have their own tests. Check interrupted replacement, malformed size/depth, panel ownership and undo after reload.

## UTE and theme compilation

**Implementation and contract.** `theme_compile.rs`, `theme_ir.rs`, `theme_catalog.rs` and `theme_style.rs` compile typed token maps and validate style and contrast. `crates/doofus-theme-compiler/src/optimizer.rs:227` searches coordinate changes and structural candidates with a silhouette guard. `closed_loop.rs`, `runtime_eval.rs` and `transactional_eval.rs` evaluate candidates. `theme_transition.rs` and `property_animation.rs` implement adjacent timing behavior.

**Assessment.** Improvable search cost. Each candidate may trigger full compilation and evaluation. Cost scales with candidate count times evaluation cost. Bounded local search provides no global optimum guarantee. Cache evaluations by canonical candidate and evaluator version, then test against uncached output. Preserve deterministic tie breaking, contrast checks and silhouette constraints. The backlog describes UTE as planned shared timing work. Existing animation and transition modules do not establish a complete UTE implementation.

**Coverage.** Theme compiler and core inline tests cover tokens, validation and transitions. Measure search quality and compile count on fixed seeds. Include infeasible constraints and floating-point boundaries.

## Application compilation and runtime

**Implementation and contract.** `app_compiler.rs` in the theme compiler lowers semantic inputs into application artifacts. Core `application_ir.rs:556,1060` validates typed structures. `app_package.rs`, `app_runtime.rs`, `data_flow_contracts.rs`, `application_async.rs`, `application_stream.rs` and `application_realtime_stream.rs` carry execution and state contracts. `numeric_automation.rs` and `application_state_history.rs` cover controls and history. UCM resolution supplies capability choices.

**Assessment.** Improvable at phase boundaries. Validation should precede lowering and execution, with stable diagnostics for unknown references and unsupported targets. Rebuilding the entire artifact after a local semantic change may repeat work. Evaluate a dependency-aware lowering cache keyed by semantic input, compiler version, target and capability manifest. Test deterministic serialization and invalidate on changed permissions or dependencies. Inspect asynchronous cancellation and stream backpressure separately from compilation.

**Coverage.** Inline application IR, runtime, stream and automation tests exist. The focused run did not execute the complete application pipeline. Use round-trip and differential compilation fixtures before changing caching.

## Geometry, inverse layout and numeric methods

**Implementation and contract.** Core `sdf.rs:44,119,479,775,879,1039` defines primitives, composition, gradients and evaluators. `curve.rs`, `vector_canvas.rs` and `box_layout.rs` cover curves, vector commands and layout. `crates/doofusdock-presentation/src/inverse_layout.rs:177,276,748` infers layout from observed rectangles and validates candidates through Taffy. The manifest includes Taffy for forward layout.

**Assessment.** Sufficient for bounded 2D geometry, with ambiguity in inversion. Pairwise rectangle checks can cost O(N²). Clustering and candidate search add work. Several layouts can explain the same image. Report residuals and alternatives. Smooth distance combinations can be approximate and need not preserve the exact distance property. Test finite values, degeneracy, transform scale and gradient behavior against analytic fixtures. Spatial indexing helps only once measured sizes justify its upkeep.

**Coverage.** SDF, vector, curve and inverse layout modules have inline tests. Compare forward round trips and perturbations at pixel boundaries. Record ambiguity and failure rates.

## Rendering, text and presentation

**Implementation and contract.** `crates/doofusdock-render-egui/src/wgpu_compositor.rs` plans passes and manages GPU resources with fallback paths. `doofusdock-render-wgpu` and `doofusdock-render-wgpu-common` expose rendering, input, accessibility, text and shared SDF code. Core `msdf.rs`, `text_engine.rs`, `lighting.rs`, `pbr_shading.rs` and `procedural_texture.rs` support specialized data. Presentation `scene.rs`, `spatial.rs`, `timeline.rs`, `animation.rs`, `motion_blur.rs` and `visualization.rs` supply scene and time models.

**Assessment.** Sufficient as a layered renderer. Resource reuse reduces allocation, but pool lifetime, device loss and CPU/GPU agreement need controlled tests. Frame cost depends on pixels, passes, geometry and overdraw. Text shaping, atlas sampling and accessibility require independent checks. Compare reference renders with fixed seeds and tolerance, including low DPI, resized surfaces and device loss. Do not apply a 3D ray-marching assumption to every 2D SDF operation.

**Coverage.** Renderer and presentation crates include inline tests and showcase examples. GPU device behavior and visual quality were not validated in the focused run. `doofusdock-host-egui`, demo, kinetic-chaos, bench, audio and assets crates are integration or workload owners.

## Host interaction and supporting contracts

`service.rs`, `rules.rs`, `history.rs`, `diff.rs`, `events.rs`, `drag.rs` and `widget_interaction.rs` implement document commands, reversible changes and interaction. `semantic_content.rs`, `semantic_markdown_stream.rs` and `semantic_markdown_rushdown.rs` handle structured text and streaming updates. `a2ui.rs`, `dtcg.rs`, `ucm_bridge.rs`, `ui_definitions_export.rs` and `extensions.rs` project external formats and capabilities. These paths should retain typed validation and deterministic revisions. Complexity risk comes from repeated projections and history copies. Differential replay and malformed-input tests can distinguish redundant work from necessary isolation. The demo and showcase paths exercise hosts and examples, with production ownership remaining in the core and renderer crates.
