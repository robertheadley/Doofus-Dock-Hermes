# URNE Computational Design Grammar: A Phased, URNE-Native Semantic Architecture Compiled to Doofus UI

**Robert Headley — Doofus ecosystem | Research and architecture whitepaper | v0.4 | 2026-12-18**

**Status:** Proposed architecture, not a shipped implementation or peer-reviewed experimental result. AI-assisted literature synthesis and drafting. Ownership direction (Option B) is drafted in [ADR_URNE_DESIGN_GRAMMAR_OWNERSHIP.md](../architecture/ADR_URNE_DESIGN_GRAMMAR_OWNERSHIP.md); author sign-off, URNE v3+ write-contract schema and original grammar experiments remain outstanding. No change to runtime behavior or canonical ownership is authorized by this paper.

## Abstract

Interface frameworks make controls reusable, but typically leave the relationships that make an entire composition coherent implicit in human judgment, templates or prompts. Generative models can propose visually interesting designs yet cannot alone guarantee semantic integrity, accessibility, stable interaction or fidelity to a project's design language. We propose a typed, stratified computational design grammar with a three-role separation between semantic representation, authoritative persistence and 120 Hz runtime execution, codified in [ADR_URNE_DESIGN_GRAMMAR_OWNERSHIP.md](../architecture/ADR_URNE_DESIGN_GRAMMAR_OWNERSHIP.md). In Phases 0–2, URNE v2 serves strictly as a deterministic, read-only inspection and provenance projection over existing Dock and Doofus Code owners. In Phase 3+ (via gated versioned migration), URNE v3+ becomes the canonical read/write semantic graph for new cross-cutting design knowledge—reusable rules, profiles, design relationships and governed preferences—compiled into Dock's fast-path UDE/Taffy/theme runtime rather than traversed per frame. The grammar combines semantic roles, relational rules, parameterized geometry and perceptual attributes, constrained responsive composition, explicit author intent and evidence-based evaluation. It distinguishes mandatory validity from contextual aesthetic preference. New controls can derive their presentation from the application rather than receiving isolated handcrafted styles. The proposed contribution is an integrated lifecycle of design representation, execution, inspection, adaptation and governed learning, not a new universal theory of beauty. We specify formal contracts, ownership boundaries, incremental execution, security, a staged implementation and controlled experiments. No performance or aesthetic improvement is claimed for Doofus until measured.

**Keywords:** computational design, shape grammars, attributed graphs, URNE, adaptive interfaces, constraint solving, SDF, aesthetic evaluation, human preference, incremental computation.

## 1. Motivation and research questions

The objective is to make coherent, expressive design the default for applications made with Doofus UI. Adding a button, graph, dialog, dock or newly generated widget should not require an agent to reinvent its visual language. A design grammar is more than a palette, a token table or a component catalog: it specifies admissible compositions and context-sensitive relationships between their parts. It must allow industrial instrument panels, retro workstations, editorial interfaces and deliberately asymmetric compositions without reducing them all to a generic style.

Four questions govern the work:

1. Can a minimal semantic component specification yield a suitable presentation, with traceable rule derivation and no loss of interaction identity?
2. Can grammar-aware insertion and responsive changes preserve surrounding design intent with less manual work than current compilers?
3. Can explicit rules and learned preference complement each other without weakening mandatory constraints or homogenizing creative output?
4. Can this be accomplished within the existing project architecture and measured interactive budgets, without redundant authorities, rendering engines or persistence churn?

The intended audience includes framework implementers, HCI researchers, design-system authors and agentic software developers. Non-goals include replacing application business logic, inferring permissions from appearance, proving universal beauty, creating another styling language, or requiring a remote neural model to render ordinary controls.

## 2. Foundations and related work

### 2.1 From formal design to semantic graphs

Stiny and Gips introduced shape grammars as a generative formalism for art and composition [1]. Their transformational approach inspires reusable design families, but unconstrained geometric rewriting is not an appropriate default for an interactive UI: the identity of a focusable control, its action and its data binding must survive changes in geometry. Knuth's attribute grammar approach [2] suggests separating inherited context (theme, density, modality) from synthesized properties (intrinsic sizes and child constraints). Chok and Marriott's constraint multiset grammar work [3] demonstrates an explicit connection between visual grammar specifications and generated user interfaces. These formalisms motivate a bounded, attributed semantic graph rather than arbitrary recursive rewriting.

A graph is useful because a UI is not only a containment tree. Labels, controls, signal-flow peers, focus order, dependencies, alignment groups and design relationships can cross tree boundaries. Stable identity and explicit graph edges permit semantic preservation, selective invalidation and explanations. A conventional component library supplies the vocabulary; grammar supplies rules about when and how that vocabulary is expressed.

### 2.2 What existing systems actually demonstrate

| Work | Evidence and scope | Transferable lesson |
| --- | --- | --- |
| SUPPLE / SUPPLE++ [4] | Research systems generate interfaces tailored to device, task, preferences and abilities; published motor-ability studies report performance improvements. | Optimize usability and accessibility, not just screenshot appearance. |
| Cassowary [5] | Incremental linear arithmetic constraints, suitable for many continuous UI geometry problems. | Warm-start local continuous solves; do not rebuild the whole graph every frame. |
| DesignScape [6] | Interactive suggestions for arrangement and scale in graphic design. | Offer alternatives, preserve author-selected elements, and keep designers in control. Static designs are not equivalent to live app usability. |
| ORC Layout and ORCSolver [7,8] | Disjunctive layout constraints combine flow and conventional constrained layout. | Represent alternative responsive topologies explicitly. No implication that arbitrary ORC searches meet a frame budget. |
| Reinecke and Gajos [9] | Approximately 2.4 million website appeal ratings from nearly 40,000 people indicate meaningful preference variation. | Separate context and individual preference from supposedly universal style scores. |
| Sequential Gallery [10] | Bayesian optimization eliciting relative visual choices through a gallery. | Learn preferences from bounded choices rather than arbitrary absolute beauty ratings. |
| UI grammar with LLMs [11] | Research on guiding LLM layout generation with explicit grammar. | Constrain generation structurally; evaluate production applicability independently. |
| UIClip [12] | Learned scoring and suggestions for visual UI quality. | Use a specialized model as an optional candidate ranker, never as sole acceptance evidence. |
| LayoutRectifier [13] | Optimization-based refinement of generated graphic layouts, including alignment and overlap. | Explicit correction complements generation; retain semantic and interactive verification beyond geometry. |
| DTCG [14] and A2UI [15] | Interchange and catalog mechanisms for design values and declarative interfaces. | Boundary adapters, not replacement authorities or unrestricted generated code. |

This is a selected, verified-link literature survey, not a systematic meta-analysis. Different experiments use different populations, tasks and outcomes. Static visual preference is not task performance; a low overlap score is not accessibility; a faster solver is not better design. Earlier research supplied to this project discusses Ngo's geometric measures, Aesthetics++, Sketchplore, Scout, GRIDS, SemanticAdapt, newer neural layouts, and preference optimization. Their exact effect sizes and full experimental protocols require further primary-text review before quantitative claims enter a publication. We intentionally avoid repeating unverified numerical claims. No experiments from the cited papers have been independently replicated here.

### 2.2.1 Critical review and quantitative evidence

Scout's primary paper [17] reports an evaluation with 18 designers and greater spatial diversity with comparable rated quality. A mean of 97 alternatives (range 19–280, SD 81) is reported in the author's dissertation; neither quantity nor diversity establishes superior aesthetic quality. GRIDS [18] (Dayama et al., CHI 2020) evaluates mixed-integer layout exploration across a ratings study ($N = 13$) and a design study ($N = 16$), reporting that designers incorporated optimizer suggestions in an average of 44.17% (SD = 21.42) of final designs, with mean SUS 71.79 (SD = 13.95) and mean CSI 53.04 (SD = 13.58). ARNAULD [26] (Gajos & Weld, UIST 2005, “Preference Elicitation for Interface Optimization”) evaluates preference parameter estimation on 40 variables, reporting 40–200 ms per query on a desktop PC for its maximum-margin learner versus approximately 40 seconds for Metropolis/Bayesian sampling. These findings motivate measuring human acceptance, specification effort, late-stage usefulness and exploration diversity rather than computed optimality alone.

Exact metrics from Aesthetics++, Learning Layouts, LayoutFormer++, LACE and LayoutRectifier remain open evidence-extraction tasks. Automated model-judge preferences in theme-sampling preprints must not be presented as human preference or a universal optimal sampling temperature. No such exploration curve is included in this paper.

### 2.3 Mathematical design is a vocabulary, not a universal law

Proportions, grouping, rhythm, hierarchy and curvature are useful because they organize choices into families and permit explicit relationships. They do not establish that a particular ratio is intrinsically beautiful. Cultural context, task density, user ability, familiarity, expressive intent and viewing conditions matter [9]. A dense audio workstation and a public information page should not be scored against the same whitespace target. Historical systems such as Hambidge dynamic symmetry and Christopher Alexander's properties of wholeness are interesting hypothesis generators; neither is a mandatory universal optimization target.

## 3. Repository context and ownership reconciliation

The destination is the native Doofus Code repository, [Doofus-Dock-Hermes](https://github.com/robertheadley/Doofus-Dock-Hermes), not the older doofus-code repository. A read-only inspection of main on 2026-12-18 found these relevant documents:

- [DOOFUS_UI_GRAMMAR.md](../DOOFUS_UI_GRAMMAR.md) describes an implementation contract, explicitly not a shipped checker. It assigns theme/layout/compiler inputs and widget contracts to Dock; Code selects the applicable contract and records evidence. A future grammar JSON view is a rebuildable projection, and the current document explicitly says URNE displays relationships rather than owning them.
- [DOOFUS_MEMORY_URNE.md](../DOOFUS_MEMORY_URNE.md) describes bounded, read-only projection into an existing URNE v2 envelope. JSON project memory remains authoritative.
- [ARCHITECTURE.md](../ARCHITECTURE.md) documents Dock's LayoutDocument as the only persisted owner of panel IDs and geometry and distinguishes local/headless tests from live runtime acceptance.
- [DOOFUS_ALBERS.md](../DOOFUS_ALBERS.md) documents deterministic resolved-color checks, OKLCH coordinates and OKLab distance. It explicitly does not claim whole-interface accessibility or automatic task-gate integration.
- [SUBSYSTEMS_DOCK.md](architecture-audit-2026-12-17/SUBSYSTEMS_DOCK.md) and [BENCHMARK_FOLLOWUP.md](architecture-audit-2026-12-17/BENCHMARK_FOLLOWUP.md) (pinning upstream Dock at `f9ddc49c9d0336cc26d10b35a917e8f82a32c7da` and native Code at `50fdc5e04672`), together with Dock's `URNE_INTEGRATION.md` and `A2UI_HOST_INTEGRATION.md`, document existing runtime building blocks:
  - Dock's URNE v2 integration is explicitly a read-only, rebuildable projection (emitting `LayoutDocument`, `WorkspaceProfileCatalog`, `ExtensionRegistry`, resolved themes and A2UI surfaces with derived state `unknown`), confirming URNE must not become an upstream hot-path runtime store.
  - Dock already ships `ude_procedural.rs` (reactive DAG with feedback vs. invalidating edges and BFS/SCC cycle checks, baselined in `AUD-06`), `doofus-ucm` (`capability_planner.rs`, `a2ui_catalog.rs`), Taffy forward layout plus `inverse_layout.rs` (baselined in `AUD-17`, $O(N^2)$ pairwise checks), and `evaluate_local_formula` (bounded pure expression evaluator: 16 allowlisted functions, max depth 16, max 2,048 bytes). Native prompt compilation is baselined in `AUD-20`.

This evidence clarifies two architectural boundaries, resolved via Option B in [ADR_URNE_DESIGN_GRAMMAR_OWNERSHIP.md](../architecture/ADR_URNE_DESIGN_GRAMMAR_OWNERSHIP.md). First, today's URNE v2 projection must not be treated as a persisted runtime store or an implicit copy of Dock/Code data: in **Phases 0–2**, URNE v2 remains strictly a read-only, rebuildable inspection projection while Dock retains ownership of `LayoutDocument`, theme, widget and permission contracts and Code retains ownership of task evidence and orchestration. In **Phase 3+** (activated only via an explicit versioned URNE v3+ schema and write-contract migration after Track 1 succeeds), URNE v3+ becomes the canonical read/write semantic IR for *new* cross-cutting design knowledge that has no existing owner (`DesignRule`, `DesignProfile`, `DesignRelationship`, governed `PreferenceModel` priors/deltas and reviewed rule promotions), while Dock compiles validated URNE v3+ snapshots into its fast-path runtime rather than traversing URNE per frame. Second, the two tracks across [DOOFUS_UI_GRAMMAR.md](../DOOFUS_UI_GRAMMAR.md) and this whitepaper are complementary phases of one pipeline:

- **Track 1 (Patch/Diff Governance — [DOOFUS_UI_GRAMMAR.md](../DOOFUS_UI_GRAMMAR.md)):** Pre-edit contract selection and post-edit diff checking for coding agents modifying native/JSX/TSX source within the Phase 0–2 URNE v2 projection boundary. Track 1 owns the initial native Workbench title-bar fixture.
- **Track 2 (Declarative Derivation & Runtime Composition — this whitepaper):** Semantic IR derivation, finite responsive alternatives and bidirectional Component Studio authoring compiled to Dock/UCM, reusing Track 1's declared contracts, rule IDs and evidence schema and transitioning to URNE v3+ semantic ownership in Phase 3+ per the ownership ADR.

While the 2026-12-17 architecture audit, Dock integration contracts and the Option B ownership ADR have been drafted/reviewed, concrete URNE v3+ schema/write-contract specifications, expression-evaluator reuse (`evaluate_local_formula`) and runtime grammar fixtures remain open for Phase 0/1. Do not create parallel YAML, JSON or scripting grammar stores; an external serialization can exchange data but never acquire independent authority.

## 4. Proposed formal model

Let an application design be a typed attributed graph X = (V, E, A), with stable nodes V, typed relationships E and dimensioned attributes A. Let C be an immutable evaluation-context snapshot, P a versioned design profile, and G a finite family of grammar modules.

Define a grammar module as G = (T, R, H, O, Q), where T is the admitted type and relationship vocabulary; R is the set of guarded derivation rules; H is the set of hard invariants; O is a set of contextual soft objectives; Q is a bounded family of permitted repairs and transformations. A rule r has:

    rule = (stable_id, version, scope, match, guard,
            reads, emits, precedence, authority, evidence)

Match selects a typed graph neighborhood. Guard is a bounded pure predicate over declared inputs. Emits produces typed values, constraints, objectives or explicitly authorized graph transforms. Rules have no ambient filesystem, network, credential or process access. Type checking distinguishes logical lengths, ratios, durations, color coordinates and semantic IDs.

A resolver D derives candidate properties Y = D(X, C, P, G). Layout and other evaluators find a feasible realization Z in F = {z : every applicable h in H holds}. Where F is empty, emit a conflict and keep the previous feasible result or an explicitly safe recovery surface; do not silently relax required constraints. Where feasible, minimize a lexicographic objective vector, e.g. (strong preference violation, moderate violation, weak violation, change cost). Aesthetic rank is contextual and can select among feasible candidates only. Multiple nondominated solutions may be offered to the author.

A production-grade realization must maintain the invariant that component identity, behavior, binding, accessible semantics and authority are preserved by visual transformations unless an explicit authorized semantic edit says otherwise.

### 4.1 Evaluation discipline

Stratify rules into acyclic dependency levels and reject cycles before activation. Because real UI layout couples top-down available bounds with bottom-up intrinsic metrics (e.g., wrapped text height driving a responsive topology switch), organize execution into a **bounded multi-phase pass order**: (1) inherited context and scalar token/style derivation (strictly acyclic DAG); (2) intrinsic content and text measurement; (3) discrete responsive branch selection with explicit thresholds, hysteresis and a hard iteration cap (e.g., at most 2 passes before falling back to the last safe feasible topology); (4) continuous layout solve; and (5) hard invariant verification. Within each level, independently computed candidates are collected before resolution; graph topology changes occur in bounded transactions, not uncontrolled recursive firings. A total precedence key provides stable candidate selection, but is not by itself a proof of confluence or cross-platform pixel determinism. Validate dependency acyclicity, pure rule behavior, complete conflict semantics and numerical reproducibility separately.

Explicitly partition derived attributes into **conjunctive/lattice constraints** (e.g., `min_width`, `max_height`, contrast floors) and **scalar properties** (e.g., color role, font family, corner radius). Conjunctive constraints combine by meet/intersection—both a target-size minimum and a label-fit minimum must hold simultaneously, emitting an infeasibility conflict on an empty interval rather than picking a single winner by precedence. Scalar properties resolve by deterministic precedence or fail closed on ambiguity. Hard system invariants are validated regardless of precedence. Author locks constrain candidates; neither locks nor preference weights can defeat mandatory safety/accessibility policy. Conflicting locks block the proposed commit, retain the last feasible version and present the conflict to the author. Among compatible scalar candidates, use explicit profile priority, scope locality, structural specificity and stable ID as deterministic tie-breakers. A repair is a new proposal evaluated against the same hard rules; a repair must not change the rule or reference example merely to manufacture a pass.

### 4.2 Abstract entity contract (not literal URNE syntax)

| Entity | Minimum semantics |
| --- | --- |
| SemanticRole | Domain intent, importance, interaction category, accessibility requirements |
| DesignRelationship | Typed source/target, direction, scope, strength, evidence |
| DesignProfile | Scoped module references, mode axes, inheritance, optional targets |
| DesignRule | Typed match, guard, derivation, declared dependencies, priority, version |
| Constraint | Predicate, hard or soft classification, applicability, diagnostic |
| Objective | Metric, direction, normalization, context, bounded weight |
| AuthorOverride | Property or relationship, scope, locked value, owner and reason |
| DerivedValue | Resolved property, authority, source revision and derivation trace |
| Evidence | Rule ID, test ID, actual result, threshold, environment, scope, status |
| RepairProposal | Bounded change, predicted impact, approval requirement |
| PreferenceModel | Local or shared scope, training provenance, allowed parameters, rollback |
| RuleVersion | Stable identity, revision, review state, migrations and source references |

Names are conceptual. Use existing URNE types, stable IDs, registries, graph edges and evidence records where equivalent. Do not invent a second identity system. A design grammar must be inspectable through the same semantic tools that inspect other project knowledge. The persisted definition of each rule has one owner; compiled attributes, caches and inspection projections are rebuildable.

### 4.3 MVP versus extensions

The entity inventory in Section 4.2 is a vocabulary for the eventual system, not a requirement to build every entity now. The minimum viable contract has five capabilities: (1) semantic roles and typed relationships; (2) bounded scoped derivation rules and profile parameters; (3) required constraints; (4) finite responsive alternatives; (5) compact source/revision provenance. Reuse existing component registry, author overrides, evidence records and version identifiers; derived values are ephemeral. Only introduce new durable entity types when no equivalent exists. Deferred extensions include general soft-objective optimization, repair search, learned preference models, automated extraction and promotion workflows. Evidence and versioning are mandatory from day one, but standalone new evidence or version stores are not.

### 4.4 Formal transfer and editable views

Attribute evaluation distinguishes inherited context from synthesized intrinsic metrics. Typed graph transformations must declare read/write sets, preserve stable identity, and validate edge cardinality and dangling references before commit. Rete-style indexing [21] is a candidate matching optimization, not a required additional engine. Use existing dependency indexing first and measure memory as well as latency.

For a fixed context and explicitly editable projection, model direct manipulation as a partial lens [20]: get(S) returns the editable view; put(S,V) returns an authorized source update or a structured conflict. GetPut: put(S,get(S)) = S (no-op including persistence). PutGet: get(put(S,V)) = V holds for accepted, representable edits V in the feasible set F, modulo documented numerical tolerance; when hard invariants H, grid snapping or shared alignment guides (§6.1) clamp a raw pointer drag, PutGet holds modulo projection onto F and the editor must surface the clamped preview explicitly rather than silently violating round-trip expectations. PutPut is a desirable property for repeated edits of the same scope when defined, not a universal promise across semantic changes. A screenshot is not such a lossless view. If a radius drag could mean instance override, profile scale or rule parameter change, present scoped alternatives and require selection before commit. Do not infer global intent. Preserve unrelated semantic state and test round trips, rejection and undo.

## 5. Mathematical and perceptual rule library

The rule library should preserve formulas, units, applicability, rationale, provenance, evidence tier, conflicts, examples, counterexamples and optional inverse/repair operators. Evidence strength and stylistic usefulness are separate fields.

| Domain | Example formulation | Default authority |
| --- | --- | --- |
| Arithmetic progression | s(n) = s0 + nd; spacing and repeated dimensions | Profile heuristic |
| Geometric progression | s(n) = s0 r^n, r > 0; typography or emphasis levels | Profile heuristic |
| Harmonic progression | s(n) = 1/(a + nd), positive denominator; selected proportion sequences | Opt-in |
| Fibonacci / golden ratio | F(n+2) = F(n+1) + F(n); phi = (1+sqrt(5))/2 | Opt-in; no universal preference bonus |
| Root rectangles / Hambidge | Aspect ratio sqrt(k), with optional diagonal subdivision | Opt-in composition strategy |
| Gestalt grouping | Within-group distance smaller than comparable between-group distance | Contextual soft objective |
| Alignment / rhythm | Sum of normalized deviations from applicable anchors or repetition intervals | Soft objective |
| Hierarchy | Role-dependent salience ordering evaluated against context and clutter | Soft objective |
| Target acquisition | Fitts model: MT = a + b log2(1 + D/W), empirically calibrated | Soft usability objective |
| Color | OKLCH interpolation and gamut-aware conversion, verify realized contrast | Math plus policy constraints |
| Typography | Intrinsic font metrics, modular scale, baseline alignment, reading measure | Mixed: requirements and heuristics |
| Geometry | Superellipse: abs(x/a)^n + abs(y/b)^n = 1 | Parametric style family |
| Motion | m x'' + c x' + k x = 0; damping ratio c/(2 sqrt(km)) | Physics and contextual timing |
| Materials | Parameterized roughness, elevation, reflectance and light response | Profile derivation |
| Negative space / complexity | Domain-specific density targets and local clutter measures | Soft objective |
| Alexander / organic systems | Levels of scale, strong centers, local symmetries, recursive relationships | Experimental strategies |

The formula for a superellipse defines its boundary, not necessarily an exact Euclidean signed-distance function. Validate distance approximations, antialiasing, corner transitions, nonuniform scaling and stroke widths. Do not assert curvature continuity for arbitrary shape joins. Logarithmic, exponential and other mathematical progressions can be registered in the same library when finite domains and appropriate parameter limits are defined.

### 5.1 Accessibility and ergonomics

Use WCAG 2.2 [16] as a reference where applicable, with explicit native-platform mapping. Its normal-text AA contrast threshold is 4.5:1, large text 3:1, and applicable non-text contrast 3:1, subject to criterion-specific conditions and exceptions. Target Size (Minimum) uses 24 CSS pixels with defined exceptions; 44 CSS pixels corresponds to an enhanced criterion, not a universal AA requirement. Logical native units require calibration. The ratio is (Llighter + 0.05)/(Ldarker + 0.05) using relative luminance. Measure the composited colors actually presented, not just nominal tokens.

Reuse [Albers](../DOOFUS_ALBERS.md) for resolved-color measurements rather than writing a competing color checker. Because Albers rejects alpha/transparency and requires opaque resolved `#RGB`/`#RRGGBB` pairs, callers must composite translucent layers onto the resolved backdrop before checking. For non-uniform backdrops—such as gradients, PBR surfaces or procedural materials (§5.2) where no single `(foreground, background)` hex pair exists—hard contrast `H` requires either worst-case (minimum) contrast sampling across the rendered glyph/control bounding box or a mandatory opaque/scrim backing invariant. Extend Albers only after proving missing capabilities. Evaluate keyboard traversal, visible focus, accessible names, action semantics, target ergonomics, font scaling, localization, and reduced motion through actual interaction and accessibility-tree tests. Intentional overlapping layers such as menus and modals require declared stacking, focus and hit-test semantics; a blanket geometric non-overlap rule is too strict. No collection of color ratios alone establishes accessibility compliance.

For continuous pointer paths, the Accot–Zhai steering model [19] estimates movement time as a + b times the integral of ds/W(s), with positive path width W and empirically fitted coefficients. This is an ergonomic objective rather than an aesthetic law. WCAG SC 2.3.3 [24] is Level AAA (introduced in WCAG 2.1), not an AA requirement; Doofus may adopt it as a stricter product policy. Apple's Designing Fluid Interfaces [25] supplies practitioner guidance for interruptible motion, not proof of universal timing thresholds.

### 5.2 Aesthetic diversity and expressive rendering

Profiles may select restrained or ornamental materials, asymmetry, varied curvature, gradients, shadows, PBR, instrument-style indicators, particle effects and future 3D surfaces where supported by shared primitives. Rules must apply to those capabilities rather than creating restricted special-case widget families. Aesthetic objectives must not punish ornamentation merely for increasing visual complexity. Preserve the ability to intentionally break a local heuristic with a reason while maintaining mandatory functional constraints. A novel custom widget must declare its semantics and supported states, not rely on resemblance to an existing control.

## 6. Execution architecture

```mermaid
flowchart TD
    A["Semantic authoring / agents / Component Studio"] <--> U["URNE Semantic Graph (v2 read-only projection -> v3+ read/write IR for new design knowledge)"]
    U -->|"Compile pinned snapshot (Phase 3+)"| B["Dock runtime contracts & compiled grammar IR"]
    C["Authoritative Dock layout, theme, widget & permission contracts"] --> B
    B --> D["Existing dependency evaluation (UDE)"]
    D --> E["Rule resolution & typed derivation"]
    E --> F["Existing compilers & bounded solver adapters"]
    F --> G["Shared renderer & interaction runtime (120 Hz fast path)"]
    G --> H["Existing evidence & validation path"]
    B -->|"Project (v2+)"| U
    H -->|"Project provenance (v2+)"| U
    H --> I["Reviewed repair / preference / research proposal"]
    I --> U
```

The diagram describes a proposal, not the current implementation. Each arrow is an adapter contract or reuse of existing functionality, not an instruction to create a new subsystem. In **Phases 0–2**, URNE v2 receives read-only projections from Dock contracts and validation evidence; in **Phase 3+** (per [ADR_URNE_DESIGN_GRAMMAR_OWNERSHIP.md](../architecture/ADR_URNE_DESIGN_GRAMMAR_OWNERSHIP.md)), validated URNE v3+ grammar and preference snapshots compile into Dock's fast-path runtime without ever putting URNE graph traversal on the 120 Hz render loop. Phase 0 should evaluate reusing and extending Dock's existing `evaluate_local_formula` evaluator and `ude_procedural.rs` dependency graph before introducing any new expression engine.

The fast path computes only affected deterministic derivations and feasible local layout. Compile stable attributes once; retain ephemeral animation and interaction state in memory. Scope constraints to containers where possible. Invalidation follows actual dependency edges, including inherited context and intrinsic child sizes. Treat changed geometry and evidence separately from changes to authoritative definitions.

The slow path performs optional global exploration, expensive diagnostics, candidate ranking, research-derived rule testing and learned preference updates over immutable revision snapshots. Reject stale results. Never block input waiting for a model or unrestricted search. A candidate is not render-authoritative merely because an optimizer finds it attractive.

| Method | Suitable use | Limits |
| --- | --- | --- |
| Existing layout and compiler operations | First implementation and baseline | Audit before expanding |
| Incremental linear constraint solving | Sizing, alignment, bounded continuous edits | Nonlinear/discrete relationships need different handling |
| OR constraints / finite alternatives | Responsive topology changes | Cache and budget; search may exceed interactive latency |
| SMT / CP-SAT / MILP | Offline feasibility, bounded combinatorial layout, diagnostics | Complexity and implementation overhead |
| Nonlinear local optimization | Candidate refinement and perceptual projections | Local minima and numeric precision |
| Pareto exploration / learned ranking | Optional design galleries | Subjectivity, latency, drift and bias |

Do not integrate six solvers merely because research supports them. Start with one existing path and measure the missing problem. Solver output is a revision-bound proposal; verify it independently before use. For responsive branch selection, use explicit thresholds and hysteresis where useful to avoid oscillation.

### 6.1 Scoped shared alignment guides

Container decomposition must not sever relationships crossing siblings. Introduce a typed guide variable at the nearest authorized common ancestor, in a declared coordinate space and axis. Participating children publish feasible intervals and preferred anchors with revision, strength and intrinsic metrics; the ancestor reconciles the guide and sends the resolved value back to local solvers. Translate coordinates explicitly, include scroll/transform context, and reject incompatible required guides. Nested two-pass guide reconciliation across flexbox/grid depths can trigger exponential $O(2^d)$ re-layout blowup and defeat Taffy layout caching; bound fan-out and reconciliation explicitly (e.g., at most one non-recursive ancestor reconciliation pass per frame, or flat sibling-group scope in MVP), detect cycles and report infeasibility. For coupled constraints that cannot be decomposed soundly, solve the smallest affected common-ancestor region or defer refinement, never silently violate requirements. Test numeric columns in sibling form sections, mixer headers, viewport changes and hidden/reinserted participants. These are proposed mechanisms, not verified existing features.

### 6.2 Versioned A2UI adapter contract

Dock already ships a bounded A2UI v1.0 host documented in `doofusdock/docs/A2UI_HOST_INTEGRATION.md` (`export_doofusdock_a2ui_catalog()`, `A2uiIncrementalStreamParser`, RFC 6901 `@path` JSON Pointer bindings, `evaluate_local_formula`, `PermissionManifestEntry` gates, `A2uiSurfaceSnapshot` restore, `--from-a2ui` promotion and `project_a2ui_surfaces_to_urne`), including explicit mismatch notes where UCM widget contracts and `basic_catalog` diverge. Grammar integration should extend that existing host and reconcile those catalog mismatches rather than building a parallel adapter. Pin and negotiate protocol/catalog version; v0.9.1 [22] and v1.0 [23] differ. A surface is scoped to its authorized owner/session; external component IDs map to stable local identities within that surface. `createSurface` selects an allowlisted native catalog and profile, never a remote agent's unrestricted grammar. `updateComponents` validates widget type, references, bindings, roles and structural limits before an atomic semantic mutation. `updateDataModel` updates only authorized scoped data paths, never system rules or permissions; `deleteSurface` disposes the owned surface and transient state. Outbound actions retain native authorization and user interaction checks. For v1.0, `a2ui://` template resources and MCP linkage are optional version-specific ingress; resource identifiers do not grant execution or network privileges. `callRendererFunction` and `agentFunctionResponse` require separate capability, argument, result and correlation validation; they are not unrestricted execution. AG-UI, A2A and MCP are transport/integration choices, not canonical grammar stores. Preserve transport ownership and revision fencing, reject unknown catalog entries and stale/replayed mutations, and keep errors inspectable. Map catalog-declared role and behavior through existing widget contracts; never guess privileged semantics from appearance. Test out-of-order messages, duplicate identities, disallowed bindings, unsupported versions and surface deletion.

## 7. Component insertion and bidirectional authoring

Consider the existing native Workbench title bar fixture described in [DOOFUS_UI_GRAMMAR.md](../DOOFUS_UI_GRAMMAR.md). Track 1 validates agent source diffs on that fixture first; the declarative workflow below illustrates Track 2 (declarative Dock/UCM composition) sharing the same declared rules, theme roles and interaction verification harness. An agent adds a maximize/restore control adjacent to Close. The agent supplies the actual action and state contract, a semantic role, accessible name and relationship to the window-control group. It does not hardcode a new color, padding or radius.

The grammar selects the existing chrome primitive and theme roles, resolves hover/focus/pressed behavior, derives group spacing and checks containment. If a narrower title bar no longer fits, it may compress eligible whitespace or move noncritical content according to declared alternatives; it must preserve window controls and their semantics. A raw color introduced at the call site is a drift finding, while the same literal in an authorized theme definition may be valid. An interaction test, not screenshot resemblance, establishes restore behavior.

A second illustration is an audio mixer with a master fader and peak meter. The control declares its domain range, binding, accessible label, grouping with the meter and priority. The profile derives the fader shape, label hierarchy, material and spacing. An inline arrangement may become a vertical channel strip when the required track length cannot be maintained. Changing the geometry must preserve identity, value, focus policy and binding. Converting it to a rotary control is permissible only if the interaction contract explicitly supports that morphology; visual similarity is insufficient.

Component Studio should support inspection of every derived property, local overrides, reusable variants and profile-level edits. Direct manipulation may either create an instance lock or propose a change to a governing rule. The editor must make the scope explicit, preview dependent changes, preserve undo, and never silently promote a local adjustment into a global rule.

### 7.1 Inverse design and extraction

A screenshot or AI mockup may contain evidence of spacing ladders, proportional systems, color relationships, geometric families, material cues and hierarchical composition. Infer several plausible grammar candidates instead of declaring a unique hidden grammar. Multiple rules can generate the same pixels. Use robust fitting, uncertainty estimates, cross-example validation and an explicit distinction between declared, observed and unknown facts.

Validate a candidate on held-out screens and previously unseen components, not only on its source image. Pixels cannot establish behavior, hidden states, accessibility tree semantics, authorization or application data bindings. Require source contracts or author input for those. The output of extraction is an inspectable, reversible proposal; canonical ownership and review still apply.

## 8. Governed aesthetic intelligence and learning

An aesthetic evaluator should output a vector and explanations, not a universal beauty number. Examples include alignment residual, role salience, grouping separation, typographic consistency, visual density, layout displacement, user task cost and preference likelihood. Normalize metrics within comparable tasks; report uncertainty and disagreement. Blind human judgments remain necessary to establish whether a model's score corresponds to the intended design.

Preference learning may use pairwise choices between feasible candidates, inspired by Sequential Gallery [10]. A global prior, application/brand profile and local user delta must remain distinct. Only explicitly tunable soft parameters can be adjusted, within bounded ranges. Never learn a relaxation of required constraints. Evaluate on held-out layouts and monitor diversity; do not promote a rule merely because the same model that generated it likes it.

A research-driven promotion cycle is: discover a principle; record primary evidence and limits; encode a typed candidate; test deterministic behavior; benchmark against a baseline; review trade-offs; promote a version; monitor regressions and permit rollback. Negative findings are valuable knowledge. Research agents propose rules but cannot silently activate them.

## 9. Security, provenance, persistence and performance

Untrusted agents may request approved catalog components and scoped semantic edits. Grammar execution is a typed, bounded pure expression system, with no arbitrary code, process execution, filesystem access or network side effects—starting from an evaluation of Dock's existing `evaluate_local_formula` (16 allowlisted functions, max depth 16, max 2,048 bytes) as the pure baseline. Validate capabilities separately from grammar syntax. Bound match counts, graph sizes, solver effort, asset sizes, expression depth and shader complexity. Quarantine untrusted rules and approve changes to shared profiles through existing governance.

A provenance trace should answer: why did this value win; which rule, version and inputs contributed; what did an override change; why was a topology infeasible; what evidence supports the result; what would happen under a counterfactual edit? Keep the trace linked to existing task evidence, with scope, revision and explicit statuses. A missing test is not a pass. Rule precedence and evidence confidence are distinct.

Use existing persistence, atomic commits and recovery. Keep temporary layout, animation and exploratory candidates in memory. Persist only meaningful accepted changes and required evidence; coalesce noncritical writes without suppressing required audit records. Avoid full snapshots on every pointer event and redundant copies of source contracts. Measure idle and active logical writes, OS-observed I/O where available, bounded cache growth and repeated no-op behavior.

Performance is a hypothesis, not a property guaranteed by URNE. Index rules by component type, role, relationship and context; warm-start existing layout calculations; stop propagation for equivalent values using appropriate units; cache derived palettes, shapes and text metrics; invalidate on relevant revision/context changes. Do not conflate exact semantic determinism with GPU pixel identity. Use canonical ordering and documented tolerances, especially for floating point and parallel computation.

Suggested initial budgets split infrequent structural mutations from per-frame rendering on a declared reference machine, with no unnecessary idle persistence (proposed targets, not measurements): 4–8 ms for grammar plus local layout on structural/theme edits or topology switches, and <1–2 ms steady-state / animation budget per frame at 120 Hz (where the whole frame is 8.33 ms, leaving headroom for input, app state, text shaping and `wgpu` rendering, with zero grammar re-derivation on untouched frames). Use measured p50/p95/p99 and worst-case behavior rather than averages alone. An expensive solve must fall back to an explicitly safe previously feasible or responsive state, not commit invalid geometry.

### 9.1 Compact provenance and lazy explanations

Retain compact rule ID/version, input revision, authority and resolution receipt references eagerly, with interned identifiers and shared records. Do not allocate an independent expanded explanation tree for every derived attribute on every frame. Reconstruct the detailed dependency DAG on demand from pinned immutable inputs and evaluator version, subject to bounded work and retention. Record nondeterministic decisions, solver outcomes, author edits and external facts that cannot be replayed exactly. If a snapshot or evaluator is unavailable, mark the explanation incomplete rather than fabricate it. Retain required audit evidence durably using existing storage policy, independently of the transient explanation cache. Benchmark allocation rate, memory per node, explanation latency and replay equivalence at 100, 500 and 2,000 nodes.

## 10. Experimental methodology

### 10.1 Hypotheses and baselines

H1: deterministic semantic derivation reduces manual visual corrections versus the current compiler. H2: constrained reflow improves robustness under insertions and viewport changes without breaking interaction. H3: explicit rules plus learned ranking improve human preference over either technique alone while retaining stylistic diversity. H4: incremental execution lowers recomputation cost versus whole-design evaluation. H5: an auditable native representation reduces unresolved design drift and permits reproducible diagnosis.

Use the same pinned renderer, component catalog, tasks and design assets for all experimental arms: (A) current compiler; (B) A plus typed rules; (C) B plus constrained layout; (D) C plus optional learned evaluation; (E) D plus preference learning. Include an AI-only generation control with identical functional requirements and, where feasible, professionally authored references. Report design effort, latency and token usage; don't weaken tests for any arm. Isolate each addition in ablations.

### 10.2 Corpus and perturbations

Build representative applications from the actual shared components: native Workbench, dense IDE, pro audio mixer, analytics dashboard, settings/forms, document/editor and interactive graph/visualization. Include minimalist, industrial, retro and expressive profiles. Hold out unseen controls and styles. Perturb by component insertion/removal, reorder, parent resize, extreme aspect ratio, theme switch, font scaling, long translated labels/RTL, keyboard/touch modality, reduced motion, invalid rule and author-lock conflict.

Store source revision, input graph, profile version, viewport, DPI, OS, fonts, hardware, random seed, solver version, action trace, reference render and evidence. Test with actual Windows native UI where available; headless fixtures establish only their own evidence level.

### 10.3 Measures and proposed gates

| Measure | Method / initial criterion |
| --- | --- |
| Semantic integrity | Stable IDs, bindings, actions, state and accessibility contracts across transforms; zero unauthorized changes |
| Required constraints | Zero known mandatory violations in accepted fixtures; unknown remains unknown |
| Manual effort | Record accepted edits and time to finish; exploratory target 30% fewer corrections vs baseline |
| Visual preference | Randomized blinded pairwise human comparisons with confidence intervals and subgroup analysis |
| Usability | Task completion, time, error rate and recovery; prespecified noninferiority margin |
| Style fidelity | Independent reviewer ratings plus relevant geometric and material measurements |
| Diversity | Within-profile and between-profile differences, novelty and preference jointly; no single embedding score as proof |
| Stability | Local displacement outside affected scope, excluding authorized structural reflow |
| Performance | p50/p95/p99 derivation, layout, frame latency, peak memory and timeout rate |
| Storage | Idle and active writes, no-op behavior, bounded logs and recovery |
| Traceability | Every accepted rule-derived property has a source or trace; explicit missing evidence |
| Security | Reject unauthorized mutations, cyclic rules, invalid units, resource exhaustion and stale proposals |

Preregister hypotheses, exclusions, statistical analysis and minimally meaningful effects. Estimate sample size using pilot variance and a power analysis, not an arbitrary participant count. Randomize presentation order, counterbalance tasks, hide condition labels, and recruit users with varied abilities and design experience. Report effect sizes, uncertainty, multiple comparisons, null results and adverse outcomes. Do not use only LLM judges or only the author's preferences as general evidence.

### 10.4 Concrete falsification tests

- Insert a native title-bar control, verify unchanged unrelated chrome and exercise actual maximize/restore.
- Repeat an identical grammar edit and confirm idempotent output and no redundant authoritative write.
- Lock a value incompatible with mandatory contrast; reject the invalid commit and explain the conflict.
- Introduce a cyclic derivation and reject activation without rendering instability.
- Resize a dense workspace across a topology boundary; preserve selected tab, focus policy, action reachability and stable identity.
- Apply a stale asynchronous design proposal after a newer edit; reject it.
- Extract a candidate grammar from a mockup and render a novel component absent from the source; evaluate fidelity and behavior independently.
- Compare an ornamental profile and a sparse profile; ensure that both can satisfy hard constraints and compete on profile-appropriate soft objectives.
- Disable learned ranking and verify the deterministic grammar continues to function.
- Force timeout, malformed data and resource-limit failure; verify recovery and bounded writes.

## 11. Implementation roadmap and exit criteria

| Phase | Work | Gate |
| --- | --- | --- |
| 0 — audit | Pin Dock and Code revisions (building on the 2026-12-17 audit: Dock `f9ddc49c`, native `50fdc5e0`, `AUD-06`/`13`/`17`/`20`); specify URNE v3+ write-contract schema per [Option B ADR](../architecture/ADR_URNE_DESIGN_GRAMMAR_OWNERSHIP.md), reconcile UCM-vs-`basic_catalog` and evaluate `evaluate_local_formula` reuse | Evidence-linked inventory, signed-off ownership/write ADR; no duplicate owner |
| 1 — minimal contract | Typed semantic role, relationship, scoped derivation, required predicate and URNE v2 read-only provenance projection | Workbench fixture and unit/property tests; existing policy intact |
| 2 — responsive composition | Reuse current layout; add only missing finite alternatives and constraint diagnostics | Native reflow and interaction tests; latency baseline |
| 3 — broader rules | Parameterized typography, color, spacing, geometry, materials, motion and rich content; gated activation of URNE v3+ read/write semantic IR compiled into Dock per Option B ADR | Multi-profile fixtures using shared rendering capabilities; all 5 URNE v3+ write gates passed |
| 4 — authoring | Component Studio inspection, preview, scoped locks and reversible rule edits | Round-trip identity, explicit scope, counterfactual evidence |
| 5 — extraction | Reference design analysis with confidence and approval | Held-out component fidelity and no inferred behavior claims |
| 6 — aesthetic intelligence | Soft objectives, optional rankers, bounded repair | Blinded preference and usability comparison; ablations |
| 7 — learning | Pairwise preference, governed rule promotion and diversity checks | Held-out evaluation, safety invariants, privacy and rollback |

This is research sequencing, not an instruction to interrupt active delivery work or a backlog priority change. First reuse the existing native Workbench fixture and establish a second consumer as the existing contract recommends. Full source audit is a prerequisite to freezing an URNE schema or choosing new solver dependencies.

## 12. Threats to validity and limitations

An attractive screenshot is not a usable application. Some design concepts resist formalization; semantic roles may be ambiguous; optimization can reward metric loopholes; context-dependent rules can conflict; inverse grammar inference is underdetermined. Rule complexity can introduce performance and maintainability debt. Learned ranking can reproduce biased preferences and flatten expressive variation. Data collected from a single application, designer, device or visual culture cannot establish universal preference. Accessibility needs may conflict with visual intent, requiring an explicit alternative rather than an exception to a hard requirement.

The architectural integration may not be novel in every aspect. The proposed combination of native semantic representation, recursive rule execution, shared parametric rendering and evidence-governed learning requires a broader novelty search and original implementation evidence before any priority or patent claim. This paper does not claim that URNE currently implements these features or that it is automatically faster than alternative data representations.

The existing project documents were inspected, not every source file, build or runtime. The literature review verified selected source records and standards; it did not reproduce studies or exhaustively inspect every full paper. More complete bibliography, precise experimental statistics and peer review are necessary for formal academic submission.

## 13. Conclusion

Design grammar should be an executable, inspectable representation of relationships and intent rather than a static collection of styles. The Doofus ecosystem provides an opportunity to unify that representation with an existing semantic graph, dependency evaluation, shared compilers and evidence architecture. Preserve authoritative ownership, stable interaction identity and mandatory constraints while permitting numerous aesthetic languages and experimentation.

The proposal succeeds only if real users and measurable evidence show that it reduces design effort, improves coherence and adaptability, and preserves usability, performance and creative diversity. Make poor design difficult, good design automatic and exceptional design easy—without making exceptional design impossible through rigid rules.

## References

Clickable primary-source records, author pages and specifications (selected literature; accessed 2026-12-18).

1. G. Stiny and J. Gips, “Shape Grammars and the Generative Specification of Painting and Sculpture,” Information Processing 71, published 1972. [MIT historical context](https://architecture.mit.edu/index.php/news/shape-computation-fifty-years-1972-2022).
2. D. E. Knuth, “Semantics of Context-Free Languages,” Mathematical Systems Theory, 1968. [Paper](https://www.ccs.neu.edu/home/chadwick/files/knuth.pdf).
3. S. S. Chok and K. Marriott, “Automatic Construction of User Interfaces from Constraint Multiset Grammars,” IEEE Visual Languages, 1995. [Institutional record](https://research.monash.edu/en/publications/automatic-construction-of-user-interfaces-from-constraint-multise/).
4. K. Z. Gajos, D. S. Weld and J. O. Wobbrock, “Automatically Generating Personalized User Interfaces with Supple,” Artificial Intelligence 174, 910–950, 2010. [Author publication page](https://www.iis.seas.harvard.edu/papers/2010/gajos10automatically.shtml). See also [CHI 2008 motor-ability study](https://www.eecs.harvard.edu/~kgajos/papers/2008/gajos08improving.shtml).
5. G. J. Badros, A. Borning and P. J. Stuckey, “The Cassowary Linear Arithmetic Constraint Solving Algorithm,” ACM TOCHI, 2001. [Project and publications](https://constraints.cs.washington.edu/cassowary/).
6. P. O'Donovan, A. Agarwala and A. Hertzmann, “DesignScape: Design with Interactive Layout Suggestions,” CHI, 2015. [Author demonstration](https://www.youtube.com/watch?v=jtr99y1pAl8). Full study statistics not reverified here.
7. Y. Jiang, R. Du, C. Lutteroth and W. Stuerzlinger, “ORC Layout: Adaptive GUI Layout with OR-Constraints,” CHI, 2019. [Preprint](https://arxiv.org/abs/1912.07827).
8. Y. Jiang et al., “ORCSolver: An Efficient Solver for Adaptive GUI Layout with OR-Constraints,” CHI, 2020. [Project](https://yuejiang-nj.github.io/Publications/2020CHI_ORCSolver/project_page/main.html); [research code](https://github.com/YueJiang-nj/ORCSolver-CHI2020).
9. K. Reinecke and K. Z. Gajos, “Quantifying Visual Preferences Around the World,” CHI, 2014. [Author publication page](https://eecs.harvard.edu/~kgajos/papers/2014/reinecke14visual.shtml).
10. Y. Koyama, I. Sato and M. Goto, “Sequential Gallery for Interactive Visual Design Optimization,” 2020. [Preprint](https://arxiv.org/abs/2005.04107).
11. Y. Lu, Z. Tong, Q. Zhao, C. Zhang and T. J.-J. Li, “UI Layout Generation with LLMs Guided by UI Grammar,” 2023. [Preprint](https://arxiv.org/abs/2310.15455).
12. J. Wu, Y.-H. Peng, A. X. Y. Li, A. Swearngin, J. P. Bigham and J. Nichols, “UIClip: A Data-driven Model for Assessing User Interface Design,” UIST, 2024. [Research project](https://uimodeling.github.io/uiclip/); [preprint](https://arxiv.org/abs/2404.12500).
13. I.-C. Shen, A. Shamir and T. Igarashi, “LayoutRectifier: An Optimization-based Post-processing for Graphic Design Layout Generation,” Computer Graphics Forum, 2025. [DOI](https://doi.org/10.1111/cgf.70273).
14. Design Tokens Community Group, “Design Tokens Format Module 2025.10,” Final Community Group Report, 2025-10-28; not a W3C Recommendation. [Specification](https://www.w3.org/community/reports/design-tokens/CG-FINAL-format-20251028/).
15. A2UI, [Catalogs](https://a2ui.org/concepts/catalogs/), referenced in the existing project grammar contract.
16. W3C, [Web Content Accessibility Guidelines (WCAG) 2.2](https://www.w3.org/TR/WCAG22/).
17. A. Swearngin et al., “Scout: Rapid Exploration of Interface Layout Alternatives through High-Level Design Constraints,” CHI 2020. [Author preprint](https://arxiv.org/abs/2001.05424); [conference record](https://programs.sigchi.org/chi/2020/program/content/31918); [author dissertation](https://3dvar.com/Swearngin2020Expanding.pdf).
18. N. Dayama, K. Todi, T. Saarelainen and A. Oulasvirta, “GRIDS: Interactive Layout Design with Integer Programming,” CHI 2020. [Author preprint](https://arxiv.org/abs/2001.02921); [project](https://userinterfaces.aalto.fi/grids/).
19. J. Accot and S. Zhai, “Beyond Fitts' Law: Models for Trajectory-Based HCI Tasks,” CHI 1997, pp. 295–302. [DOI](https://doi.org/10.1145/258549.258760).
20. J. N. Foster et al., “Combinators for Bidirectional Tree Transformations: A Linguistic Approach to the View-Update Problem,” ACM TOPLAS, 2007. [DOI](https://doi.org/10.1145/1232420.1232424).
21. C. L. Forgy, “Rete: A Fast Algorithm for the Many Pattern/Many Object Pattern Match Problem,” Artificial Intelligence, 1982. [DOI](https://doi.org/10.1016/0004-3702(82)90020-0).
22. A2UI, [v0.9.1 protocol specification](https://github.com/a2ui-project/a2ui/blob/main/specification/v0_9_1/docs/a2ui_protocol.md).
23. A2UI, [v1.0 protocol specification](https://a2ui.org/specification/v1.0-a2ui/).
24. W3C, [Understanding SC 2.3.3: Animation from Interactions](https://www.w3.org/WAI/WCAG22/Understanding/animation-from-interactions).
25. Apple, [Designing Fluid Interfaces](https://developer.apple.com/videos/play/wwdc2018/803/), WWDC 2018.
26. K. Z. Gajos and D. S. Weld, “Preference Elicitation for Interface Optimization” (ARNAULD), UIST 2005. [DOI](https://doi.org/10.1145/1095034.1095063); [Gajos dissertation](https://www.eecs.harvard.edu/~kgajos/papers/2008/kgajos-dissertation.pdf).

## Appendix A — repository audit checklist and handoff

- [x] Pin native Code (`50fdc5e04672`) and upstream Dock (`f9ddc49c9d0336cc26d10b35a917e8f82a32c7da`) in [SUBSYSTEMS_DOCK.md](architecture-audit-2026-12-17/SUBSYSTEMS_DOCK.md) and [BENCHMARK_FOLLOWUP.md](architecture-audit-2026-12-17/BENCHMARK_FOLLOWUP.md), and review Dock's `URNE_INTEGRATION.md` and `A2UI_HOST_INTEGRATION.md`.
- [x] Draft Option B ownership and compilation boundary in [ADR_URNE_DESIGN_GRAMMAR_OWNERSHIP.md](../architecture/ADR_URNE_DESIGN_GRAMMAR_OWNERSHIP.md) (URNE v2 read-only projection in Phases 0–2; gated URNE v3+ read/write semantic IR for new design knowledge compiled to Dock in Phase 3+).
- [ ] Complete URNE v3+ write-contract schema specification and pass author sign-off against the Option B ADR gates without duplicating existing Dock/Code owners.
- [ ] Audit `ude_procedural.rs` and `evaluate_local_formula` for grammar-rule cycle detection, bounded expression reuse, cache/invalidation semantics and numerical equivalence (`AUD-06` baseline recorded).
- [ ] Reconcile UCM-vs-`basic_catalog` mismatches noted in `A2UI_HOST_INTEGRATION.md` and map each existing widget, theme/app compiler, SDF/material/animation and Taffy/`inverse_layout.rs` entry point (`AUD-17` baseline recorded) to the proposed contract.
- [x] Locate existing Albers (`DOOFUS_ALBERS.md`), prompt compiler (`AUD-20`), task evidence and provenance capabilities; extend with translucent/gradient backdrop contrast sampling and Track 1 Workbench fixture wiring.
- [ ] Confirm authoritative owners and write-gate sign-off; implement the Track 1 Workbench end-to-end fixture before freezing a cross-renderer schema.
- [ ] Verify full texts for remaining open literature candidates (Aesthetics++, Learning Layouts, LayoutFormer++, LACE, LayoutRectifier), collect exact study designs and effect sizes and perform a broader novelty review.
- [ ] Record grammar-specific baseline measurements and experimental protocol; do not claim implementation success without runtime evidence.

**Current work status:** v0.4 architecture draft and Option B ownership ADR ([ADR_URNE_DESIGN_GRAMMAR_OWNERSHIP.md](../architecture/ADR_URNE_DESIGN_GRAMMAR_OWNERSHIP.md)) drafted and reconciled with the 2026-12-17 repository audit (`SUBSYSTEMS_DOCK.md`, `BENCHMARK_FOLLOWUP.md`), Dock's `URNE_INTEGRATION.md` / `A2UI_HOST_INTEGRATION.md` and `DOOFUS_UI_GRAMMAR.md`; URNE v3+ write-contract schema, implementation and validation pending. This paper is the research handoff, not a completed development workstream. No application source, runtime behavior or active backlog priority is modified by its publication.
