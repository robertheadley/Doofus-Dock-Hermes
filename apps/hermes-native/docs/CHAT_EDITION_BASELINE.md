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
| Prototype 55 and blue interactive reference | Missing from committed repository and current workspace | The plan has the image ID and content hash, but not the actual image/HTML fixture. Visual parity cannot be accepted until the rights-cleared source and paired captures are imported. |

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
| CE-00 baseline | Exact source/framework pins, a fresh Windows native shell sample, and a locked test baseline recorded here. The generated 176-row chat/tool progress ledger is `apps/hermes-native/docs/status/CHAT_TOOL_PROGRESS.csv`; `CHAT_TOOL_SCOPE.csv` contains its 15 selector groups. | **In progress.** Locked suite baseline now passes after three interaction/model-picker regressions were repaired. Still needs the exact reference fixtures, frame/input/streaming and disk-write measurements, and a requirement-by-requirement crosswalk with accepted evidence. |
| CE-01 chat-first shell | New profiles now start in the existing Simple/sidebar-left layout; offline draft editing remains available while submit stays Gateway-gated. Earlier native window and route-click evidence is attached. | **Partial; not accepted.** Live model/reasoning selection, create/resume, stream, stop and recovery were not exercised. Packaged visible Windows proof and reference pairing remain open. |
| CE-02 live agent workflow | Gateway/session ownership and live coding workflow implementation plus dated receipts are documented in `apps/hermes-native/docs/COMPLETION_OVERVIEW.md` and `apps/hermes-native/docs/PLAN.md`. | **In progress; not accepted for CE-02.** Existing historical coding-run evidence is not a fresh run against this source revision and does not by itself prove requirement/plan extraction, scoped approvals, cancellation, test evidence and accurate final claims in one end-to-end task. |
| CE-03 semantic chat content | Existing streamed transcript, tool rows, approval/clarification surfaces, diffs and metrics appear in the native app and chat/tool ledger. | **In progress; not accepted.** Live stream continuity, draft/focus/selection preservation through reflow, and packaged Windows interaction need source-paired evidence. |
| CE-04 semantic UI editing | No accepted agent-addressable patch/preview/apply/undo/rollback workflow is mapped in native app evidence. | **Pending.** Build against existing DoofusDock/compiler APIs; keep agent/session state separate from layout transactions. |
| CE-05 reusable runtime widgets | No accepted runtime compiler/install/discovery receipt for a generated reusable widget is mapped. | **Pending.** Needs validated catalog primitives, permissions, isolated preview, atomic install and production data-source behavior. |
| CE-06 hot-swap and rollback | No accepted live state-preserving component hot-swap receipt is mapped. | **Pending.** Needs compatible-state preservation, migration refusal and last-known-good rollback plus a second independent widget. |
| CE-07 release acceptance | Existing portable package and offline smoke workflows are documented; exact Chat Edition reference and full live acceptance are not in this run. | **Pending.** Packaged Windows, restart recovery, accessibility, reference comparisons, and baseline-to-candidate performance/resource/write budgets remain open. |

## Unmeasured and blocked baseline fields

| Field | Baseline result | Reason |
| --- | --- | --- |
| Visible packaged cold startup | Not measured | Current run exercised the off-screen helper only. |
| Per-frame latency and input-to-paint | Not measured | The protocol reports first-frame readiness and action completion, not frame timestamps. |
| Provider stream first-token/throughput | Not measured | Gateway was deliberately disabled to avoid touching real credentials or sending a billable prompt. |
| Disk/profile write bytes and idle write rate | Not measured | The runner does not report per-file or disk-write accounting; process I/O byte properties were unavailable in the captured sample. |
| Exact visual tolerance and paired screenshots | Blocked | The reference image/HTML fixture is absent from the repository/workspace. |
| Memory/CPU under real streaming | Not measured | No model turn or live Gateway was run. |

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
