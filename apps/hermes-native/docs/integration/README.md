# DoofusDock integration policy

Hermes and DoofusDock are maintained as coordinated projects, while each published Hermes build continues to consume an explicit immutable DoofusDock revision.

## Automated cycle

- `.github/workflows/doofusdock-integration.yml` runs daily, on every push to `main`, on `v*` release tags, and by manual dispatch. It checks the private upstream repository with the read-only `DOOFUSDOCK_READ_KEY` secret.
- The same read-only deploy key is loaded into an SSH agent for update-candidate validation. On Windows, Cargo is configured to invoke Git CLI and only the DoofusDock HTTPS dependency URL is rewritten to its SSH URL; the key is not written into Cargo config or logs.
- The initial report in `doofusdock-update-review.json` compares the current consumed pin with the candidate upstream revision and retains changed paths, public declarations, and categorized framework capability areas. `doofusdock-framework-diff.json` records UCM and public-interface changes. `doofusdock-urne-diff.json` compares deterministic URNE node and edge identities and content against the pinned baseline.
- The sync tool checks every Cargo pin and lockfile, compares all vendored source files, and prepares a three-way refresh while preserving declared Hermes overlays. Any unexplained file drift fails closed.
- Candidate preparation is its own phase: `--prepare-update` reports success once manifests and vendored sources are prepared. The candidate lockfiles intentionally remain at the old revision until the following lockfile-refresh phase; the later pin/vendor audit validates the completed candidate.
- The framework capability manifest is generated inside the isolated upstream checkout, checked for the exact candidate revision, then atomically copied into the Hermes candidate; the upstream tool rejects output paths outside its own checkout.
- The workflow diffs UCM manifests and URNE projections before refreshing. It regenerates `framework-capability-manifest.json` from the exact candidate revision before running locked Hermes, rev1, DoofusDock, and UCM checks. The URNE baseline changes only in the isolated run after every validation gate passes. This keeps the generated UCM projection aligned with the vendored source.
- Main-branch runs can commit a validated isolated candidate directly to `main` using the GitHub Actions token and a normal fast-forward push. Release-tag runs check out and validate the tagged Hermes source, run locked formatting/Clippy/workspace/vendor contracts even when there is no framework update, and cannot promote to `main`. No run force-pushes; branch protection or a racing main update causes a visible failure and preserves the prior main revision. The validation receipt is explicitly pre-promotion: its `hermes_base_revision` identifies the workflow checkout, while `upstream_revision`, step outcomes, and the workflow run identify the tested candidate. The GitHub Actions job result and a fresh `main` ref check are the promotion evidence.

## Current candidate reviewed 2026-11-30

- Previous consumed revision: `197d1ffdcc18b8667aafbf64718fdc1b94276253`.
- Candidate upstream `main`: `7db517938841b55216a5f4fab669d21667cf7c48`.
- Relevant additions: bounded incremental A2UI stream parsing and `render.theme.animated_slot_reuse`. Hermes directly reuses the upstream parser for newline-complete events while keeping fence ownership, the transcript size cap and the read-only adapter boundary. Focused parser tests pass 11/11; live Gateway and packaged acceptance remain open. Direct interactive-surface action dispatch remains deferred.
- Candidate validation passed 865 Hermes tests: 845 native library, 17 automation protocol, and 3 launcher tests. Status-tab tests passed 2/2, A2UI parser tests 11/11, and DoofusDock sync/URNE tests 14/14. The refreshed isolated receipt is `doofusdock-validation-20261130-r2.json`; the earlier receipt is preserved as historical evidence.
- Hosted no-update audit run `46377848744` completed successfully on commit `bdfbfede9f44c032ee7582cfa640631446db65d3`: private-source access, pin/vendor audit, UCM/public-interface diff, URNE diff, sync tests, receipt, and artifact passed. The run skipped refresh, Clippy, full workspace/vendor tests, and promotion because the consumed and available revisions matched. Its exact receipt is `doofusdock-validation-20261130-actions-46377848744.json`; full local candidate validation remains in the r2 receipt.
- The source-delta review also includes unrelated compiler/demo/GPU work. Those features do not become Hermes runtime commitments merely because their framework source is available.

## Session-start and safe-checkpoint audit

At the start of each Hermes Native work session, run this no-clone, no-mutation pin check:

```powershell
python apps/hermes-native/tools/doofusdock_sync.py --check-remote
```

Exit 0 means manifest pins, lockfiles, vendor source metadata, and the current upstream revision agree. Exit 2 means an upstream revision or pin mismatch needs a full source audit; it does not change the active worktree. Fetch the exact upstream ref into a read-only temporary checkout and run `doofusdock_sync.py --upstream-repo <path> --upstream-ref main --output apps/hermes-native/docs/integration/doofusdock-update-review.json`, then use the isolated CI candidate path. Exit 1 means the check failed and the error must be resolved before claiming the pin is current. Every push to `main` is a safe-checkpoint audit; pushing a `v*` release tag runs locked release validation. Run `--prepare-update` only in a disposable candidate worktree. No machine-local session hook is installed. Do not change the Hermes pin until candidate validation gates pass.

## Cadence, limits, and rollback

The scheduled cadence is daily, with additional main-push, release-tag, and manual dispatch checks; no unattended local process is installed. Hosted run `46377848744` verified that the private upstream read key was available to the workflow and that the no-update audit completed. Because the pin was current, it did not exercise update-specific build/test/promotion. The first main-push run `46449991202` passed the current-pin, UCM/public-API, URNE, and sync-test steps; update-specific Rust/build/contract steps were correctly skipped because no upstream revision changed. Release-tag behavior still needs its first hosted receipt. A future update still requires its own hosted candidate receipt and successful promotion evidence; branch protection or a racing main update can reject the push safely.

Rollback is a follow-up commit on `main` that restores the previous known-good revision pin. Preserve Hermes overlay changes and all operator profile/session data. Do not claim runtime compatibility for providers, sessions, plugins, MCP, or themes from compilation alone; these require the corresponding Hermes acceptance scenario.

The A2UI runtime, permission-checked interaction dispatch, application promotion, and direct use of new framework stream APIs remain capability-map items until separately implemented and behavior-tested in Hermes.
The Hermes Native Capabilities → DoofusDock tab displays the committed status and capability crosswalk, the source/revision of the last committed validation receipt, and exact validation-step outcomes. It intentionally labels those values as repository snapshots. A Hermes-owned URNE integration graph and authenticated Debug Bridge endpoint remain deferred.

The 2026-11-30 status snapshot was regenerated from the immutable `7db517938841b55216a5f4fab669d21667cf7c48` source and now includes all 14 entries from the capability crosswalk. The UI lists both partial and deferred Hermes runtime capabilities. The hosted run above remains a no-update audit; the separate `doofusdock-validation-20261130-r2.json` receipt is the evidence for the full local candidate validation.

The current `31caf02` Windows package passed headless navigation of 11 routes/tabs and package-backed restoration of a completed 9-message session both before and after a cold restart of its disposable Gateway. Receipts are under `apps/hermes-native/artifacts/agent-ui/portable-package-ui-smoke-31caf024-2026-11-30T09-51-04-139Z.json` and `portable-cold-gateway-resume-before_gateway_restart-2026-11-30T09-53-28-038Z.json` / `portable-cold-gateway-resume-after_gateway_restart-2026-11-30T09-55-35-209Z.json`. These checks do not establish a visible-display launch or a provider-backed tool turn through the package.

## Supplemental integration brief review — 2026-12-01

The repository brief's controlled synchronization cycle is already implemented by this workflow, `tools/doofusdock_sync.py`, and the Hermes session startup instructions. The live no-clone check at review time returned exit 0: upstream `main`, all three Cargo manifests, both Git-based lockfiles, all vendored source metadata, and the vendored file contents matched DoofusDock revision `7db517938841b55216a5f4fab669d21667cf7c48`. No framework pin change was warranted.

The scheduled, main-push, release-tag, and manual workflow checks the private upstream repository; compares public/UCM interfaces and URNE projections; prepares an isolated vendor candidate only when a new revision exists; then gates promotion on locked build, format, Clippy, Hermes and framework checks. Promotion uses a normal fast-forward push. Existing checkout documentation requires a no-mutation pin check at session startup. There is no desktop-local hook, and the current hosted evidence covers a no-update audit, not a future update promotion or the first release-tag run.

The current pin already includes the bounded A2UI stream parser and animated material-slot reuse. Hermes consumes the parser for safe incremental JSONL parsing. The existing 14-capability crosswalk and status tab correctly leave generative component catalog use, interactive action dispatch, persisted interactive surfaces, application promotion, Hermes-owned URNE, and authenticated Debug Bridge exposure partial or deferred. These are real runtime gaps from the brief; the framework sync workflow does not imply they are complete. They remain subordinate to the active first-usable agent workflow milestone until that release gate is met.

This review found no upstream source delta or newly missing framework-owned bug to file upstream. Continue using immutable candidate SHAs and require a hosted update-specific receipt before claiming a future framework refresh succeeded.

Latest hosted confirmation: after the supplemental audit, main-push run `46551700446` passed the no-update audit at Hermes `57354f8` / DoofusDock `7db5179`. After updating the workflow actions to Node 24 releases, run `46553011618` also passed on Hermes `a7c0473`; the Node 20 deprecation annotation is absent. Both are no-update checks, not update-candidate promotion evidence.

Latest hosted confirmation: main-push run `46596728807` succeeded on Hermes `632c7fd` with DoofusDock `7db5179`. It completed the private-source checkout, immutable-pin/vendor comparison, UCM/public-interface and URNE comparisons, sync tests, receipt, and artifact upload. Refresh, lockfile regeneration, full Hermes build/tests, Clippy, vendored contracts, and promotion were correctly skipped because no upstream update was available. This confirms the no-update path only.

## Current validated pin — 2026-12-01

The upstream audit found DoofusDock `6d37c514e59ed1ade7776dd5157db24f0ed6751f` ahead of the prior `7db5179` pin. After fixing three isolated-candidate workflow phase/auth/manifest issues and one stale hard-coded revision assertion, hosted run `46705839673` passed the full candidate checks and promoted the tested pin by fast-forward to Hermes `main` commit `42a3ac892d909dbfdb51018bc3fd68d80b745b92`. The local root/native/rev1 manifests, both Git lockfiles, all vendored metadata, and vendored source bytes match `6d37c514`. A follow-up session-start check now reports upstream `89f245932ca608c41f2897375d33cd4b93678879` as available; its full crosswalk and candidate validation are pending, and the consumed pin remains `6d37c514` until promotion gates pass.

The exact main commit produced portable package `HermesNative-Package-Acceptance-42a3ac89-mcp-lifecycle-20261201`. Its headless native UI acceptance passed local stdio MCP add, Gateway tool registration, explicit connection test, confirmed removal, package/Gateway restart, and empty-state restoration. The package receipt includes payload hashes and five distinct screenshots. HTTP, OAuth, remote-auth, and provider-backed MCP paths remain unverified.

The supplemental brief's controlled synchronization loop is now exercised by a successful update promotion, not only a no-update audit. Each later refresh still requires a new immutable candidate and its own passing hosted receipt. A2UI adoption beyond validated inline rendering remains a separate runtime backlog: interactive event authorization, persistent surfaces, Dock detachment, URNE/Debug Bridge inspection and application promotion are not implied by a framework refresh.

## Latest candidate audit — b47e697 (2026-12-01)

Current DoofusDock `main` is `b47e697134771f259b058be9c2c0a471e122b4ce`, replacing the prior observed `89f2459` tip. Read-only audit report: `doofusdock-audit-b47e697-2026-12-01.json`. It records 24 changed paths and 35 added public declarations across UCM, A2UI, widget contracts, visualization, URNE/debug, persistence and rendering. In particular, the candidate adds canonical widget schemas and A2UI projection/compatibility diagnostics, plus Cartesian visualization APIs. Hermes has not adopted those candidate sources. Consumed DoofusDock remains `6d37c514` until the hosted update workflow completes every compile, lockfile, Hermes test, vendored contract, URNE and promotion gate against its exact candidate. The current-source crosswalk establishes scope; it does not establish integration success.

## Latest exact candidate source audit — e6650f2 (2026-12-01)

A read-only checkout reviewed DoofusDock candidate e6650f257e83bcf9977b136d279bdc61a53d850b against consumed Hermes pin 25b5ecf3f6948199d79d75b9485c1f1894880505. The deterministic source report is apps/hermes-native/docs/integration/doofusdock-update-review.json. It records 15 changed paths and one added public API, ScreenshotNode::canonical_widget_capability_id, spanning canonical UCM semantics, screenshot controls, A2UI promotion, theme compilation, visualization, and framework evidence. The report contains 14 capability rows and lists no URNE or Debug Bridge source changes.

The initial shallow fetch lacked a merge base; fetching the exact consumed revision and deepening the candidate history resolved that prerequisite, after which the full source crosswalk passed. This report does not promote or modify the Hermes pin/vendor. Main-push hosted candidate validation must still pass source/API and UCM comparison, URNE diff, lockfiles, build, formatting, Clippy, Hermes tests, framework contracts, receipt publication, and normal fast-forward before adoption.

## Promoted pin and current packaged MCP acceptance — 2026-12-02

Main-push integration run `46768926559` passed candidate validation and promoted DoofusDock `766febcf4ab1f249eba76a348b97c27f13a95371` to Hermes main `9856a5eabd6f79f3380e86c770551ea854d49572`. Its committed pre-promotion receipt is `doofusdock-validation.json`; audit, refresh, lockfiles, sync tests, format, Clippy, Hermes tests, pin audit, framework contracts, UCM/public API diff, URNE diff and baseline update all passed. The isolated packaged stdio MCP lifecycle then passed from that exact main SHA; see `apps/hermes-native/artifacts/agent-ui/portable-mcp-lifecycle-9856a5ea-2026-12-02T00-05-06-644Z.json`.

A follow-up remote check found newer DoofusDock `820b0b92ac9787160e4eb62e3ec2a7e0c5f49754`. Its read-only source crosswalk is now the current `doofusdock-update-review.json`: 13 changed paths, two added public declarations (`WidgetPropertySpec::validate_value` and `ScreenshotNode::canonical_widget_properties`), 14 capability rows, and no URNE/Debug Bridge source changes. This latest candidate is not yet consumed; full hosted validation and promotion remain required.

## Newer upstream observation and audit — 43d448c (2026-12-02)

Another upstream commit appeared after the 820b0b9 review. A fresh read-only checkout audited exact tip `43d448ceea90ca5fd12a42ed768b4ee8d3034d78` against the currently consumed `766febcf4ab1f249eba76a348b97c27f13a95371`. The deterministic report at `doofusdock-update-review.json` lists 19 changed paths, seven added public declarations, 14 capability rows, and no URNE/Debug Bridge changes. New interfaces include `WidgetPropertySpec::validate_value`, widget extension declaration/register/snapshot/validation APIs, and `ScreenshotNode::canonical_widget_properties`. This candidate remains unpromoted pending the hosted integration workflow; the prior 766febc package acceptance remains valid evidence for that exact pin only.

## Latest read-only source review — 7a4f5ea (2026-12-02)

Exact candidate `7a4f5ea67d8299aa52204e2b5a9fbdf50589b269` was crosswalked against the consumed `43d448ceea90ca5fd12a42ed768b4ee8d3034d78` in an isolated read-only checkout. The report records nine changed paths, two added public declarations (`merge_canonical_widget_library` and `CapabilityLibrary::validate_widget_bindings`), 14 capability rows, and no URNE/Debug Bridge changes. This does not change Cargo pins or vendored code. Hosted candidate gates and promotion are still required.

## Latest exact-source audit — 9e0c1ef (2026-12-02)

The newest upstream main candidate `9e0c1ef5a4af76e26ac51714e721ae2a630f6b3a` was fetched and crosswalked against consumed pin `43d448ceea90ca5fd12a42ed768b4ee8d3034d78`. The report contains 12 changed paths, 4 added public declarations, 14 capability rows, no URNE/Debug Bridge paths. New public surfaces cover canonical widget library merging, UCM widget-binding validation, and canonical widget theme-contract discovery. This audit does not update Hermes dependencies. Hosted exact-candidate validation and normal fast-forward promotion are still required.

Fresh Windows package from Hermes `78be8fc` / DoofusDock `43d448c` passed the headless stdio MCP lifecycle; see `apps/hermes-native/artifacts/agent-ui/portable-mcp-lifecycle-78be8fc3-2026-12-02T02-14-04-719Z.json`. The five state-specific captures have distinct hashes. This remains scoped to local synthetic stdio, not OAuth, remote authentication, or model-backed use.

## Exact-pin package evidence and latest candidate 65d08bd (2026-12-02)

Fresh Windows package from Hermes `743b40c` / DoofusDock `9e0c1ef` passed headless MCP cold inventory, stdio Add, tool discovery, explicit Test, confirmed Remove, clean Gateway stops and restart-empty. Five distinct stage captures and receipt: `apps/hermes-native/artifacts/agent-ui/portable-mcp-lifecycle-743b40c5-2026-12-02T03-26-55-481Z.json`.

The latest read-only DoofusDock candidate is `65d08bd2ccacad68d8473e78f32e37f524809e5f`. Against consumed `9e0c1ef`, the report records 8 changed paths, zero added public declarations, 14 capability rows, no URNE/Debug Bridge changes. No public API additions; hosted gates remain necessary before adoption.

## Latest exact-source audit — 03855f5 (2026-12-02)

The read-only crosswalk now reviews exact DoofusDock candidate `03855f553025d4a0828c117f561caec6cabb9f3b` against consumed `9e0c1ef5a4af76e26ac51714e721ae2a630f6b3a`. The report lists 13 changed paths, no added public declarations, 14 capability rows, no URNE/Debug Bridge source changes. Candidate changes include canonical UCM-backed A2UI projection and playlist widget schema/identity with contract tests, plus demo and docs changes. No Hermes dependency pin or vendored source was changed during audit; hosted gates are required for adoption.

## Latest exact-source crosswalk — d49db91 (2026-12-02)

The current source report audits `d49db91d6ee1728224f052ba56adecaa9e5bfae3` against consumed `9e0c1ef5a4af76e26ac51714e721ae2a630f6b3a` and records 13 changed paths, no added public declarations, 14 capability rows, no URNE/Debug Bridge paths. It covers canonical UCM-backed A2UI catalog projection and playlist identity/schema changes, contract tests, and showcase/docs work. No pin or vendored files were changed by this read-only review. Hosted gates remain required.


## Latest DoofusDock source review — 62a9ea1 (2026-12-02)

The exact upstream main revision `62a9ea1e4d1182273a2470cddd139fc6bc39c2d8` was reviewed against Hermes main `a020e9e9`'s consumed DoofusDock pin `498d8039`. The deterministic report is `apps/hermes-native/docs/integration/doofusdock-source-review-62a9.json`: 21 changed paths, 33 added public declarations, 14 capability rows, no URNE or Debug Bridge paths, and no current vendor mismatches. The candidate adds typed data-flow contracts and numeric/unit adapters, expands UCM discovery, and adds catalog-aware A2UI rendering. This is source review only; the pin remains unchanged until the hosted audit, lockfile, format, Clippy, Hermes, vendored-framework and URNE gates pass.


## Exact-source audit — 2b75228 (2026-12-02)

Read-only audit against consumed DoofusDock c3e2067. Report apps/hermes-native/docs/integration/doofusdock-source-review-2b752.json records 27 changed paths, six added and one removed public declaration, 14 capability rows, and no URNE or Debug Bridge source paths. No Hermes pin or vendored source changed. Hosted validation and promotion are still required.


## Promoted current pin — 54ce0bf (2026-12-02)

Hosted run 46984513258 passed the exact source/API and URNE audits, lock refresh, sync tests, formatting, Clippy, full Hermes acceptance, and vendored framework contracts. It promoted DoofusDock 54ce0bf993ae48029ffb95c093df69be1e6e293a to Hermes main df128b5f. The post-promotion remote check reports update_available=false with all manifests, lockfiles and vendor metadata matching the current upstream. Both the skill-completion insertion and long-transcript approval viewport rendered regressions pass on this promoted pin.


## Exact-source Markdown candidate audit — feddc7a1 (2026-12-03)

Hermes consumed DoofusDock `cc98db0` when candidate `feddc7a1b124183c17bb0049211e5d06e9254eba` was audited. The deterministic report is `doofusdock-source-review-feddc7.json`: 23 changed paths, 48 added public declarations, no removed declarations, no URNE or Debug Bridge source changes, and no current vendor mismatches. The candidate adds the semantic content document/extension model, an opt-in `markdown-rushdown` feature pinned to Rushdown 0.19.0, and a bounded egui semantic-content renderer.

The adapter currently accepts a limited Markdown subset up to 65,536 bytes, is not streaming, and is not wired to A2UI `MarkdownView`. The renderer is bounded to 262,144 bytes/512 nodes and lacks transcript virtualization. DoofusDock's own qualification says parser selection and incremental latency/reconciliation remain open; no Hermes speedup is established. This audit makes no pin change. The next Hermes main push will trigger the existing hosted integration workflow against current DoofusDock main; only its passing gates can promote the pin.


## Current DoofusDock candidate — 472971c (2026-12-03)

The latest remote DoofusDock main at audit time is `472971c162569b5e4cdba0b82d13b5e2402fb7e5`; exact report `doofusdock-source-review-472971c.json` records 23 changed paths and 48 added public declarations, with no vendor mismatch or URNE/Debug Bridge changes against consumed `cc98db0`. Compared with `feddc7a1`, this tip adds only framework changelog/publication documentation; the Markdown parser/model/renderer code is unchanged. It remains a candidate, not an adopted Hermes dependency. The optional Rushdown parser and static renderer are subset-limited and do not provide transcript virtualization or measured incremental speedup. The next Hermes main push will run hosted integration against current DoofusDock main.


## Current DoofusDock Markdown candidate — 416662dd (2026-12-03)

The current exact candidate is `416662dd5786d68a5926dc9da1a371e0799c3bfe`. Report `doofusdock-source-review-416662d.json` compares it to Hermes pin `cc98db0` and records 24 changed paths, 49 added public declarations, no removals, no URNE/Debug Bridge changes and no vendor mismatches. Relative to `472971c1`, the new code increment adds schema-v2 Emphasis/Strong semantic nodes, maps Rushdown inline formatting into those nodes, renders italic/strong styles, and adds parser/renderer contracts.

The Rushdown adapter remains optional and parser-at-once, with a bounded Markdown subset; GFM tables, quotes, nested lists, images, streaming reconciliation, edit-stable identities, A2UI MarkdownView integration, selection/copy and transcript virtualization are still open. The candidate does not establish lower frame or scroll latency. Hermes remains on `cc98db0` pending the hosted compatibility/promotion gates; only then should its parser/renderer be considered for a separate Hermes integration slice.


## Current DoofusDock main and Markdown cache candidate — c2d187f (2026-12-03)

The exact current DoofusDock `main` revision `c2d187f78351ac37317ca495a71c8b258040440a` was audited against Hermes' consumed pin `cc98db0d48ecfcc0c6bf86ba0ed9cf502254d197`. Report `doofusdock-source-review-c2d187f.json` records 33 changed paths and 73 added public declarations, no removals, no URNE/Debug Bridge paths and no vendor mismatches. Its Markdown parser and cached A2UI MarkdownView are unchanged from `3fce866`; the intervening changes refine nested semantic extension schemas and documentation.

The candidate's own release microbenchmark was run on the unchanged Markdown code at `3fce866` on Windows x64 with Rust 1.99.1 in release mode, against a 2,548-byte representative document over 50 warmups and 500 samples. Cached MarkdownView reported p50/p95 344.60/409.60 μs; parse-and-render each frame reported 562.40/711.60 μs. This is a single headless framework microbenchmark. It does not measure Hermes transcript frames, scrolling, CPU/memory, or Windows event-loop latency. Its stream API reparses the full accumulated prefix on every update, so it is not incremental parsing. Hermes remains on `cc98db0` until the hosted integration gates pass; after promotion, a separate transcript adapter must verify existing Markdown coverage, safe link/file actions, streaming behavior and accessible text before adoption.

The first hosted promotion attempt for Hermes commit `0179dc0` passed source and URNE audits but failed the isolated prepare step because the line-based manifest merge could not combine an upstream optional dependency with Hermes' resolved standalone vendor dependencies. `doofusdock_sync.py` now merges changed Cargo TOML keys semantically while preserving resolved vendor dependency values and fails closed on same-key conflicts. Its 12 local sync tests pass; an isolated refresh from `cc98db0` to `c2d187f` now prepares successfully. The refreshed workspace `cargo check` and feature-enabled DoofusDock core and renderer tests also pass in that isolated checkout. The hosted promotion workflow now runs both `markdown-rushdown` feature suites explicitly.


## DoofusDock semantic Markdown candidate — f654606 (2026-12-03)

The exact DoofusDock `main` tip `f65460691b3f99bf4190cade727973708173f071` was audited against consumed Hermes pin `cc98db0d48ecfcc0c6bf86ba0ed9cf502254d197`. Report `doofusdock-source-review-f654606.json` records 37 changed paths and 80 added public declarations, with no removed declarations, no vendor mismatches, and no URNE or Debug Bridge source changes. The source adds a semantic Markdown model and extension registry, a Rushdown adapter and stream snapshot interface, and a bounded egui semantic renderer with contract suites.

A clean isolated candidate from Hermes commit `0179dc0` prepared directly from `cc98db0` to `f654606`; the workspace and all vendored package checks passed. The core suite passed with and without `markdown-rushdown`, and renderer tests passed with and without that feature (154 tests in the feature-enabled renderer run); presentation and UCM suites also passed. The candidate is local-only so far. Hosted run `47051231523` passed through Clippy then failed three Hermes transcript accessibility tests after 854 passed. The generic label regression has been fixed and the full clean candidate suite now passes locally (857 + 17 + 3); hosted retry and promotion remain pending.

This source makes Markdown library integration a concrete follow-up for long assistant replies. It has not been wired into Hermes transcript rows, and no Hermes transcript or visible Windows latency benchmark exists. The existing DoofusDock cache benchmark is a synthetic framework comparison; the stream API reparses the accumulated snapshot. After the hosted pin promotion, separately adapt Hermes transcript Markdown and verify formatting compatibility, safe link/file actions, streaming, accessibility, and real scroll/frame timings.
