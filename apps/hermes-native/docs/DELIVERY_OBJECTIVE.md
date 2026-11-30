# Hermes Native immediate delivery objective

Updated: 2026-11-30

## Active milestone

Deliver a functional, reliable native Rust/DoofusDock Hermes application that the operator can use as their primary AI coding agent. Real coding assignments passed twice through Hermes Native on 2026-11-28. The 2026-11-29 package retry stopped before model processing after OpenRouter returned HTTP 401, so it is not coding-workflow acceptance; the prior successes remain valid. The current pinned framework is DoofusDock `7db517938841b55216a5f4fab669d21667cf7c48`. A Windows x64 package built from app commit `31caf024a60d20fa83964bce4cbcf1e44252ff7e` passed 11 headless routes and restored the same completed 9-message session before and after a cold restart of the disposable Gateway. The package acceptance made no model call. The live coding runner now requires evidence of the complete `read_file` → `patch` → `terminal` sequence, exact fixture-file changes, and passing tests before a run can count. The active delivery target remains provider/model selection, chat, tools, Skills, plugins/MCP, recovery, and a usable Windows package; these package and resume checks do not establish provider-backed package use or completion of the broader goal.

## Minimum usable release scope

- Select a local Hermes profile and connect to an already-running local or supported remote Gateway.
- Select providers/models and configure session model choices.
- Create, open, resume, rename, and manage conversations; stream answers and render Markdown, code, reasoning, and tool results.
- Run tools through Hermes, show progress/results, answer approvals and clarification requests, stop work, and recover from common errors.
- Select a project/working directory and attach files or images.
- Discover/select/manage Skills; use Hermes backend plugins and MCP integrations.
- Keep concurrent session state isolated and preserve DoofusDock layouts.
- Reach relevant terminal output, files, and artifacts; restart and resume sessions reliably.
- Produce a usable packaged Windows executable.

Keep existing functional behavior. Treat the detailed feature ledger as supporting evidence and implementation tracking, not as a product-completion percentage. Prefer a small number of end-to-end workflows that exercise several capabilities together.

## Release acceptance and evidence

The core acceptance scenario launches the native app, attaches to an isolated Gateway profile, selects a working model/provider, creates a project conversation, sends a coding task, observes a streamed response and tool execution, handles any approval/clarification, verifies changed files and tests, and resumes the conversation after a restart. Keep each result separated into implementation, automated evidence, live runtime, packaged Windows, and release acceptance.

For every active blocker record description, dependency, acceptance criteria, effort basis, status, and critical-path status. ETA stays unavailable until there are measured, comparable work samples; do not infer it from feature counts, commits, tests, or prose volume.

## Current critical path and effort basis (2026-11-29)

| Gate | Status and dependency | Acceptance evidence | Effort basis | Critical path |
|---|---|---|---|---|
| Usable model/provider | **Verified in two earlier isolated coding runs** with OpenRouter `deepseek/deepseek-v4.1-flash-1017`. The 2026-11-29 package retry was rejected with HTTP 401 before model processing because the available credential was not an OpenRouter key; do not treat it as a model failure or successful package run. Existing-session model switching and broad provider reliability remain open. | `artifacts/agent-ui/live-coding-result-2026-11-26T20-49-37-265Z.json`; `artifacts/agent-ui/live-coding-result-2026-11-28T01-33-53-711Z.json`; `artifacts/agent-ui/live-coding-result-2026-11-29T16-13-56-514Z.json`. | **Unestimated**: two successful turns are not a throughput sample. | Provider-backed package acceptance remains blocked pending a usable OpenRouter credential; model switching remains open. |
| Real coding assignment | **Passed twice before package build**: Hermes streamed tool calls, changed only isolated `calc.py`, returned an accurate summary, and passed four fixture tests in each run. The package-backed repeat did not reach the model because OpenRouter rejected its credential; cold restart/resume and repeated reliability remain open. | `artifacts/agent-ui/live-coding-result-2026-11-26T20-49-37-265Z.json`; `artifacts/agent-ui/live-coding-result-2026-11-28T01-33-53-711Z.json`; package retry: `artifacts/agent-ui/live-coding-result-2026-11-29T16-13-56-514Z.json`. | **Unestimated**: two end-to-end samples do not establish a throughput estimate. | The basic coding gate passed twice; package-backed live workflow and recovery remain release gates. |
| Skills, backend plugins, and MCP | Native UI reports 38 installed Skills and loaded Toolsets; the text-only humanizer Skill ran through chat; a local read-only MCP tool returned MCP_PROBE_OK in a model turn; native UI MCP credential entry was verified with a synthetic value; and the packaged Windows UI saved and tested a stdio server with one discovered tool. OAuth, safe Hermes Agent Plugin lifecycle, server removal and full provider-backed package workflow remain open. | Exercise provider OAuth, one safe Hermes Agent Plugin operation, and package-backed MCP reload/invoke/remove plus restart recovery. | **Small–medium** for Skills/plugins and **medium** for MCP, based on existing code/tests; not elapsed-time estimates. | Required release scope; continue in parallel with recovery. |
| Restart, recovery, and concurrent sessions | **Partial; completed-session cold recovery verified.** Fresh native processes restored the same 9-message session before and after a real cold restart; 13 visible rows mapped to unique IDs, profile identity matched, and no prompt/pending work was replayed. Five focused transport/UI regressions pass for unknown prompt replay after reconnect, server-initiated approval/clarification responses, the accessible approval action, and profile-owned clarify answers. These are fixture/unit tests, not a single live UI-to-Gateway flow. In-flight request restoration and parallel agent activity remain open; sequential same-profile switching is tracked separately below. | apps/hermes-native/artifacts/agent-ui/cold-gateway-resume-before_gateway_restart-2026-11-29T20-12-01-643Z.json; apps/hermes-native/artifacts/agent-ui/cold-gateway-resume-after_gateway_restart-2026-11-29T20-19-32-472Z.json; apps/hermes-native/src/gateway.rs#reconnect_replays_only_read_events_and_never_resubmits_an_unknown_prompt; apps/hermes-native/src/gateway.rs#idle_actor_routes_approval_server_request_and_returns_result_on_same_socket; apps/hermes-native/src/gateway.rs#idle_actor_routes_batch_clarify_server_request_and_returns_answers; apps/hermes-native/src/app.rs#approval_card_sends_only_supported_choices_to_its_gateway_request; apps/hermes-native/src/app.rs#batch_clarify_answer_action_locks_profile_owned_answers_in_question_order. | **Unestimated**; focused test duration is not a throughput sample. | Completed-session resume and control/transport regressions pass; live in-flight recovery and parallel activity remain release gates. |
| Saved-session switching | **Sequential A->B->A switching verified** for two saved sessions in one disposable profile. The native client restored each selected runtime session and profile identity, kept transcript counts stable, showed 13 raw visible rows with 13 unique identities, recorded Gateway sessions at 13 before and 13 after, and left pending-work state clear. This was read-only and made no model call. | `apps/hermes-native/artifacts/agent-ui/concurrent-session-isolation-2026-11-29T23-35-57-984Z.json`; runner `apps/hermes-native/agent/acceptance/concurrent-session-isolation.mjs`. | **Unestimated**; one no-prompt scenario is not an effort sample. | Parallel generation, overlapping profiles, transcript-content isolation, and in-flight approval/clarification recovery remain release gates. |
| Parallel native-client session ownership | **Verified without prompts** in two concurrent headless native clients sharing one disposable profile. Each listed 13 unique rows; each held a different saved session; switching the second client away and back did not change the first client's session owner, route, or transcript. Gateway session count remained 13 before and after. | `apps/hermes-native/artifacts/agent-ui/parallel-session-clients-2026-11-30T00-57-29-046Z.json`; runner `apps/hermes-native/agent/acceptance/parallel-session-clients.mjs`. | **Unestimated**; a no-model navigation check is not an effort sample. | Overlapping model turns, multiple-profile concurrency, and in-flight approval/clarification recovery remain open. |

| Portable Windows package | **Built and headlessly exercised from main** at app commit `31caf024a60d20fa83964bce4cbcf1e44252ff7e`, Hermes source `8783054ef6cbafd86f10892241436862c1171a66`, and DoofusDock `7db517938841b55216a5f4fab669d21667cf7c48`. The packaged helper navigated all 11 supported routes/tabs and restored the same completed 9-message session before and after a cold restart of the isolated TEMP Gateway. Four payload hashes matched the package manifest. Provider-backed tool execution, live approval/recovery, and visible desktop launch remain open. | `artifacts/agent-ui/portable-package-ui-smoke-31caf024-2026-11-30T09-51-04-139Z.json`; before/after receipts `portable-cold-gateway-resume-before_gateway_restart-2026-11-30T09-53-28-038Z.json` and `portable-cold-gateway-resume-after_gateway_restart-2026-11-30T09-55-35-209Z.json`. | **Unestimated**: current data does not provide comparable measured samples. | Yes, provider-backed tool execution and live approval recovery remain release gates. |

The 24–72 hour window remains an aggressive target, not a verified ETA. The external provider gate is currently unestimated and therefore prevents a defensible total ETA.

## Deferred until after the first usable release

Unless a concrete dependency blocks the acceptance scenario: Electron Desktop plugin compatibility; a comprehensive Rust-native Desktop plugin host; advanced delegated-worker UI; voice capture/transcription; pixel parity; exhaustive interaction edge cases; unrelated Desktop administration/cosmetic refinement; and formal source-paired acceptance for every historical requirement. Backend plugins and MCP remain in the release scope.

## Preserved longer-term objectives

Continue to preserve the prior broad Hermes functional-parity objective against the downloaded pinned source, complete DoofusDock integration, later invert Hermes into a Doofus-hosted execution backend, support alternative workspace layouts/layout morphing, build an extensible native plugin architecture, provide hierarchical URNE task visualization and agent orchestration/delegation, maintain software provenance/attribution, and retain existing Doofus architecture requirements. These are later milestones and do not delay the first usable agent release.

## Continuous DoofusDock integration objective (2026-11-29)

DoofusDock is the reusable Rust UI/windowing framework for Hermes. Hermes remains the owner of agent sessions, provider/tool loops, permissions, and conversation meaning; DoofusDock owns reusable docking, rendering, surface, theme, and application-runtime capabilities. Framework upgrades are revision-pinned and source-verified. Never equate a changed Cargo revision with refreshed vendored crates.

At session start, safe checkpoints, and before release, inspect upstream `main` and the pinned source. Produce a deterministic capability crosswalk that distinguishes framework code present in Hermes from features actually wired into Hermes runtime. On an upstream advance, prepare the update in an isolated CI checkout, preserve the explicit Hermes GroupRail/group-minimize overlays, reconcile vendor files with three-way merges, refresh lockfiles, and run format, Clippy, unit, integration, native UI, and live workflow acceptance. Conflicts, unclassified vendor drift, or failed acceptance reject the candidate and retain the last-known-good pin. A green candidate is delivered as a source-qualified integration PR; it is not silently substituted into a running app.

The native Conversational Generative UI milestone reuses DoofusDock's A2UI v1 surface adapter, UCM catalog, and themed renderer. It must render validated surfaces inside assistant messages while streaming, bind state and events to the owning session/message/surface, persist and restore state, and allow detach/promotion into Dock surfaces and application packages. Renderer input is untrusted and cannot authorize tool or capability execution; dispatch must pass Hermes' existing permission checks. Keep the crosswalk and live status at `docs/integration/doofusdock-status.json`; current evidence and deferred runtime work are cataloged in `docs/integration/doofusdock-capabilities.json`.

## Current verified state (2026-11-25)

- The current Hermes Native automation executable compiled and launched headlessly against an isolated local Hermes Gateway. The profile-scope fix is present; the live prompt reached the configured model.
- The controlled coding assignment was attempted at 2026-11-25T17:25:29Z. DeepSeek returned HTTP 402 (`Insufficient Balance`) for `deepseek-flash` before tool execution. The assistant error appeared in the native transcript; no file changed and the unit test was not run. This is a provider blocker, not a UI approval or tool result.
- The live agent runner also surfaced a separate repository-discovery diagnostic because Hermes did not report its installed Python runtime. This is recorded for follow-up, not assumed to have caused the model failure.
- The Terminal Dock panel offers an explicitly started local PTY, configurable working folder, command input, output, resize, interrupt, and stop, plus a collapsed-by-default Hermes Agent output section. Expanding Agent output shows its process cards and read-only streaming output immediately; the section loads bounded `process.list` snapshots and merges them with live session-scoped process events. Windows PTY tests prove command output and clean exit; the local terminal remains line-oriented, and full-screen character input/emulation plus packaged-app acceptance remain open.
- The source workspace has pre-existing operator-owned continuity state, screenshots, and work artifacts. Preserve them and stage only files explicitly owned for this task.


## Latest verified state (2026-11-25 20:28 UTC)

- The isolated live coding attempt used `deepseek-flash` and failed with HTTP 402 Insufficient Balance before any tool call. The persisted session has two messages, zero tool calls, and an unchanged fixture; the prompt was not resubmitted.
- Native attach now merges canonical live and stored session scopes, preserving legacy TUI behavior. Headless runtime readback shows five sessions and successfully opens the previously hidden stored session with its two-message transcript.
- The new-chat model picker exposes provider-qualified model names. Headless state readback verifies `deepseek` / `deepseek-chat` with `source=user_selected`; this proves selection only, not account availability.
- The full workspace suite passed with 777 Hermes Native library tests; all-target check, automation build, runner test, formatting, diff check, and canonical task validation passed.
- Session-recency HTTP 422 is resolved: the pinned `/api/sessions` contract caps `limit` at 100, so native startup/refresh now requests 100 instead of 200. Focused regression, full workspace tests, all-target feature check, automation build, format/diff checks, and a headless live Gateway readback pass; the app reports five sessions with no load error. Workspace repository-discovery settings now load from the pinned Gateway after correcting config profile scope; the saved profile has discovery disabled and no roots, so scan execution remains unverified. Provider-backed coding acceptance (prior HTTP 402), restart/resume after a successful turn, packaged Windows behavior, concurrent sessions, and remaining feature workflows remain open.

## Visual direction for the post-feature-parity pass

Use the operator-provided Doofus Design Guide as the visual target: warm charcoal and restrained earthy accents; compact, information-dense desktop geometry; cohesive docked workspaces; semantic user/agent/status colors; IRC-style conversation identity; keyboard access, reduced motion, and theme/function separation. Treat the guide's exact color and size tokens as proposed values to validate against DoofusDock APIs and contrast requirements. Preserve the operator's prior explicit JetBrains Mono and Fira Code selection as the typography override. Visual polish remains after the agent-workflow release.
## Latest implementation update (2026-11-25T21:16:13Z)

- PAR-0254 adds profile-wide Skill enable/disable and a disable-unused action. Updates use the full loaded inventory, independent of search, and serialize profile-scoped writes with confirmed receipts, rollback, stop-on-denial and stale-owner fencing.
- Validation: Skills-focused suite passed 34/34; full Hermes Native library suite passed 792/792; all-target Cargo check and rustfmt check passed. The check reports one existing dead-code warning in `gateway_runtime.rs`. No live Gateway mutation or packaged Windows interaction was performed.
- DoofusDock remains the reusable Rust/egui windowing layer: its workspace/docking owns window geometry and placement, while Hermes owns agent-specific panels and actions. This feature changes the Hermes Skills panel only.

## Previous implementation update (2026-11-25 20:53 UTC)

- PAR-0083 now has a Sessions menu action that sends the pinned profile-scoped `session.workspace.move` RPC. It filters out the current project, the no-project bucket, rootless entries, and other profiles; only a matching confirmed receipt updates cwd and triggers project-tree refresh. Busy, denied, stale, malformed, and unknown outcomes leave rows unchanged with no automatic retry.
- Validation: five focused project-move tests passed; the previously timed-out image-paste test passed in isolation; the complete Hermes Native library suite passed 788/788 on rerun. The first full run's one egui Harness max-step timeout is recorded as a transient flake. Doofus task records validate at revision 1070.
- Live project move, packaged Windows interaction, formal source-paired acceptance, and the provider-backed coding workflow remain unverified; the earlier provider HTTP 402 still blocks real tool execution.


## Latest runtime verification (2026-11-25T22:57Z)

- The freshly built headless Hermes Native process attached to the isolated local Gateway, opened the saved test session (two transcript messages), opened the Terminal Dock, and expanded the collapsed-by-default Agent output section. The resolved UI displayed “No background process output is available for this session yet.” with no process-list/snapshot error and no loading indicator. No model prompt was sent and no screenshot was taken.
- This verifies the live Gateway snapshot request and empty-result presentation only. A populated process, live output tail, snapshot-to-stream merge under an active process, packaged Windows workflow, and pinned-source acceptance remain open. The broader coding acceptance remains blocked by the configured provider’s HTTP 402 credit response.
- DoofusDock remains the reusable UI/windowing library; the Agent output section and its process/session semantics belong to Hermes.


## Current dependency and process contract check (2026-11-29)

- Hermes Native and preserved rev1 now pin `robertheadley/doofusdock@4fa1f747fa35a09a7a47718b227e41816161b9ef`, fetched from `main`. The active app uses vendored current core, presentation, render-egui, and UCM packages, while `host-egui` resolves from the same Git revision. `cargo check --workspace --all-targets --features agent-automation` and the locked 849-test workspace suite pass.
- The existing Windows bundle was built against `f23ed02a99c7f8c57f83164d98feadb17cc4ed87`; rebuild it before treating it as a usable current package.
- The pinned Hermes Gateway provides background-process list/stop/kill operations, but no process-spawn RPC. Spawning comes from Hermes' `terminal(background=true)` agent tool, so producing a populated live process pane without a model/tool turn is unsupported. No synthetic process was injected.


## Portable package candidate (2026-11-25T23:24Z)

- A local source-qualified Windows x64 bundle was built at `artifacts/releases/hermes-native-windows-x64-1765d78f01a9`. It contains `hermes-native.exe`, `hermes-automation.exe`, the pinned PDFium DLL, `HermesPage`, provenance/hash metadata, and the license files present in this checkout. The app itself declares MIT in Cargo metadata, but this checkout has no standalone Hermes Native license text; the bundle flags that gap.
- Headless validation confirms the packaged native helper exposes `hermes-native-window/1`, renders the New session route with Settings visible, and closes cleanly. The main binary rejects an invalid child-window identity before opening a window. No screenshot, profile, credentials, Gateway prompt, or model call was used.
- A cold visible launch, packaged live-Gateway connection, and provider-backed coding assignment remain unverified. The package is local and tied to the source commit in its `PACKAGE.json`; it is not a signed installer.


## Portable package refresh (2026-11-25T23:43Z)

- Rebuilt the Windows x64 package from published source commit `e6b2653c351f01fee133dcaf7b6ca5a2bbd019ae` at `artifacts/releases/hermes-native-windows-x64-e6b2653c351f`. The package manifest pins Hermes `8783054ef6cbafd86f10892241436862c1171a66` and DoofusDock `f23ed02a99c7f8c57f83164d98feadb17cc4ed87`; all four file lengths and hashes validate, and no user profile or credentials are included.
- The packaged off-screen `HermesPage` smoke reached route `/`, showed Settings and Terminal controls, and closed cleanly. No screenshot, Gateway prompt, or model call was used. This does not prove a visible cold launch, live Gateway attachment, or provider-backed agent coding.


## Latest live agent-workflow evidence (2026-11-27)

A disposable profile check verified MCP stdio credential persistence, the authenticated probe, runtime startup/reload and tool discovery. The profile-scoped synthetic secret was read back from `.env`, while `config.yaml` retained only an environment reference; `tools.list` exposed the registered local tool and runtime status reported it connected. The test Gateway and local MCP child were stopped and verified absent. This check did not invoke the tool through a model turn or drive the app's credential UI. The dedicated OpenRouter key is available for a later controlled agent-turn test, but it was deliberately not forwarded to the MCP-only Gateway check. See `artifacts/agent-ui/mcp-live-profile-acceptance-20261127.json`.


## Latest MCP implementation update (2026-11-27)

The stdio Add form now separates profile environment passthrough names from explicit environment values. Exact imported `${NAME}` self-references become passthrough rows and serialize back to `${NAME}`; names are validated, duplicate passthrough names are rejected, and the original source precedence is retained if an explicit assignment uses the same name. Add/Remove controls are accessible and covered by rendered tests. The feature remains partial until the native UI save path and model-driven tool invocation are verified; live profile backend evidence is recorded separately in `artifacts/agent-ui/mcp-live-profile-acceptance-20261127.json`.


## Live MCP agent-turn evidence (2026-11-27)

One fresh Hermes Native chat used OpenRouter `deepseek/deepseek-v4.1-flash-1017`, called the local synthetic MCP tool once, and displayed the actual `MCP_PROBE_OK` result. The app reported a connected isolated Gateway, selected model, completed transcript, and no pending approval. This verifies one working model-to-MCP loop. It does not verify the native credential-save flow, OAuth, broad provider reliability, packaged Windows behavior, recovery, or source-paired acceptance. See `artifacts/agent-ui/mcp-agent-turn-20261127.json`.

Approval workflow evidence update (2026-11-30): accessible approval choice now has an integrated app-to-mock-Gateway WebSocket regression. It proves the original server-request ID and supported choice are returned on the same socket. Authenticated live approval, packaged interaction, and pending approval/clarification restoration across reconnect remain unverified.

Reconnect recovery update (2026-11-30): validated per-session event replay now forwards Hermes open server requests to the native UI. Approval and batch-clarification cards are refreshed only when the replay identifies them as still open; prior answers are never automatically resent. The mock reconnect/UI tests pass. Live Gateway and packaged Windows recovery acceptance remain open.
