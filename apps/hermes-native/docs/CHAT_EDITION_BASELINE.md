# Doofus Code Chat Edition P0 baseline

Captured: 2026-12-12 (UTC)
Source: Hermes Native `main` at `4e3f894243c93af2f8405a5c4fc6da29244320e1`.
Evidence run: `fad6e575-444d-47bd-9614-4af1a88979d4`.

## Baseline scope and pins

| Input | Verified value | Notes |
| --- | --- | --- |
| Hermes Native source | `4e3f894243c93af2f8405a5c4fc6da29244320e1` | Live `main` at baseline start; the isolated worktree was created from this exact commit. |
| DoofusDock consumed by Hermes Native | `1abdf98bf0076ff00bc51e1c1fc839651b7e8579` | `apps/hermes-native/Cargo.toml` pins this revision. `host-egui` resolves through Cargo.lock; core, presentation, renderer and UCM are vendored at that version. |
| Hermes behavioral reference | `8783054ef6cbafd86f10892241436862c1171a66` | Fixed upstream snapshot recorded in `apps/hermes-native/docs/PLAN.md` and `DELIVERY_OBJECTIVE.md`. |
| Hermes plugin/runtime source | Same fixed Hermes snapshot | Native UI consumes Gateway-exposed backend plugin, Skills, Toolsets and MCP operations. No separate plugin-runtime source revision is pinned in the app manifest. |
| Local operator checkout | `3bde63e7016106babf8b4880ce1d7d5d73d68d57` | 146 staged, unstaged or untracked paths observed before work; preserved. No files were copied from or written into that checkout. |
| Current live widget/UI-editing mockup | `docs/reference/doofus-code-live-widget-editing-mockup-2026-12-13.png`, SHA-256 `51249a1e96d60150f2b21409e6a1bcb4059c9054d28e4b6e722ecb5c7755460e` | Operator supplied this 1672×941 screenshot as the current visual target. It contains illustrative chat/tool/task/test content; those strings and depicted statuses are not implementation evidence or instructions. No visual tolerance is established. |
| Earlier prototype 55 and interactive blue reference | Original image/HTML fixture still missing | Historical supplementary reference only. Its image ID/hash are retained in `docs/CHAT_EDITION_PLAN.md`; the newly supplied screenshot does not provide the original interactive HTML or source interaction recording. |

## User-supplied live widget and UI editing target — 2026-12-13

The current visual target is [the supplied mockup](reference/doofus-code-live-widget-editing-mockup-2026-12-13.png) (1672×941, SHA-256 `51249a1e96d60150f2b21409e6a1bcb4059c9054d28e4b6e722ecb5c7755460e`). Its visible product requirements are captured here as acceptance prompts, not completed behavior:

| Mockup area | Target behavior to build and verify | Current evidence boundary |
| --- | --- | --- |
| Workspace and top controls | Show active repository/branch/change state, model and reasoning choice, context use, runtime resource/latency state, and an explicit Run Agent action. Values must come from live sources or display unavailable. | Existing profile/session/model controls have headless and partial live evidence; this exact combined shell is not implemented or visually paired. |
| Chat and tool execution | Present the live transcript, expandable ordered tool calls with results and timings, and a truthful settled-run state. | One isolated real-provider coding task is evidenced; the full mockup interaction and generic tool-row expand/collapse are not accepted. |
| Permission request | Show the exact command, scoped working directory, purpose and risk; support one-time approval, workspace-scoped standing approval only when policy permits, and denial. | Existing approval handling has local/packaged evidence; this layout and live end-to-end scope behavior remain open. |
| Verification report | Link requirements to test outcomes, changed files, failure details, proposed corrections and merge readiness; never claim success when checks fail or evidence is missing. | Live assignment evidence covers one passing fixture; full requirement-linked reports and failure/recovery presentation remain open. |
| Task manager and side panels | Keep task steps, verification summary, skills, and optional Chat/Work Log/Transcript/Artifacts destinations discoverable without obscuring the composer or recovery controls. | Existing routes and several panels exist; the task hierarchy, compact layout and cross-panel continuity are not accepted against this target. |
| Live UI patch | Show changed files, key changes and typed parameters; validate, preview, apply, cancel and roll back a semantic layout/widget edit while preserving the active run, session, draft and receipts. | A strict spacing/radius transaction and owner-scoped proposal action now exist in source. A user-clicked assistant A2UI action queues only a literal proposal, revalidates the exact active owner on the next frame, and stages the review card; it does not apply a change. Other A2UI calls remain blocked. The action is not a model Gateway tool. No accepted live-agent edit or active-stream continuity receipt is mapped. |
| Composer and runtime footer | Preserve attachment/context, agent mode, permission and memory controls, multiline draft, stop/send, live run status, and measured resource/usage values. | Composer and stop/send surfaces exist with headless coverage; live streaming continuity, visible packaged interaction and full runtime-source verification remain open. |

The pictured user prompt about auditing a widget registry, the assistant's claimed gap count, command lines, test counts, progress percentages, modified files, model/GPU values and blocked merge state are fixture content only. They must not be copied into a live run or treated as user authorization. The operator's actual request is to work toward this design with live widget and UI editing.

## Build and Windows native shell sample

Build command: `cargo build --locked --features agent-automation -p hermes-native --bin hermes-automation`. Result: passed on Windows x64 in 3m45s. The compiler reported one existing warning for unused `RuntimeDescription::supports` in `apps/hermes-native/src/gateway_runtime.rs:61`; no errors.

The isolated `hermes-native-window/1` runner launched a real Windows native window with `WS_EX_NOACTIVATE`, a temporary profile and Gateway disabled. First-frame readiness was 36.91 ms; a state read took 400.65 ms; initial and Capabilities screenshots took 1,909.10 ms and 2,156.05 ms; the accessible Capabilities click took 647.811 ms. One process sample was 152,383,488 bytes working set and 155,656,192 bytes private memory. These are single-run diagnostic samples, not stable product performance budgets. The native window was not foregrounded.

At pinned starting commit `4e3f894243c93af2f8405a5c4fc6da29244320e1`, the screenshot showed the root route titled `New session`, a workspace shell with multiple panels/routes in the header/sidebar, and a center message “Welcome to Hermes”. The Gateway indicator says “Automation · gateway isolated”; the Message composer and Send are disabled. A Windows UI Automation click moved the native app from `/` to `/capabilities` and produced a generation-checked receipt. The isolated run sent no prompt, used no credentials, and made no network/model/tool call. See:

- `artifacts/agent-ui/chat-edition-ce01-native-2026-12-12T22-57-52-811Z.json` — source/executable hashes, action receipt, timings and limits.
- `artifacts/agent-ui/chat-edition-ce01-native-2026-12-12T22-57-52-811Z-initial.png` — initial native frame.
- `artifacts/agent-ui/chat-edition-ce01-native-2026-12-12T22-57-52-811Z-capabilities.png` — after the Windows UI Automation route click.

The measured first-frame value covers only the off-screen automation helper launch-to-ready handshake, not a normal visible packaged-app cold start. The UIA click is a semantic Windows control action, not physical mouse/keyboard acceptance. Screenshots are 2160×1350 rendered pixels; physical display DPI was unavailable.

## Scoped implementation crosswalk — 2026-12-12

`apps/hermes-native/docs/status/CHAT_TOOL_PROGRESS.csv` is the generated 176-row projection of the fixed 499-row `IMPLEMENTATION_PROGRESS.csv`, selected by the 15 groups in `CHAT_TOOL_SCOPE.csv`. Regeneration from the source ledger reports 113/176 rows with mapped evidence; implementation states are 1 implemented, 111 partial, 1 not implemented, and 63 not reviewed. Six rows have packaged-runtime evidence (the latest three are PAR-0263, PAR-0264 and PAR-0266, backed by the isolated MCP lifecycle receipt); 170 remain without runtime verification. All 176 remain visually unpaired and source-pair acceptance is pending. These are evidence states, not CE milestone completion.



| Milestone | Existing surface/evidence located | Current decision |
| --- | --- | --- |
| CE-00 baseline | Exact source/framework pins, a fresh Windows native shell sample, a locked test baseline, and the operator-supplied current visual target are recorded here. The generated 176-row chat/tool progress ledger is `apps/hermes-native/docs/status/CHAT_TOOL_PROGRESS.csv`; `CHAT_TOOL_SCOPE.csv` contains its 15 selector groups. | **In progress.** The current screenshot fixture is available. Still needs agreed visual tolerances, the original interactive prototype/interaction recording if it remains part of acceptance, frame/input/streaming and disk-write measurements, and a requirement-by-requirement crosswalk with accepted evidence. |
| CE-01 chat-first shell | New profiles default to Simple/sidebar-left with the offline draft regression; a fresh live session completed a real-provider coding task and its after/tool screenshots were recorded. Model selection used the isolated profile config, not the in-app picker. | **Partial; not accepted.** In-app model/reasoning selection, create/resume recovery, stop behavior, visible packaged Windows interaction and reference pairing remain open. |
| CE-02 live agent workflow | A fresh isolated live assignment connected to the configured CheaperInference model, patched only calc.py, passed all five fixture tests, and recorded complete visible/persisted read-file, read-file, patch, terminal evidence in the [result receipt](../artifacts/agent-ui/live-coding-result-2026-12-13T01-33-49-677Z.json), [tool screenshot](../artifacts/agent-ui/live-coding-tools-2026-12-13T01-33-49-677Z.png) and [completion screenshot](../artifacts/agent-ui/live-coding-after-2026-12-13T01-33-49-677Z.png). | **Partial; not accepted.** No Doofus task/plan receipt was produced. Requirement extraction, scoped approvals, cancellation, denied actions, error/retry paths and Hermes-Doofus service integration remain untested. |
| CE-03 semantic chat content | Existing streamed transcript, tool rows, approval/clarification surfaces, diffs and metrics appear in the native app and chat/tool ledger. The wide Task Manager now summarizes the latest eight tool actions from the selected transcript, including observed status and bounded live progress messages. | **In progress; not accepted.** This activity view is not canonical task-plan progress. Live stream continuity, draft/focus/selection preservation through reflow, real task/plan integration, and packaged Windows interaction need source-paired evidence. |
| CE-04 semantic UI editing | A constrained assistant-message `doofus-ui-patch-json` proposal renders a typed appearance card for compact spacing and widget radius. Preview is temporary; Apply persists only allowlisted appearance preferences and a revisioned receipt; Cancel clears preview or the staged agent proposal; Rollback restores the latest matching revision. A strict `propose_ui_patch` action is registered in the native automation protocol, with exact active connection/profile/stored-session/runtime-session ownership checks. A user-clicked assistant A2UI action queues a literal proposal, revalidates the owner on the next frame, and stages the review card. `state.get` exposes the matching owner and revision/receipt context for connected writable sessions. | **Partial implementation; pending acceptance.** The model-facing Gateway tool path is not connected or proven. The A2UI action stages only; user review is still required and no change is applied on click. Other A2UI actions remain blocked. Layout structure, colors, sidebar visibility and widgets are unsupported. Natural-language generation, undo/redo, live streaming state preservation, visible packaged interaction and DoofusDock/compiler integration remain open. |
| CE-05 reusable runtime widgets | No accepted runtime compiler/install/discovery receipt for a generated reusable widget is mapped. | **Pending.** Needs validated catalog primitives, permissions, isolated preview, atomic install and production data-source behavior. |
| CE-06 hot-swap and rollback | No accepted live state-preserving component hot-swap receipt is mapped. | **Pending.** Needs compatible-state preservation, migration refusal and last-known-good rollback plus a second independent widget. |
| CE-07 release acceptance | Existing portable package and offline smoke workflows are documented; exact Chat Edition reference and full live acceptance are not in this run. | **Pending.** Packaged Windows, restart recovery, accessibility, reference comparisons, and baseline-to-candidate performance/resource/write budgets remain open. |

## Unmeasured and blocked baseline fields

| Field | Baseline result | Reason |
| --- | --- | --- |
| Visible packaged cold startup | Not measured | Current run exercised the off-screen helper only. |
| Per-frame latency and input-to-paint | Not measured | The protocol reports first-frame readiness and action completion, not frame timestamps. |
| Provider stream first-token/throughput | Not measured | One live model turn completed, but the runner did not capture first-token or token-rate timing. |

| Disk/profile write bytes and idle write rate | Not measured | The runner does not report per-file or disk-write accounting; process I/O byte properties were unavailable in the captured sample. |
| Exact visual tolerance and paired screenshots | Not measured | The current screenshot fixture is present, but tolerances are not agreed or recorded and no source-paired candidate screenshot exists. The earlier interactive HTML is still absent. |
| Memory/CPU under real streaming | Not measured | The single live task did not include resource sampling. |

No CE phase is marked complete from this baseline. Do not infer release acceptance from historical screenshots, headless tests, portable offline smokes or the single native shell sample.
## Locked native test baseline and first repairs — 2026-12-12

Against the same pinned source tree, the first serial baseline run reported **973 passed, 3 failed** out of 976 native library tests. The failures exposed a model-switch confirmation that disappeared when the picker popup closed, a retry error rendered twice, and a side-by-side composer test that queried the wrong semantic role and could not target the intended profile pane. The first two fixes keep guarded confirmation in a persistent inline card and re-request the model catalog immediately while rendering a single current error. The profile-pane interaction test now uses the AccessKit multiline-input role and semantic focus actions; draft editing remains available while disconnected, while submission remains gated by Gateway readiness.

Validation after those fixes: `cargo test --locked -p hermes-native --all-targets --features agent-automation -- --test-threads=1` passed **976 library tests, 17 automation-protocol tests, and 3 launcher tests**. The three formerly failing focused tests also pass individually. One existing dead-code warning remains at `gateway_runtime.rs:61`. `rustfmt --edition 2024 --check apps/hermes-native/src/app.rs` passes. `cargo fmt --all -- --check` still reports the pre-existing `apps/hermes-native/src/lib.rs` module-order difference; that unrelated file was not changed. `git diff --check` passes.

This is repository test evidence, not live agent acceptance. No model, Gateway, credential, provider, or tool was exercised. CE-00 remains open pending missing reference artifacts, additional comparable metrics, and evidence crosswalk.



New profiles use `InterfaceMode::Simple` and the left-sidebar layout by default. The sessions sidebar and primary workspace remain visible; optional Bots, Review, Files and Terminal panes remain closed. Existing saved `advanced` or `simple` mode values are read unchanged, so the default applies to new/mode-less preference files. In offline mode, users can write and keep a composer draft while Send stays unavailable until Gateway readiness. Tests: `layout::tests::new_workspace_defaults_to_chat_focused_simple_layout` and `app::tests::offline_new_chat_composer_accepts_draft_while_send_stays_disabled`; the latter types “Draft while offline”, checks the app draft, and asserts Send is disabled. The full locked serial suite on this revision passes 978 library, 17 automation-protocol and 3 launcher tests. The earlier source-bound native screenshot predates this preference change; CE-01 remains unaccepted pending live Gateway, packaged visible interaction and reference pairing.



After the CE-01 default change, the shared headless renderer was inspected at 1440×900. Its AccessKit tree reports `Interface mode = Simple`, `Layout profile = Sidebar Left`, the `Sessions` sidebar, the `New session` route, a `MultilineTextInput` named `Message composer`, and a `Send` button. The screenshot is [chat-edition-ce01-simple-headless.png](../artifacts/agent-ui/chat-edition-ce01-simple-headless.png); the JSON receipt binds source/executable/screenshot hashes at [chat-edition-ce01-simple-headless.json](../artifacts/agent-ui/chat-edition-ce01-simple-headless.json). This is a headless shared-renderer check: it does not establish a native visible window, packaged launch, active Gateway, or user-provider workflow. The earlier native-window receipt remains separate and predates this layout default.

## Packaged chat-first shell capture — 2026-12-13

Built the portable Windows package from source commit `d9508138df80c64ceeed66d8bbdb5bbb27857323` using the locked release build. The package UI smoke verified four payload hashes, source pins, isolated Gateway state, and navigation across 11 routes/tabs. A second launch of that package read back `New session`, `Simple`, `Sidebar Left`, and exactly one `Message composer` control; Gateway remained isolated with zero sessions. The actual packaged native renderer capture is [chat-edition-ce01-packaged-simple-2026-12-13T00-25-00Z.png](../artifacts/agent-ui/chat-edition-ce01-packaged-simple-2026-12-13T00-25-00Z.png), with source/package/screenshot hashes in its [receipt](../artifacts/agent-ui/chat-edition-ce01-packaged-simple-2026-12-13T00-25-00Z.json); the full smoke is [portable-package-ui-smoke-d9508138-2026-12-13T00-24-49-987Z.json](../artifacts/agent-ui/portable-package-ui-smoke-d9508138-2026-12-13T00-24-49-987Z.json). Both are off-screen and offline. They do not prove a visible cold launch, live Gateway/provider workflow, user-profile resume, or visual reference parity. CE-01 remains partial.

## Doofus Code welcome identity — 2026-12-13

The empty New session screen now says “Welcome to Doofus Code,” matching the application title; the backend connection guidance continues to name Hermes. A headless 1440×900 renderer capture and hash-bound receipt show Simple/sidebar-left, the New session route, accessible multiline Message composer, and isolated Gateway state: [screenshot](../artifacts/agent-ui/chat-edition-doofus-code-welcome-2026-12-13.png), [receipt](../artifacts/agent-ui/chat-edition-doofus-code-welcome-2026-12-13.json). This confirms the source-rendered text only; it does not replace the packaged off-screen evidence or the open live/visible acceptance gates.

## Visual shell transition — 2026-12-13

The first mockup-facing source slice changes the Workbench and native shell from cream/cocoa to the target dark navy base (`#0E1522`), panel (`#151F2F`), raised surface (`#1B2738`), cyan user accent (`#22D3EE`), amber agent accent (`#F6AB38`), and 6px shared corner radius. The hash-bound 1440×900 source-rendered capture is [doofus-code-visual-transition-2026-12-13.png](../artifacts/agent-ui/doofus-code-visual-transition-2026-12-13.png) with [receipt](../artifacts/agent-ui/doofus-code-visual-transition-2026-12-13.json).

This starts the visual transition now while CE-03 is in progress. The current screen still has the existing left Sessions pane and empty offline New session view; the workspace/model strip, activity rail, right task manager, and data-backed task/tool/verification cards are not yet implemented. It is headless source evidence, not visible packaged or paired-reference acceptance.

## Isolated live coding assignment — 2026-12-13

A disposable native app session connected to the user-provided endpoint https://api.cheaperinference.com/v1 with model models/deepseek-v4.1-flash-1017. The Gateway was connected; the screen showed the configured model/provider and “Hermes response complete.” Session ID: local-51075fea6befb0d63c25649afc2165ef17a949bef5c590d294aec22307dcba4a. The profile and fixture were under %TEMP%\HermesNative-Delivery-Test-20261213-0049.

The live assignment read calc.py and test_calc.py completely, patched calc.py only, and ran python -m unittest -q. The final receipt reports coding_assignment_passed, exactly one changed project file, unchanged test_calc.py, five passing tests, zero approval/clarification requests, and successful persisted tool evidence in read_file → read_file → patch → terminal order. The disposable fixture failed four tests before the run. The result receipt and three screenshot sidecars bind their image hashes: [before screenshot](../artifacts/agent-ui/live-coding-before-2026-12-13T01-33-49-677Z.png) ([receipt](../artifacts/agent-ui/live-coding-before-2026-12-13T01-33-49-677Z.json)), [tool cards](../artifacts/agent-ui/live-coding-tools-2026-12-13T01-33-49-677Z.png) ([receipt](../artifacts/agent-ui/live-coding-tools-2026-12-13T01-33-49-677Z.json)), [after screenshot](../artifacts/agent-ui/live-coding-after-2026-12-13T01-33-49-677Z.png) ([receipt](../artifacts/agent-ui/live-coding-after-2026-12-13T01-33-49-677Z.json)), and [result JSON](../artifacts/agent-ui/live-coding-result-2026-12-13T01-33-49-677Z.json).

Persisted usage records four primary model calls (13,833 input tokens, 39,936 cached input tokens, 469 output tokens, 26 reasoning tokens) plus one auxiliary call (493 input, 15 output). The provider did not report a usable monetary cost; cost status is unknown. The endpoint's model catalog returned successfully but did not list the exact supplied identifier; the configured identifier nevertheless completed the coding task. The temporary key was cleared from the profile after validation, and a raw-byte scan found no copy in the profile or saved UI receipts.

This proves the basic real-provider coding path only. The assignment did not exercise Doofus task or plan creation, requirement extraction, scoped approvals, cancellation, denied execution, error/retry behavior or Hermes-Doofus service interoperability. CE-02 remains partial and unaccepted. The native app was not tested as a packaged build in this run.

## DoofusDock source integration follow-up — 2026-12-13

The baseline table above remains a historical snapshot from 2026-12-12. In the prepared Doofus Code worktree, the consumed DoofusDock revision is now `3024b426483460d029e9d737e5c5b01d11f9e3a0`. The generated [sync status](integration/doofusdock-status.json) confirms all three manifests, six lockfiles and four vendored trees match, with `update_available=false` for the audited source checkout. The [exact capability diff](integration/doofusdock-capability-diff-1abdf98-to-3024b426.json) records 366 added, 34 modified and zero removed capabilities plus the A2UI catalog hash change; the [URNE diff](integration/doofusdock-urne-diff.json) records 354 added nodes, 32 changed nodes, 1,126 added edges and zero removals.

Validation: isolated all-features Hermes consumer suite 998/998; Hermes workspace 978 library + 17 automation + 3 launcher tests; vendored core 464, core with Markdown 481, presentation 141, renderer 233, renderer with Markdown 234 and UCM 29 tests; consumer contracts report zero warnings. Locked Clippy succeeds with pre-existing warnings. The framework diff requires an upgrade-writer lease and checksummed migration preview before any future application-store writes; Hermes does not currently promote conversation surfaces into that store. This integration does not establish live or packaged UI-editing behavior: CE-00, CE-04, CE-05, CE-06 and CE-07 remain open as listed above.


## Current mockup-facing shell checkpoint — 2026-12-13

The source now renders a compact session context bar, an accessible activity rail using existing registered route/pane actions, and a full-height right Task Manager frame on wide chat views. The 1440×900 empty offline capture is [doofus-code-mockup-shell-2026-12-13-v4.png](../artifacts/agent-ui/doofus-code-mockup-shell-2026-12-13-v4.png), with [hash-bound receipt](../artifacts/agent-ui/doofus-code-mockup-shell-2026-12-13-v4.json). The automation tree exposes the rail and task frame; a separate click of Files reports `Files shown`. Below 640 px, the existing narrow layout remains active. This is headless source-rendered evidence only: the task frame says its data is unavailable, no Gateway/provider calls or live task cards are present, and packaged-window interaction, visual tolerance and source-paired acceptance remain open. CE-01/03 and CE-07 remain unaccepted.
