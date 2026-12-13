# Approved implementation plan

- **Plan ID:** `HUR-001`
- **Approved scope:** revision 1; direction clarified by the user on 2026-11-22.
- **Working revision:** 445 (DoofusDock 766febc promoted and verified; cold MCP inventory GET workaround passes a fresh exact-main portable lifecycle; current 43d448c source crosswalk is complete, with hosted promotion and final-pin package validation pending).
- **Status:** a complete live coding workflow has passed three times in isolated profiles through Hermes Native; the latest pass is on the current-main portable package. The portable package also passed the isolated local MCP stdio lifecycle. Continue with remaining Skills/plugin/model/chat/approval workflows and broader live/source-paired acceptance. The 24–72 hour delivery window is a target, not an evidence-based ETA.
- **Fixed Hermes parity snapshot:** `NousResearch/hermes-agent@8783054ef6cbafd86f10892241436862c1171a66` (downloaded 2026-11-14; target remains fixed unless explicitly changed).
- **Current DoofusDock:** `robertheadley/doofusdock@766febcf4ab1f249eba76a348b97c27f13a95371` (promoted by hosted run `46768926559` to Hermes main `9856a5eabd6f79f3380e86c770551ea854d49572`; exact main package passes MCP lifecycle. Candidate `43d448ceea90ca5fd12a42ed768b4ee8d3034d78` has a completed read-only crosswalk and still needs hosted gates).
- **Immediate scope:** a reliable primary AI coding agent on native Rust/egui/DoofusDock, proven by a complete real coding assignment. Minimum release capabilities and acceptance dimensions are in [DELIVERY_OBJECTIVE.md](DELIVERY_OBJECTIVE.md). Hermes Gateway/runtime/tool loops remain authoritative.
- **Excluded:** Hermes-Doofus plugin UI/backend, Doofus Vault/Control and the separate browser Dashboard.

## Completion and runtime boundary

Immediate completion means the operator can finish a real coding assignment in Hermes Native without the original Desktop app. The feature ledger helps locate gaps but is not a completion percentage. The broad parity objective and architectural follow-on work remain preserved as later milestones. DoofusDock provides the UI framework; Hermes remains authoritative for Gateway, runtime, tools, and agent loops.

## Working revision 389 — live workflow critical path (2026-11-25)

PAR-0066 now hydrates Hermes background processes from bounded, owner-fenced `process.list` snapshots when its collapsed-by-default Agent output section opens and polls every five seconds while visible. Snapshot tails merge with live chunks without duplicate output and restore terminal process status. The locked workspace suite passes 802 library + 15 automation protocol + 3 launcher tests; all-target check, rustfmt and diff checks pass. Live Gateway, packaged Windows, and formal source-paired acceptance remain open.

Current acceptance evidence includes two successful isolated OpenRouter DeepSeek Flash coding assignments. The newest run connected to a disposable Gateway profile, streamed a complete Hermes tool cycle, patched only the authorized fixture file, and passed all four fixture tests. Earlier HTTP 402 failures remain part of the history but are no longer the active provider blocker. See Working revision 398 and `artifacts/agent-ui/live-coding-result-2026-11-28T01-33-53-711Z.json`.

Next sequence: (1) repeat the live coding workflow after a cold app/Gateway restart and verify resume without duplicate submission; (2) smoke one Skill, one Hermes Agent Plugin operation, and a local read-only MCP tool through a model turn; (3) verify concurrent session isolation; (4) build and cold-launch the portable Windows release folder. Relative effort bands and acceptance details are in [DELIVERY_OBJECTIVE.md](DELIVERY_OBJECTIVE.md); total ETA remains unavailable until remaining scope is sized and comparable work samples exist. The prior parity milestone remains preserved for later work.

## Working revision 390 — session model receipt continuity (2026-11-27)

The existing-session composer now retains its owner-scoped model catalog after Hermes confirms a model/reasoning mutation. Previously the success handler cleared the catalog owner, so the next UI frame discarded the confirmed selection and showed `profile default` while a redundant `model.options` reload was pending. The model button's accessible name now includes the current model and provider, giving headless agents a stable state to wait for and inspect. The rendered test selects a real catalog row, injects an accepted Gateway receipt, verifies the model/provider accessibility state, and preserves the unsent draft and attachment; refusal and confirmation branches remain covered. Full package validation passes 819 library + 17 automation + 3 app tests. The OpenRouter coding assignment passed once on 2026-11-26; live existing-session model persistence after reopening remains unverified. Next: repeat the existing-session selection in a disposable authenticated Gateway and read it back after reopening, then continue Skills/plugins/MCP and recovery acceptance.
## Downloaded parity source snapshot

The selected and downloaded target is commit `8783054ef6cbafd86f10892241436862c1171a66`. The source checkout remains isolated at `../../.staging/hermes-upstream-8358fc`; immutable local ref `refs/codex/parity/hermes-8783054` preserves the exact target. The source review that selected this snapshot found an `a7904dc..8783054` delta across 1,070 repository files, including 46 Desktop files and seven `tui_gateway` files. This historical selection audit is recorded for provenance; later upstream commits do not change the parity target. The preserved 565-row `docs/reference/Hermes_DoofusDock_Rust_Parity_2026-11-12` package contains 499 in-scope stock Hermes Desktop requirements and 66 excluded Hermes-Doofus requirements. The 499 stock Desktop requirements define the fixed-snapshot acceptance target; the excluded rows remain pending in the research package for provenance only. The separate 491-capability package at historical pin `ffdc7eeb` is supplemental reference material and does not redefine this scope.

## Dependency-ordered stages and gates

### 0. Source and inventory control

- Preserve and validate the 565-row research package under `docs/reference/Hermes_DoofusDock_Rust_Parity_2026-11-12`; reconcile the 499 in-scope Hermes Desktop rows to the fixed snapshot and retain the 66 excluded Hermes-Doofus rows as pending provenance. Keep the older 491-item package supplemental.
- Compare every source index/crosswalk route to the selected source SHA. Append revisions/evidence rather than silently dropping or relabeling requirements.
- Obtain stable source baseline captures for first-run, every route/overlay, layout and error/loading/offline states. The earlier upstream preview timed out; no paired visual signoff exists yet.

**Gate:** current pins and route/component evidence are recorded; unknowns remain explicitly unknown.

### 1. Native source shell

- Preserve the source layout trees and visibility semantics. Implement route classification, workspace pages, overlays and contribution-route reservation before building feature workflows.
- Match titlebar, sidebar navigation, session tabs, status, overlays, focused/hover states, window behavior, keyboard/accessibility and responsive breakpoints.
- Use DoofusDock's single canonical `LayoutDocument`, public profiles/transactions and renderer primitives. Real Hermes widgets own application state; the host does not duplicate the layout graph.
- Verify resize, drag/reorder/reparent, closed-pane reveal, save/restore and mode preference shadowing.
- The current CE-01/03 mockup-facing slice reserves the activity rail and full-height task frame outside the canonical dock projection. It uses registered actions and session-owned context; live task cards and source-paired Windows acceptance remain open. See the [CE plan](../../../docs/CHAT_EDITION_PLAN.md) and [shell capture/receipt](../artifacts/agent-ui/doofus-code-mockup-shell-2026-12-13-v4.png).

**Gate:** source and target route/layout state transitions match with paired Windows evidence. Placeholder pages do not satisfy this gate.

### 2. Gateway transport and session spine

- Read the current pinned gateway CLI, ticket, WebSocket, JSON-RPC, capability, replay and recovery contracts. Implement typed DTOs, credential-safe gateway discovery/attach, one-use tickets, version/capability negotiation, request correlation, bounded replay/reconnect and server-request replies.
- Preserve upstream request/admission IDs, profile/session scope, idempotency and source-of-truth. Implement new-session and session restore, sidebar history, transcript streaming, composer/drafts, stop, approvals, tool cards and model selection.
- [x] Deduplicate canonical Gateway event frames by connection, session, profile, replay epoch and exact sequence before applying UI side effects. Retain a bounded recent identity window and leave unsequenced legacy events untouched. Automated helper tests cover duplicate suppression, owner/epoch isolation, legacy compatibility and bounded retention; live reconnect/replay acceptance remains open.
- [x] Render active-session `approval.request` events as accessible permission cards and answer only offered choices through generation-scoped `approval.respond`; reject stale, cross-session, duplicate and unavailable decisions. A local WebSocket fixture validates request scope and rejects a mismatched receipt. True server→client JSON-RPC request handling and live gateway acceptance remain open.
- [x] Render active-session single-question `clarify.request` events with source choices, free text, multi-select serialization, skip, and replayed-answer staging; send generation-scoped `clarify.respond` and validate its prompt receipt. Local WebSocket and AccessKit fixtures cover valid and mismatched receipts, stale/oversized inputs and offline controls.
- [x] Route active-session batch `clarify` server requests into an accessible editable card. Confirm sends per-question `clarify.lock` calls sequentially in upstream order, replayed values are staged for editing, and Skip cancels the request with an empty result. Actor and AccessKit fixtures cover request routing, lock receipts and visible controls. Capability advertisement remains false while other request handlers and request ownership are incomplete.
- [x] Render current-session `tool.start`/`tool.complete` events as generation-scoped transcript groups; match reused tool IDs within a generation, preserve start arguments, show completion output, and expose the full bounded row text to AccessKit. A headless fixture checks reused IDs across two generations and the rendered accessible tree. This is a basic event projection, not full upstream tool/reasoning card, out-of-order reconciliation, retry, or live-gateway parity.
- [ ] Handle upstream server→client JSON-RPC requests. Rust now recognizes a request frame during another RPC and returns `-32601` for an unsupported method, then continues the original call. The integration fixture covers the request/reply correlation and continued RPC; capability advertisement remains false until the supported request set, in-flight response routing and request ownership are complete.
- [x] Route the upstream `approval` request into the existing accessible permission card for the active runtime session and return `{choice}` on the original request ID. Unsupported choices and unshown sessions fail closed. Local actor and AccessKit fixtures cover same-socket response, disabled offline controls, and `allow_permanent=false`; capability advertisement remains disabled until remaining request handling is implemented.
- [x] Add first existing-session submit/event support and partial fresh-session create → initial submit flow. Local protocol fixture verifies create params and distinct runtime/stored session ID roles. This slice does not provide the full upstream create option/retry behavior, submission-ID server idempotency, server requests, reconnect, or full event reconciliation; keep the full bullet/gate open.
- [x] Add profile-scoped, bounded older-transcript page reads using `/api/sessions/{id}/messages?limit=120&offset=…&order=latest&include_compacted=true`. The accessible “Show earlier messages” control prepends verified pages, handles legacy complete-transcript responses, rejects wrong-order receipts, and ignores stale session/profile responses. Headless AccessKit and HTTP fixtures cover the control, profile query, offset/order contract and legacy fallback. Full scrolling/virtualization parity, scroll-anchor preservation, transcript retention, and live-gateway acceptance remain open.
- [x] For unresolved-owner read-only history, use the advertised `session-transcript-v1` Gateway RPC with opaque cursors; preserve session-ID-only routing, endpoint/cursor fencing, ordered deduplication, reset/exhaustion and explicit retry. Headless Gateway and UI fixtures cover cursor passthrough, bounded parsing and a pending read not blocking prompt dispatch. Known-owner paging remains on the offset path, so PAR-0090 stays partial; live Gateway, packaged Windows and source-paired acceptance remain open.
- Never launch a duplicate Python owner, double-submit an uncertain prompt, echo credentials, or project stale events as live.

**Gate:** protocol fixture tests cover correct and adversarial/negative receipts, replay, unsupported capabilities, disconnect, restored delivery and profile scope; a live isolated gateway session passes before UI capability claims are updated.

### 3. In-scope agent workflows

- Implement the agent-facing features in dependency order: provider/model connection; chat and prompt lifecycle; tool execution/progress/results and approvals; skills; plugins/MCP; supporting context and attachments.
- Use other Desktop workflows only when they are necessary for the in-scope agent features. General administration, visual polish, and unrelated route coverage remain deferred.
- Keep same panel identity and active resource through hide, layout changes, resize, detach and window changes. Mutating actions require explicit confirmation/failure semantics from upstream.
- Exclude arbitrary third-party React compatibility and the deferred plugin/dashboard rows unless later scope explicitly changes.


**Gate:** each agent-workflow feature in the 176-row ledger is traced to the fixed source and has functional and failure-path evidence at the appropriate UI, Gateway and runtime boundaries.

### 4. Agent-operated UI and background evidence

- [x] Provide Playwright-like semantic locators for the native app: accessible role/name, stable test ID, visible/enabled state, bounds, and parent/child relationships. The `ui.tree` response exposes these fields and remains queryable through the stdio child protocol; AccessKit tests verify visibility, enabled state, nonzero bounds and that parent IDs resolve back to the owning child list. This is tree/query evidence, not native-window or OS automation.
- [x] Support click, text entry, selection, keyboard input, bounded pointer drag, wait-for-state, screenshot, and structured action receipts through the shared egui UI input path; drag targets use exact accessible locators and generation checks.
- [x] Run the actual app in a separate off-screen, non-activating window/profile and provide a generation-fenced channel for route state, the existing typed app-action handlers, same-window renderer screenshots and clean close. The `/` → `/capabilities` route and 2160×1350 renderer capture were verified with the foreground PID unchanged and Hermes gateway disabled.
- [ ] Add reliable native semantic click/type/select/key actions to that same process without UIA focus activation. The read-only `ui.tree` method now returns a bounded native control tree; capture distinct states only after verifying routes and action effects. Live gateway acceptance still needs an isolated profile or explicitly read-only scenario.
- [ ] Add a separate authenticated/local diagnostics surface for route/layout/session/gateway state, logs, errors, and backend receipts. Diagnostics can inspect more than a person can see, but must not bypass UI confirmation, authorization, or normal action paths.
- [x] Save headless screenshots and interaction receipts with fixed source SHAs, target commit/dirty state, executable and image hashes, route/state generation, viewport and scale factor, fixture/profile identity, and timestamp. The headless protocol atomically publishes same-stem sidecars. A native renderer screenshot and route sidecar are also saved; physical OS DPI, semantic native actions and source-paired native evidence remain open.

**Gate:** an agent completes the same visible workflows as a person using semantic controls, records screenshots and receipts from a non-foreground run, and can inspect extra diagnostic state without changing the meaning or safety of the user-facing workflow.

### 5. First-version agent-workflow acceptance

- Verify the in-scope workflows against the pinned source contracts and an isolated authenticated Gateway profile; capture request/response receipts and failure/recovery behavior.
- Cover provider setup, chat lifecycle, tools and approvals, skills, plugins/MCP, context and attachments through native UI behavior and the agent-control interface.
- Confirm the installed Hermes app and older prototype remain intact; visual pairing is not an acceptance gate.

**Gate:** all first-version agent-workflow features have functional evidence, including applicable live Gateway and packaged Windows checks. Compilation-only and map-only evidence do not prove user-visible behavior.

### 6. Alternate profiles and release

- Only after source parity, add alternate layouts through the same panel registry and DoofusDock public `WorkspaceProfile`/`Morph` APIs. Keep animation frames transient; commit canonical target once.
- Verify interruption, reverse, retarget, reduced motion, session/PTY/state preservation and exact return to Hermes.
- Harden licensing, accessibility, DPI, crash recovery, rollback and installer. Keep the current app and profile untouched; migration requires a separate explicit user decision.

## Current implementation slice

PAR-0528 now covers both chat-local model/reasoning overrides and profile-global main-model settings. Settings reads `/api/model/options` for one selected Gateway connection/profile and writes `/api/model/set?profile=...` with `scope=main`; an expensive-model response requires an explicit second confirmation. Responses are fenced by request, profile, and connection. New-chat overrides remain session-local, while the saved profile default applies to future sessions. Headless UI and authenticated-HTTP fixture tests cover confirmation, success, denial, stale-owner refusal, and scope. Live Gateway, packaged Windows interaction, and formal source-paired acceptance remain open; UCM evidence EV-0115 remains partial.

The native shell has seven source-defined layout trees, a separate Simple/Advanced selector, bounded preferences/layout persistence, Sessions and New session panels, route classification/navigation and still-incomplete source pages. Center-docked panels render accessible, switchable tab strips; the headless agent protocol can drag accessible panel headers, reorder tabs by semantic source/destination locators, and resize split dividers through actual egui pointer events. It attaches to the Hermes gateway, lists and resumes sessions, restores transcripts, and has partial existing- and fresh-session send paths with basic message events. The Sessions pane searches full stored history with a 200 ms debounce through the profile-scoped native HTTP route and preserves backend rank/snippets; its archived view pages `archived=only`, locally filters loaded rows, and exposes fenced Unarchive actions. Capabilities preserves source `?tab=` route state. Skills and Toolsets use separate one-use profile-scoped HTTP tickets; Toolsets can be enabled/disabled through a shared action and checked HTTP receipts. Plugins reads the pinned Desktop public catalog independently of the gateway and loads the profile-scoped installed Agent Plugin list through `plugins.manage`; canonical-key enable/disable shares the UI/action handler and consumes a checked plugin receipt. The offline fixture covers installed status/update metadata while WebSocket fixtures validate profile-scoped listing, keyed toggles, consent/scan review, auto-update settings and Update all; Update all runs on a separate authenticated worker. Desktop plugin runtime-half reconciliation/settings and live-profile acceptance remain open. Connectors reads profile-bound catalog/list/account RPCs, unions and groups directory rows using source semantics, and exposes account aliases; auth, local MCP reconciliation, tools/policy editors, hosted-account operations and the rest of the source workflows remain incomplete. The chat flows lack upstream submission identity/idempotent retry, remaining server-request handling, richer event reconciliation and reconnect. An accessible Stop control now interrupts the active runtime session and reports a correlated result. An opt-in headless AccessKit runner inspects the semantic tree, supports role/name plus stable IDs for fixed first-party controls, clicks/types/selects/keys/drags controls, waits for visible targets, and captures screenshots in unique temporary profiles; it starts no Hermes gateway and opens no native window. A typed shared app-action registry covers navigation, pane toggles, interface mode, profile selection, Capabilities tabs, refresh, Toolsets and Agent Plugin management, and `stop_generation` through shared UI handlers. The native off-screen process channel exposes route state, a bounded read-only UI Automation control tree, these shared typed handlers, same-window screenshots and clean close without foreground activation; the route-specific tree read is offline and target-only. Read-only diagnostics include bounded runtime, connector and installed-plugin counts without exposing prompts or account credentials. Full chat workflows, source-complete routes, feature-specific overlays, floating/cross-window docking, external bridge/supervisor, native generic click/type/key interactions, physical DPI acceptance, and paired source/target screenshot receipts remain incomplete. The backlog and preserved 565-row research inventory under docs/reference/Hermes_DoofusDock_Rust_Parity_2026-11-12 are the acceptance source of truth: 499 stock Hermes Desktop requirements are in scope and 66 Hermes-Doofus rows are excluded.

### Revision 23 — Capabilities Skills and Toolsets read workflows

Replaced the Capabilities offline placeholder with source-style Skills, Plugins, Connectors and Toolsets tabs, query-preserving route state, searchable Skills/Toolsets inventories, refresh/loading/error states, and explicit unfinished messages for Plugins/Connectors. Skills and Toolsets load from the pinned upstream `/api/skills` and `/api/tools/toolsets` endpoints using independent, one-use profile-scoped HTTP tickets on the bounded HTTP worker. Added typed `select_capabilities_tab` and `refresh_capabilities` app actions and stable semantic IDs; UI actions call the same app handlers as the stdio agent interface. Local mock HTTP tests validate ticket scope, endpoints, DTO parsing and bounded behavior. This is one route slice only; dynamic-row actions, mutation workflows, live-profile acceptance, source-paired visual evidence and complete 1:1 parity remain open.

### Revision 26 — stop active chat response and refresh source pin

Added an accessible Stop button while a chat response is pending and a typed `stop_generation` action. Both call the same app handler, which requires an active runtime session and pending submission, sends `session.interrupt`, correlates the response and distinguishes `interrupted` from `not_interrupted`. Successful interruption marks the partial assistant message terminal while preserving its text; errors keep the pending submission available for retry. The local WebSocket fixture checks runtime session scoping and both receipts; app tests cover stale, success, idle and error handling, while the agent protocol rejects disconnected calls. This remains fixture evidence only. Upstream `main` was refreshed to `8783054`; its broad delta is recorded above, while the source checkout and installed Hermes remain untouched.

### Revision 25 — Toolsets enable/disable

Added the upstream-compatible `PUT /api/tools/toolsets/{name}` mutation with a one-use profile-scoped ticket, bounded loopback-only HTTP transport, percent-encoded toolset names, and strict response validation. The Toolsets row presents a stateful toggle; human input and `app.action.execute` use the same typed handler. UI state updates optimistically and rolls back on transport or mismatched-receipt errors. The HTTP worker preserves FIFO order so accepted mutations each receive a result. Local fixture coverage checks method, path, ticket, JSON body, valid receipt and mismatched-state rejection; protocol coverage verifies the action is registered and rejects disconnected mutations. Live installed-profile acceptance and source-paired visuals remain open.

### Revision 24 — selected typefaces and current-source audit

Bundled the user's selected JetBrains Mono and Fira Code static TTF releases with upstream OFL 1.1 text, source versions and archive hashes. JetBrains Mono is the app UI family; its Medium face styles headings/buttons. Fira Code is the egui monospace family and the message composer uses it explicitly. Default egui fonts remain fallbacks. A headless 1440×900 screenshot and isolated-run metadata capture the chosen typography. The active source target remains the downloaded Hermes snapshot 8783054ef6cbafd86f10892241436862c1171a66. Later commits were inspected only for historical provenance and do not alter implementation scope or acceptance. No recurring upstream update checks are part of this work. The user-selected Fira Code and JetBrains Mono typefaces remain a visual override and do not change the fixed 565-item parity denominator. Fonts are a user-directed style override and do not satisfy source-paired visual parity.

### Revision 4 — gateway discovery implementation

The native app invokes the upstream-supported `hermes gateway ensure --json --timeout 60` command on a named worker thread. It requires a ready protocol-1 endpoint, loopback origin, nonempty profile/instance identity, authority epoch, and `session-authority-v1` capability. Failures remain visible in the shell. This stage does not mint a ticket, dial WebSocket, negotiate `client.capabilities`, or load sessions. The installed Hermes CLI is available on PATH, but the command was not run during implementation because `ensure` may start the persistent gateway owner; runtime attach remains an acceptance step.

### Revision 5 — authenticated gateway and session read workflow

The installed Hermes CLI is `0.22.5+2213.g4ca3db7`; it implements `gateway ensure` and does not implement the newer `gateway attach` command. Rust now follows upstream Desktop's Windows Python ticket bridge: it resolves the launcher's own Python bootstrap, calls `_session_ticket` for `interactive`, zeroizes ticket-bearing buffers, and keeps the one-use ticket in the canonical WebSocket subprotocol. It rejects redirects and protocol/identity mismatches, waits for `gateway.ready`, declares only the capabilities it actually handles, validates `runtime.describe`, and reads `session.list`. The socket remains owned by a worker for `session.resume`; a live Windows run loaded two sessions and rendered a real 295-message transcript. Existing-session submit and a partial fresh-session `session.create` → `prompt.submit` path are fixture-tested; both use basic message start/delta/complete projection. Full upstream create options/retry, retained admission identity, stop, server-request handlers, heartbeat/reconnect recovery, profile switching and full transcript/event projection remain open.


### Revision 6 — unattended agent-operated UI

User requirement: the coding agent should be able to do anything a person can do in the UI, plus inspect/debug more, while working without disturbing the operator. The implementation target is a Playwright-like semantic control surface backed by the native accessibility tree and stable test IDs, with actions routed through the same application handlers as normal input. A separate local diagnostics interface may expose richer state, logs, and receipts but cannot bypass authorization or UI confirmation. Routine runs should use an isolated background window and profile, avoid foreground focus, and preserve screenshots/traces with build and viewport metadata. The headless semantic runner is now implemented; stable test IDs, external control, diagnostics, background supervisor, and physical host acceptance remain open.

### Revision 7 — supplemental Doofus Apps agent-control architecture

The user supplied an additional architecture for application core, UI host, semantic control service, development-only Debug Bridge, and development supervisor. Apply only its Hermes-specific requirements; do not expand implementation into Doofus Image, Doofus Code, or unrelated apps, and do not embed an AI model. Keep the Hermes Python gateway authoritative for session execution and backend events. Keep app control separate from Hermes session control.

Current implementation adds a headless egui_kittest/AccessKit runner over the shared `HermesNativeApp::draw` path. It can inspect controls, click/type by accessible name, and render a screenshot without a native window, gateway startup, or installed profile. This is semantic UI evidence, not an external bridge or physical Windows evidence.

The remaining supplemental gates are: (1) typed capability registry and shared semantic app operations, (2) authenticated, versioned, loopback-only development bridge with read/write scopes, schema and size bounds, idempotency, revision checks, audit/redaction/revocation, and no production exposure, (3) structured state/events/diagnostics, (4) safe declarative reload and native Rust rebuild/restart supervisor with generation/readiness/reconnect and session preservation, and (5) separate core-contract, semantic UI, and physical Windows evidence. All agent mutations must pass through the same application/DoofusDock/Hermes authorization paths as human actions. See `docs/ARCHITECTURE.md` and `docs/AGENT_CONTROL_CROSSWALK.md`.

### Revision 8 — inherited-stdio semantic UI protocol

Added the opt-in `hermes-automation --stdio` child-process interface. The parent-owned inherited pipe is its control capability; it does not open a listener or native window. The v1 NDJSON contract supports health/capability/state/tree/event/diagnostic reads, exact accessible role/name click and type actions, screenshot capture, and close. UI actions require an expected state generation and return structured before/after receipts. The response cache replays matching request IDs, detects payload conflicts, and rejects expired IDs to prevent stale retries from repeating a mutation. Request/text/response/event/unique-ID bounds are specified in `docs/AGENT_AUTOMATION_PROTOCOL.md`.

This is a background headless control surface, not the originally planned authenticated network Debug Bridge, supervisor, stable test-ID interface, native window controller, or physical-host evidence. Network authentication is unnecessary for the inherited-pipe transport because only the trusted parent launches and owns it; exposing the pipe to an untrusted peer is out of scope. The full supplemental bridge and supervisor requirements remain in the backlog.

### Revision 9 — Playwright-like semantic inputs

The child protocol now opens accessible selectors and chooses one unique visible option, sends a bounded set of egui key events, and waits up to five seconds for a visible accessible role/name. These use egui_kittest input and the shared UI widgets; each UI mutation requires the current state generation and produces an action receipt. Accessibility tree bounds are nullable when AccessKit has no rectangle, avoiding a node-geometry panic. These operations make navigation more complete but do not yet cover modifiers, stable test IDs, native host input, or upstream UI parity.

### Revision 10 — accessible target safety

Named the message composer in the AccessKit tree and made click/type/selector actions reject disabled targets before dispatch. This allows agents to identify the actual composer while ensuring that its offline/disabled state is respected. Full composer/backend behavior remains part of the incomplete chat workflow stage.

### Revision 11 — existing-session prompt and event slice

The composer is enabled only for a resumed existing session with a live gateway. It submits `prompt.submit` with the runtime session ID (not the stored sidebar route ID), displays an optimistic user row, restores that text on an RPC refusal, and applies basic `message.start`, `message.delta`, `message.complete`, and `error` events only to the active runtime session. Prompt acknowledgements and stream events are routed through the single gateway worker. A local WebSocket fixture verifies exact request scoping and event ordering; app projection tests cover deltas, completion and cross-session isolation. New-session creation, upstream retained submission/admission IDs, stop, server prompts, reasoning/tools, rich transcript semantics, reconnect and live gateway write acceptance remain outstanding.

### Revision 12 — partial fresh-session creation

The new-chat composer can now call `session.create` with the desktop source, 96-column width, and attached profile identity. It requires both runtime and stored session IDs, navigates using the stored ID, and submits the original draft using the runtime ID. A local WebSocket fixture verifies the ordered create/submit exchange and the distinct ID roles. The installed Hermes gateway was not sent a new-session write. The create options are not yet the complete upstream `desktopSessionCreateParams` contract: working-directory resolution, model/provider/reasoning/fast/service-tier settings and unsupported-field retry are open. Prompt admission IDs are local correlation only; server-side idempotency, stop, server prompts, rich event handling and recovery are also open.

### Revision 13 — local session list filtering

The Sessions pane exposes an accessible `Search sessions` field and locally filters loaded gateway rows by title, preview and ID. Revision 20 adds upstream 200 ms debounce and `/api/sessions/search` over full stored history through a profile-scoped native HTTP ticket on a separate worker. Requests are loopback-only, proxy and redirects are disabled, response time and size are bounded, and stale responses are rejected. Backend rank is preserved and loaded-only local matches are appended. HTTP fixture and feature merge tests pass; installed-profile search and paired screenshots remain open.

### Revision 14 — session recency metadata

The pinned snapshot's `SessionListRow.started_at` is a JSON number and may contain fractional epoch seconds. The Desktop sidebar uses its HTTP `/api/sessions` list and displays `last_active || started_at`; Rust now reads the same fields with a fresh native HTTP ticket and keeps the authenticated Gateway list as fallback. A fixture verifies request scope, fractional timestamps, nullable fields and the compact age formatter's precedence behavior.

### Revision 15 — canonical titlebar drag/drop slice

Panel titlebar drag now tracks a revision-bound DoofusDock `DragSession`, previews center and 22%-edge drop zones, and commits center drops as tabs or edge drops as 40/60 splits through `DockingService::transact`. Successful commits persist through the existing `LayoutStore`. Automation-feature tests cover all five drop zones plus a center transaction and persisted layout. The child-process UI protocol still has no pointer-drag command, so an agent cannot yet reproduce this gesture through its Playwright-like action interface. Native-window gesture acceptance, tab reorder, resize, float/cross-window docking and paired upstream visual evidence remain open.
### Revision 16 — agent pointer drag and reachable dock tabs

The v1 UI protocol now implements `actions.drag` using the real egui pointer event path. It resolves a unique AccessKit source by role and name, begins at the accessible bounds center, validates an in-viewport destination, limits interpolation to 1–32 steps, checks expected state generation, and returns before/after app state. Panel title areas and tab controls have semantic labels. Center-docked DoofusDock groups render switchable tabs; selected tabs update via `Operation::SelectTab`, and the projection renderer omits zero-opacity inactive leaves so hidden panels do not paint over the active panel. Feature tests exercise a center drag, tab selection, a left-edge split, and invalid step bounds. A 1440×900 isolated headless screenshot visually confirms the Sessions tab is reachable after docking. Native OS gesture acceptance and paired upstream visuals remain open.
### Revision 17 — canonical split resizing

The native host renders the pinned DoofusDock `resize_handle` at each projected split divider. Pointer movement previews a clone of the canonical document with adjacent weights changed using the same 5%/95% pair clamp as the DoofusDock demo; release commits one revision-checked `Operation::ResizeSplit` and persists via `LayoutStore`. The accessible action name includes the stable split node ID and divider index, so the v1 `actions.drag` command can resize it by role/name. Feature tests verify geometric clamping, real pointer input, changed weights, revision advance and clean persistence status. A 1440×900 headless screenshot shows the Sessions/Workspace boundary moved. Physical Windows resizing, nested/all-profile host acceptance, keyboard splitter controls, tab reorder and cross-window interactions remain open.

### Revision 18 — canonical dock tab reorder

Dragging a tab over another tab in the same DoofusDock group now records a transient reorder candidate and commits through the revision-checked `Operation::ReorderPanel`. The operation preserves panel identity, selects the moved tab and saves through `LayoutStore`; dragging outside the source tab strip still uses the existing panel-drop behavior. Agent `actions.drag` now accepts semantic destination role/name locators, and the headless protocol test performs tab reorder without destination coordinates. The isolated child-process run verified canonical order, active tab, revision advance and persistence, then captured and visually inspected `artifacts/agent-ui/tab-reorder-v18.png`. This completes only the semantic/headless tab-reorder slice; physical Windows drag behavior, pinned-tab policy, overflow/narrow-width and cross-window interactions remain open. The supplemental agent-control architecture remains only partially implemented: typed shared capability registry, authenticated external bridge, structured app-wide diagnostics and native rebuild/restart supervisor are separate gates.

### Revision 19 — preserve docking when a tab drag leaves its strip

If a tab drag is released outside its own tab strip, the reorder handler now leaves the existing panel `DragSession` intact so center/edge docking can handle the release. If the pointer is still over a tab in the source strip, canonical reorder takes priority. An app-level regression test verifies that the no-tab-target path preserves the generic panel drag session. A fresh isolated run repeated semantic tab reorder and captured `artifacts/agent-ui/tab-reorder-v19.png` against the final binary. This fixes the handoff boundary between tab reorder and panel docking; cross-group drops and physical Windows host behavior still need acceptance evidence.

### Revision 20 — upstream full-history session search

The accessible Sessions search now uses the upstream 200 ms debounce and profile-scoped `/api/sessions/search` route. A dedicated worker mints Hermes' `native-http` ticket and performs a loopback-only request with proxy discovery disabled, redirects rejected, a 5-second timeout and a 512 KiB body limit. Request IDs and query values fence stale responses; returned backend rank is retained and loaded-only local matches are appended. Results map titles, highlighted snippets, source and `last_active` metadata into the existing session list. A local HTTP fixture verifies percent encoding, the ticket header, DTO decoding, and a ranked response; feature tests verify ranked merge and local pending behavior. Live installed-profile search and matched source/target UI screenshots remain open acceptance work.

### Revision 21 — stable semantic IDs for fixed first-party controls

`ui.tree` now includes a nullable `test_id`, and click/type/select/drag/wait methods accept either that ID or role/name. Explicit IDs cover fixed controls such as `sessions.search`, `chat.composer`, `app.interface-mode`, `route.capabilities`, and dock targets including `panel.sessions` and `dock.tab.workspace`. Session rows expose `session.row.<stored-id>` and include the stored ID in their accessible name so locators are unique when titles repeat. IDs are resolved against the current visible AccessKit tree and ambiguity fails closed. Headless tests exercise click, type, select, wait, and semantic drag using IDs. Arbitrary contributed controls and user content remain open. The protocol remains an inherited-pipe local process capability, not the supplemental authenticated network Debug Bridge.

### Revision 22 — shared typed app-action registry

Added a versioned, serde-tagged app-action registry for route navigation, pane toggles, interface mode and layout profile selection. Human toolbar, route, and pane controls now call the same app-core handlers exposed as `app.action.execute`; `app.actions.list` publishes their schema and permission class. Dispatch validates tagged action objects, rejects unknown fields and pane IDs, requires the current UI state generation, and records structured receipts. A headless protocol integration test proves a typed pane toggle and a human-equivalent click drive the same resulting state, and checks rejection of an unregistered pane. The registry does not yet cover all UI, DoofusDock, or Hermes operations, nor does it replace the planned authenticated Debug Bridge.

### Revision 29 — generation-scoped tool-call transcript cards

The active-session event projection now upserts `tool.start` and `tool.complete` into transcript groups, matching a reused tool ID only within the supplied execution generation. Start arguments remain available when completion arrives; result text, summary, inline diff, and other bounded completion fields are rendered. Each transcript group has a combined AccessKit label so the background agent can inspect what a person sees. A 1440×900 isolated egui_kittest capture shows two completed tool calls, and the fixture checks their generation scoping and accessible labels. Event ordering/replay and full upstream tool/reasoning visuals remain open; this does not establish live gateway or source-paired parity.

### Revision 30 — inbound server-request fail-fast fallback

The gateway reader now recognizes an inbound JSON-RPC request frame while another RPC is in flight and sends a correlated `-32601` response when the native app has no handler, then continues waiting for the original RPC. The idle event loop uses the same fallback. A local WebSocket fixture proves the response ID/error and that `runtime.describe` still completes. This is only the protocol fallback: the client still advertises `server_requests: false`, and approval, batch clarify and other server-request handlers are not implemented.

### Revision 31 — active-session approval server-request route

The idle gateway actor now forwards upstream `approval` requests to the app and sends the UI's `{choice}` result back on the request's original JSON-RPC ID. The app reuses the event-driven permission card, respects backend choices and `allow_permanent`, and rejects requests for a session other than the active runtime session. An AccessKit fixture verifies the visible card and restricted choices; a local WebSocket fixture verifies request routing and the same-socket result. This is fixture-backed transport/UI coverage only: `server_requests` remains false until batch clarify and the rest of request ownership/dispatch are implemented.

### Revision 32 — active-session batch clarify card and lock transport

The idle actor now forwards upstream `clarify` server requests to the active-session chat. The card stages all questions, restores editable replay answers, exposes upstream question progress and selection hints, and sends `clarify.lock` calls sequentially in question order when confirmed. Skip answers the server request with an empty result, matching the current Desktop path. Local actor, RPC receipt, helper and AccessKit fixtures cover routing, recommendation-label stripping, multi-select encoding and replay staging. `server_requests` remains false because remaining request methods, in-flight request multiplexing and multiwindow ownership are incomplete; no live gateway or source-paired visual acceptance is claimed.

### Revision 33 — fixed downloaded Hermes parity snapshot

The parity target is the downloaded Hermes source commit `8783054ef6cbafd86f10892241436862c1171a66`, preserved by local ref `refs/codex/parity/hermes-8783054`. Later upstream `main` commits do not change the target; re-pin only when a replacement source is explicitly selected. The Sessions sidebar reads `last_active` from the pinned Desktop session-list API and falls back to the live Gateway rows if the HTTP request fails.

### Revision 34 — dynamic session-row locators

Session rows now expose descriptive accessible names containing their stored IDs. The automation tree derives stable `session.row.<stored-id>` locators for these dynamic controls, allowing a coding agent to address an exact session even when multiple rows share a title. App and protocol tests verify the accessible row label and locator mapping. Other contributed/user content and live process-level navigation remain open.

### Revision 35 — source-fenced session pin action

Session row menus now expose Pin/Unpin. The async Gateway HTTP worker reads the pinned Desktop mutation snapshot with one `native-http` ticket and sends the PATCH with a second one-use ticket, the action request ID, and the snapshot's expected revision and generation. The app updates the row only after `{ok:true}` and correlates the receipt to the pending session action. The action is disabled while offline. A local two-request HTTP fixture verifies profile scope, ticket headers, fence fields and the receipt; no installed session was modified.

### Revision 36 — persisted session unread action

Session list rows now decode the backend `unread` state. The row menu exposes Mark unread/Mark read, uses the same mutation snapshot and two-ticket revision/generation fence as Pin/Unpin, and updates local state only after a correlated `{ok:true}` receipt. The action is unavailable offline and has `session.unread.<stored-id>` semantic locators. Fixtures verify the unread PATCH body and shared fence fields. Transient finished-response unread indicators and the remaining row actions stay open.

### Revision 37 — fenced session archive action

Session rows now decode the Desktop `archived` state and expose Archive/Unarchive menu labels with `session.archive.<stored-id>` agent locators. The mutation uses the same one-use snapshot and PATCH tickets, request ID, named-profile scope, and expected revision/generation fence as Pin and unread. Archiving also sends `pinned:false`, matching the source behavior. A confirmed archive removes the row from active sessions and current search results. The active list excludes archived rows, so a dedicated archived-session query/view and reachable Unarchive flow remain open. HTTP and AccessKit/locator fixtures pass; installed-profile writes remain unverified.

### Revision 38 — paged archived-session view and reachable Unarchive

The Sessions pane now switches between active and archived views. The archived view reads the pinned source's `archived=only` endpoint through a fresh native HTTP ticket per 200-row page, follows fixed page offsets, deduplicates pinned rows that the backend may backfill across pages, and fences UI publication by request ID. Loaded archived rows can be filtered locally and expose the existing revision/generation-fenced Unarchive action; a confirmed restore moves the row back to active sessions. Agent locators identify both view toggles, and diagnostics report archived-view/loading state. HTTP pagination, deduplication, AccessKit rendering and locator mapping are tested. The source Desktop can aggregate across profiles; this implementation currently queries the attached profile and remains open to profile-switch parity.

### Revision 39 — cross-profile archived-session ownership

The archived view now follows the fixed Desktop's `/api/profiles/sessions?profile=all&archived=only` query and 500-row page size. Session rows retain profile ownership; deduplication keys include profile and ID, scoped agent locators distinguish duplicate IDs, and Pin/Unread/Archive requests carry the row profile through the existing mutation snapshot fence. Archived rows visibly identify their profile. A row from a different profile is disabled for opening because the native chat UI has not yet propagated profile scope through resume, prompt, interrupt and prompt-response lifecycles. Local fixtures verify the all-profile request, same-ID separation, profile-specific mutation body and safe visible state. Remote connection aggregation and cross-profile chat routing remain open.


### Revision 42 — acceptance target and scope reconciliation

The acceptance package preserves all 565 research rows. Scope audit identified 499 stock Hermes Desktop rows and 66 Hermes-Doofus rows. Only the 499 stock Desktop rows define the approved 1:1 target; the other rows remain excluded and pending. The 499 matrix source targets now name the fixed downloaded Hermes snapshot `8783054ef6cbafd86f10892241436862c1171a66`, while historical evidence locators retain their original SHA. This is metadata/scope accounting only: all acceptance results remain pending and no row-level source verification is claimed.


### Revision 43 — bounded transcript history

Added an accessible earlier-history action for long sessions. The native HTTP actor requests at most 120 stored messages with the session profile, `offset`, `order=latest`, and compacted history included. It checks session identity, optional returned profile, and echoed pagination before accepting a page; orderless legacy responses are treated as complete transcripts. The UI fences results to the exact pending request and currently active session/profile, merges overlapping page boundaries, and retains a page error for retry. A headless `--long-session-fixture` emits an AccessKit tree and screenshot. Tests cover the request query, ticket, wrong-order rejection, legacy full transcript, merge overlap, and accessible control. This slice does not provide upstream transcript virtualization, scroll-boundary-triggered expansion, retention, or scroll-anchor restoration; no live gateway has been exercised.


### Revision 44 — legacy transcript page compatibility

Corrected the bounded-read response guard: current paginated responses remain limited to 120 and must echo `latest`, offset and returned count; a legacy response with no pagination metadata may contain the complete transcript (subject to the existing 512 KiB transport limit and an additional 10,000-row cap) and replaces the loaded transcript. A regression fixture returns 121 legacy rows to prove it is not mistaken for an oversized current page. The fixed-source target and live-gateway acceptance remain unchanged.

### Revision 45 — source-faithful session-tab architecture plan

Source inspection confirmed that the pinned Desktop does not implement session tabs as a separate list: existing sessions are dynamic pane-tree entries (`session-tile:<stored-id>`) stacked into DoofusDock's workspace group or docked into other zones. The workspace tab is a special primary chat pane. Opening a new session creates an unlisted tile, with one untouched default-owner draft and a per-window single-flight create latch. Closing a main tab promotes the next tile or resets an occupied main pane to a fresh draft; closing a busy tile requires confirmation and does not terminate the Hermes session. Bot-mode new tabs carry exact owner/profile scope when available.

Implementation sequence (ordered):

1. [x] Extend the canonical `LayoutDocument`/panel registry and `DockingService` transaction path to support dynamic, stable, profile-scoped session-pane IDs without a parallel app-owned layout tree. Persist validated stored-session/profile metadata, add/front/close panes through revision-bound Dock operations, and preserve pane state through profile changes and layout restore. Runtime linkage, title synchronization and UI exposure remain open.
2. Make each dynamic pane own a session view model (draft, transcript window/cursor, runtime identity, pending/uncertain send, approval/clarify state and scroll position). Route gateway events and action receipts by `(profile, stored_session_id, runtime_session_id)` even when the pane is hidden. Re-selecting a pane must restore its visible state without duplicate `session.resume` or prompt submission.
3. Implement source-faithful open-existing behavior, unlisted draft creation, per-window single-flight creation, Bot Mode exact-owner scope and first-message listing. The native now reuses a clean primary draft or known idle empty unlisted same-profile tile; Bot Mode owner routes, attachment-aware emptiness and live draft debounce flushing remain open. Keep failures attached to the originating pane.
4. [in progress] Implement active pane selection/reorder and close semantics through DoofusDock's canonical tab/docking transactions. `Ctrl+W`/agent `close_active_tab`, busy tile confirmation, workspace promotion and reset are implemented. Include remaining close-other/right/all commands, focus precedence, accessibility names, narrow overflow and no-window-close guarantees.
5. Add shared semantic UI/agent actions and stable locators for open/select/reorder/close. Add deterministic fixtures for multiple simultaneous sessions, cross-profile duplicate stored IDs, background streaming and stale receipts, draft reuse, close/promotion and failure recovery. Capture a 1440px source-paired screenshot only after source and target have matched session fixtures.

Acceptance: layout revision and persisted pane order/active selection change only through canonical Dock transactions; session ownership and messages never bleed across tabs/profiles; source close/open rules match the pinned implementation; all tab actions work through both UI and semantic agent control; paired source/target functional receipts and Windows screenshots are reviewable. Do not replace this architecture with a separate session-tab vector or treat the visible-pane slice alone as parity.

### Revision 46 — canonical dynamic session-pane foundation

Added profile-scoped stable session-pane identities as DoofusDock `PanelDescriptor`s, including validated session/profile metadata and bounded titles. Opening a pane uses revision-bound `Operation::AddPanel` targeting the canonical workspace node; fronting and closing use `SelectTab` and `ClosePanel`. Profile application preserves open session panes in the workspace tab group and leaves explicitly closed panes closed; reopening uses the current profile's canonical profile transaction. Tests cover duplicate stored IDs across profiles, bounded/control-character validation, identity metadata, profile changes, close/reopen, active tab selection, and persisted layout restoration.

This is the layout foundation only. No UI action creates these panes yet, the renderer does not show a session chat inside each pane, busy-close confirmation is not wired, and per-pane transcript/draft/runtime event ownership is still open. This slice is not user-visible session-tab parity.
### Revision 47 — profile-keyed session chat state and background stream routing

The app now keeps an in-memory chat view cache keyed by `(profile, stored_session_id)`. Route changes save and restore runtime session identity, transcript/page state and composer draft, so equal stored IDs in different profiles remain independent. Resume snapshots hydrate the matching view. Message deltas/completions and tool start/completion events from a non-visible runtime update only the unique matching cached view; when an event omits profile and runtime identity is ambiguous, it is ignored. The cache targets 32 views, evicts least-recently used idle views first, and protects the visible view, streams, pending transcript reads, submissions, interrupts and unresolved approval/clarify prompts. Automation diagnostics expose only the cached view count.

This remains route-level state, not per-pane rendering. The map is in-memory only; views can be recovered from Hermes after app restart. Hidden-session approval/clarify server-request routing and visual chat widgets inside dynamic DoofusDock panes remain open. No user-visible session-tab parity is claimed.

### Revision 48 — visible profile-scoped session panes

Dynamic Hermes session descriptors now render the transcript, history paging controls, approval/clarify cards and composer inside their own DoofusDock panel. Rendering temporarily activates the keyed profile+stored-ID state and restores the primary chat state afterward. Opening an existing session or deep link creates/fronts its canonical Dock tile; new-session creation requests a blank backend session and keeps it unlisted until its first admitted prompt; the same-profile untouched empty tile is reused, while an edited draft gets a fresh tile. Admitted messages update the owning cached transcript and add a newly used session to the sidebar. DoofusDock tab strips expose session-tile close controls; busy tiles require an explicit close confirmation that leaves Hermes running. A dedicated headless fixture can render the session-pane interaction and screenshot at `artifacts/agent-ui/session-pane-current-20261115.png`.

Local tests cover pane rendering and draft isolation across profiles, hidden-session submission receipt routing, sidebar promotion on first admitted message, untouched-tile reuse versus edited-draft separation, close confirmation policy, and canonical/idempotent panel selection. Remaining gaps include reuse of edited blank drafts, resume failure correlation, scroll-position durability, close-other/right/all commands, close-focus precedence across tool zones, narrow overflow, live gateway acceptance, and matched source screenshots. This is a visible behavior slice, not 1:1 session parity.


### Revision 49 — profile-bound background approval and clarification actions

Approval and batch clarification prompts now retain their originating profile alongside the runtime session ID. Incoming requests still fail closed unless that runtime/profile pair resolves to exactly one open session pane; if ownership is ambiguous or conflicts with the connected endpoint profile, the request is rejected. Prompt response actions validate the same unique owner without requiring the pane to be globally active, and approval/clarification RPCs use the prompt's stored profile. Batch clarification lock RPCs use the same scope.

The hidden-pane fixture now verifies both accessible prompt controls and that semantic UI actions reach the gateway-writer boundary for the background pane. This proves app routing in isolation, not an authenticated live response. Remaining tab lifecycle and full parity gates stay open.


### Revision 50 — primary workspace close and promotion

The native close-tab command now follows the pinned Desktop's primary workspace behavior. `Ctrl+W` (Command+W on macOS) and the registered `close_active_tab` agent action share one handler. When a session tile is selected, the handler uses the existing busy-close confirmation. When the primary workspace is selected, it promotes the nearest live session tile from the workspace tab group (following the workspace tab, then wrapping outward); if no tile is stacked there, it promotes an open session tile from another Dock zone. Promotion closes only the tile through a canonical DoofusDock transaction and loads its profile-scoped cached view into the primary chat. With no open tile, an occupied primary chat becomes a clean New session draft; a blank draft or full-page route is unchanged.

Local tests cover profile-preserving promotion, primary reset, selected busy-tab confirmation and agent action registration. The suite validates app behavior and shortcut matching is wired in `draw`; physical Windows keyboard/focus acceptance is still open. This does not complete close-target precedence, terminal/tool-tab closing, secondary chat groups or narrow tab overflow.


### Revision 51 — exact untouched New session reuse

The New session action now follows the pinned `frontUntouchedDraftTab` rules for the surfaces supported by this native workspace. It first fronts the primary New session draft only when that route has no active session, no pending creation, no typed draft, and its selected profile matches the gateway's current default owner. Otherwise it can front the tracked blank session tile only when its Dock pane is still open, the runtime view is known and idle, transcript/message count and composer are empty, the session is unlisted, and the pane owner matches the current profile. If no candidate qualifies, it starts one new blank session creation; repeated clicks during `session.create` stay single-flight. A typed main draft and an edited tile remain intact.

Local tests cover clean-main reuse, typed-main preservation, exact-profile tile reuse and edited-tile non-reuse. Hermes Bot Mode's exact owner-route ladder, attachment-aware drafts and composer debounce flushing do not exist in this native surface and remain outside this slice.


### Revision 52 — correlated session resume errors and retry

Session resume requests now carry a request ID, stored session ID, and profile through the gateway actor and back in the result event. Only the matching pending request can update its owning cached session view; stale results are ignored, and successful snapshots are checked against both session and profile before hydration. Resume errors stay on the originating tile and render an accessible “Couldn't open this session” message with a Retry action. Retry clears that tile's error and issues a fresh correlated request. A gateway disconnect releases pending request ownership so the pane can resume after reconnect; latched errors are cleared on reconnect for automatic recovery.

Local tests cover matching and stale failures, owner-scoped error rendering and retry locator availability, successful profile-scoped hydration with draft preservation, and stale failure after success. `artifacts/agent-ui/session-pane-resume-error-20261115.png` records the normal isolated pane fixture; it does not depict the error state. No authenticated gateway or physical Windows interaction was used. The source's additional authoritative not-found/removal recovery and paired source screenshot remain open; this slice is not full session-tab parity.


### Revision 53 — resume failure takes precedence over cached transcript

A latched resume failure now renders its pane-local error and Retry action even when that cached pane still has transcript messages from an earlier visit. This matches the source tile's failed-open state instead of leaving the user looking at cached conversation with no visible recovery action. The AccessKit test now seeds cached history before delivering the correlated failure. The headless standard-pane screenshot is unchanged and does not depict this error state. Live gateway and source-paired host evidence remain open.


### Revision 54 — close the active session tab in its Dock group

Session-tab close targeting now follows the pinned Desktop's eligible-group ladder: the currently hovered tab group containing the workspace or a session tile, then the last clicked eligible group, then the workspace group. A focused session tile in another Dock group closes through the existing busy-session confirmation and canonical Dock close path, leaving the workspace chat untouched. The registered agent action and Ctrl+W still share the same handler.

Local tests cover hover/focus/workspace target resolution, stale group fallback, and closing a profile-scoped session pane that shares a Files tab group. Physical pointer/keyboard acceptance is not established. Egui keyboard traversal does not yet update the focused-group marker, and generic tool-tab close/visibility-store handoff remains open; this revision therefore closes one source gap without claiming complete close-target precedence.


### Revision 55 — DoofusDock tab context actions

Extend the exact pinned DoofusDock egui renderer tab-strip context API inside the Hermes repository, preserving the pinned crate source and MIT attribution. Add Close tab, Close others, Close tabs to the right, and Close all commands with per-tab enablement. Hermes Native will map those menu receipts to canonical Dock operations, preserve the uncloseable workspace tab, keep session profile ownership, and serialize busy-session close confirmations. Human right-click and semantic UI interaction must use the same menu controls and app handlers.

The directly pinned DoofusDock checkout is dirty in unrelated projects, so it will remain untouched. The implementation will vendor only the unchanged doofusdock-render-egui crate from the exact pinned commit f6eb49b9e488f4e851d8d3abe18e95d296201bba and patch that renderer locally, leaving DoofusDock core/presentation/host crates pinned. Tests will cover menu visibility/counts, menu action mapping, mixed workspace/session tab groups, busy-close confirmation queueing, and profile-preserving canonical close results. This remains a partial tab-menu slice; complete terminal/tool closer synchronization and source-paired Windows interactions remain open.


### Revision 56 — complete pinned-source session tab context actions

The exact pinned `doofusdock-render-egui` crate is now vendored under the Hermes Native workspace with its MIT license, and Cargo patches only that renderer package to the local source. Its existing `tab_strip` API remains compatible; a callback-based `tab_strip_with_context_menu` API exposes the pinned renderer's actual context menu to Hermes. Tabs provide Pin/Unpin, Close tab, Close others, Close tabs to the right, and Close all. Bulk actions target open session panes only and preserve the workspace tab. Idle panes close through canonical Dock transactions; active panes enter the existing serialized confirmation queue. The agent protocol adds `actions.right_click`, emitting real egui secondary-pointer events so the agent opens the same context menu as a person.

Tests verify real secondary-pointer access to the shared Dock menu and discoverable capability reporting. The full package suite, pinned-source validator and all-target build must pass before publication. Direct app tests cover session-only close target ordering, workspace preservation, duplicate filtering and serialized busy-pane close queue advancement. The protocol fixture verifies a real secondary-pointer menu open. Physical Windows menu interaction and source-paired screenshot evidence remain open. This does not complete tab/tool parity or the full 1:1 replacement.


### Revision 57 — modifier-aware agent keyboard input

Extend `actions.keypress` with an optional bounded list of explicit modifiers (`ALT`, `CTRL`, `SHIFT`, `COMMAND`, `META`). The agent injects the same egui modifier/key event path used by the app, returns the normalized modifier receipt, and rejects malformed, duplicate or unsupported values before input. `COMMAND` represents the platform shortcut modifier (Ctrl on Windows/Linux, Command on macOS); `CTRL` remains the physical Control key. An isolated end-to-end test opens a profile-scoped Hermes session tile, invokes `COMMAND+W` through the protocol and verifies the canonical close handler closes that same tile; unsupported modifier rejection is also covered.

This removes one automation limitation, not the broader native keyboard parity gate. Shortcut coverage, focus ownership across tool panes, physical Windows acceptance and source-paired keyboard evidence remain open.


### Revision 58 — source-aligned tab cycling and flat session tabs

Implement the fixed Desktop `session.next` and `session.prev` shortcuts: `Ctrl+Tab` / `Ctrl+PageDown` advance, and `Ctrl+Shift+Tab` / `Ctrl+PageUp` reverse. The target ladder is hovered eligible main/session strip, focused strip, then workspace. The active tab wraps, selects through a canonical `SelectTab` transaction, and restores the selected profile-scoped session route. Keyboard focus on a rendered tab now updates the focused-group marker. The agent modifier-keypress path exercises the same shortcuts.

Opening another session now appends to the existing workspace tab group instead of nesting a new group around the workspace panel. On open, old session tiles left in nested ancestor groups by earlier builds are moved into the workspace tab group with canonical `TabPanel` transactions; other Dock zones are left alone. Tests cover flat group structure, legacy nested layout repair, hover/focus/workspace target choice, wraparound, route identity and both shortcut aliases. When no eligible tab strip exists, the pinned source falls back to its recent-session switcher; that fallback, broader shortcut coverage and physical Windows keyboard acceptance remain open.
### Revision 59 — recent-session switcher fallback

When the fixed-source session cycling shortcuts find no eligible visible tab strip, a quick chord advances immediately through the active profile's unarchived session list. Holding the chord for 220 ms reveals a compact top-center HUD; repeating the chord advances its highlight, releasing Ctrl commits the highlighted profile-scoped session, and Escape or click-away dismisses the HUD. The same egui shortcut, navigation and accessible row handlers are used by a person and the headless UI agent. Read-only agent state exposes whether the switcher is pending/open and its selected index/session IDs.

Headless tests cover quick activation, profile filtering, hold reveal, repeated-step wrap/commit and accessible row selection. `artifacts/agent-ui/recent-session-switcher-20261115.png` plus its sidecar show a distinct synthetic 1440x900 fixture. Captures without actions or fixtures intentionally show the fresh offline New session route. Physical Windows key hold/focus acceptance and paired source screenshots remain open.

### Revision 60 — pinned-source public plugin catalog browse

When Capabilities → Plugins is opened, fetch the pinned Desktop's public `plugins.json` catalog on a dedicated single-flight background worker, without gateway credentials or UI-thread blocking. Parse source catalog fields and search text with the source's fallback and tier+identifier dedupe rules; expose local search, selectable entry details, repository navigation, load/error/retry states and an isolated offline fixture. The visible refresh button and agent `refresh_plugin_catalog` action share the registered handler. Keep the catalog live-feed behavior independent from the downloaded Hermes code snapshot; do not re-pin source to chase upstream changes.

The installed plugin inventory, desktop/agent package halves, merge/provenance, catalog filters/sort/cards, install review and confirmation, update/uninstall/access grants, and Connectors are still open. Parser tests and an offline 1440×900 UI fixture validate this slice only; the live feed was confirmed reachable, but the Rust worker has not yet been proven in a paired installed-Hermes session and no source-paired screenshot exists.

### Revision 61 — live catalog, bounded agent state and Unicode-safe rendering

The live public feed was exercised through `app.action.execute` and the native worker in the isolated stdio agent process. The catalog returns 2,378 entries; the visible UI pages 60 at a time, while `state.get` reports bounded summary data rather than serializing the full feed beyond the protocol's 256 KiB response cap. `ui.wait_for` can advance app frames and observe this app-local worker completion. Windows uses installed CJK, Thai, Indic and multiscript fonts only as final fallbacks behind JetBrains Mono/Fira Code, with tofu fallback for unsupported code points. This prevents multilingual public catalog labels from panicking the agent renderer.

The live agent screenshot `artifacts/agent-ui/plugin-catalog-live-20261115.png` shows the fetched catalog (first visible rows, 2,378 total). The deterministic synthetic fixture remains separate for repeatable tests. This is still only public discovery: installed plugin reconciliation and management, source filters/sorting/card/detail/install flows, paired source screenshots, and physical Windows acceptance remain incomplete.

### Revision 62 — Connectors catalog and account read path

Opening Capabilities → Connectors now requests the pinned Desktop gateway methods `connectors.list` for account-owner state, `connectors.catalog` for descriptions/categories, and `connectors.accounts` for profile-owned accounts through the existing serialized gateway actor. Responses decode into typed rows and apply only to the current correlated request while the Connectors tab is active. The UI adds local search, visible connection state, account aliases/status in each expanded row, refresh, and loading/error handling. A protocol WebSocket fixture verifies the exact method order/params and DTO results; an AccessKit fixture verifies visible state and expanded account details. `artifacts/agent-ui/connectors-readonly-20261115.png` is a synthetic isolated view. Connector authentication/sign-in, local MCP/plugin reconciliation, tools and policy editors, hosted-account operations, and live-profile plus source-paired visual acceptance remain open. This partial read path does not close the Capabilities route or any 1:1 gate.

### Revision 63 — source union and connection-state fallback

The pinned Desktop directory joins the catalog with live list rows so an installed/connected connector remains visible when its slug is absent from the catalog. The native view now renders that union, uses the source's known connector title map plus separator/capitalization fallback, and lets the owning account's status participate in the visible state. The fixture/test cover a connected `unlisted_service` row; `artifacts/agent-ui/connectors-directory-union-20261115.png` is the revised 1440×900 capture. This corrects directory inclusion only. Authentication, local MCP rows, connector details/dialogs, tools/policy, hosted-account operations, live profile behavior, and source-paired Windows acceptance remain open.

### Revision 64 — source-aligned Connectors grouping and search

Derive hosted connector state using the pinned Desktop priority: profile-disabled rows are Off, unconnected rows are Available, and connected rows map active/pending/failed/expired/inactive/revoked/unknown to source-equivalent state labels. Account status takes precedence, with active accounts sorted before newer inactive accounts. The directory offers All/Connected/Available/Off segments when multiple groups exist, derives counts from the name/slug search matches, falls back to All if a selected group disappears, reports matching rows hidden in other groups, and displays state groups in source order with rank/name sorting. The offline fixture covers two Connected, one Available and one Off row, plus description-only search rejection. Local AccessKit tests and a distinct screenshot validate this surface. Card grid layout, hosted/local merging, auth/connect, tools/policy, account workflows, and live/source-paired acceptance remain open.

### Revision 65 — profile-scoped installed Agent Plugins and toggle

The pinned Desktop Plugins page calls `plugins.manage` with `action=list` and the selected profile. Add typed plugin rows and server metadata, filter the rows using the source's hidden built-in prefixes and manageable bundled-key allowlist, and show version/source/status/update information alongside each installed Agent Plugin. A canonical-key checkbox calls `plugins.manage` with `action=toggle`, `key`, `enable`, and profile through the shared serialized gateway actor. Apply only a correlated `{ok:true, plugin}` result whose returned key matches the requested key; use the backend's restart/reload fields for the visible result and fail closed when offline or keyless. The same typed app action serves the checkbox and agent protocol, and bounded automation state reports list/toggle counts/errors. A WebSocket contract fixture covers list, key-based toggle and profile scope; an AccessKit fixture covers visible metadata and the offline disabled toggle. Desktop plugin runtime merging, settings, catalog install/update, local action execution, and live-profile acceptance remain open.

### Revision 66 — profile-scoped Agent Plugin uninstall confirmation

Match the pinned Desktop's `removeAgentPlugin` workflow for manageable `user` and `git` rows: the installed Plugins row exposes an Uninstall button, and the human or agent semantic action opens the same accessible destructive confirmation. Confirm revalidates gateway connectivity, loaded profile, source eligibility and current inventory before sending `plugins.manage` with `action=remove`, the installed plugin name and profile through the serialized actor. A positive `{ok:true}` receipt must correlate to request/name/profile before the local inventory is invalidated and reloaded. Failure preserves the inventory and reports the error; disconnect clears in-flight ownership and surfaces an unknown result for refresh. Tests exercise the exact WebSocket method/params, AccessKit confirmation reachability, app-action discovery, profile fencing and offline checks. Package runtime reconciliation, Desktop halves, install/update flows, and live installed-profile acceptance remain open.

### Revision 67 — source-style plugin package merge and catalog facets

Merge the profile-installed Agent Plugin list into the public Plugins catalog by `catalog_name`, carrying the installed canonical key, source/version, update target/status and search tokens into the catalog row; append installed-only rows. Keep the existing inventory controls and let catalog rows show installed/update state. Add source-normalized trust-tier chips, alphabetic category facets with Other last, common tag counts with selected tags retained, installed-only and updates-only facets, result counts, clear filters, and conditional stars/newest/updated sorting. Tier/category groups combine with AND, selections within a group use OR, and tags use OR as in the pinned catalog query module. Stars preserves source feed order; date sorting places the newest/recently updated first and missing dates last. A unit fixture covers matching/append behavior and combined filters; the headless 1440×900 screenshot records the distinct filtered catalog surface. Live catalog-to-profile matching, package control parity, install/update workflows and source-paired Windows acceptance remain open.

### Revision 68 — reviewed curated Agent Plugin installation

Add catalog-row Install actions and a registered agent action that share one path. The path performs the pinned `plugins.manage inspect` against the selected profile, shows the repository, inspected commit, component types and warnings, and requires an explicit confirmation. Installation sends `catalog_name`, profile and the exact inspected SHA to `plugins.manage install`; insecure/non-Agent sources and pin mismatches fail closed. Correlated install receipts expose activation, missing environment and warnings, then invalidate and refresh the installed inventory. Disconnect during install reports an unknown result and requires inventory refresh before retry. An isolated WebSocket fixture proves inspect→pinned install RPC parameters; AccessKit/UI tests and a distinct synthetic review screenshot validate the surface. This slice handles the Agent Plugin component only: Desktop plugin installation, scan-finding-specific force/review, catalog updates, custom-repository install, actual live-profile use and paired source visual acceptance remain open.

### Revision 69 — Agent Plugin update consent and scan review

Add an Update-to-target control to eligible installed Agent Plugin rows and a shared registered agent action. Issue profile-scoped `plugins.manage action=update` requests. When Hermes returns `consent_required`, show the target pin and bounded capability-delta lines and resubmit only after explicit acceptance using `accept_capabilities=true`. When Hermes returns a scan block, surface severity-sorted findings; only `caution` allows a confirmation that resubmits with `force=true`, while `dangerous` remains non-overridable. Preserve already accepted options across subsequent backend gates, correlate every outcome to name/profile/options, and reload the inventory after applied updates. An isolated WebSocket fixture covers consent → caution → explicit override → applied; AccessKit fixtures cover the caution review and dangerous disabled state. Desktop-half reconciliation, uncertain live update resolution, update-all, paired source visuals and live profile acceptance remain open.

### Revision 70 — profile-scoped automatic Agent Plugin updates

Read and write the pinned Desktop `plugins.manage action=auto_update` setting for the selected profile. Render the Automatic plugin updates checkbox only when the backend returns supported settings; keep it hidden on unsupported/error responses as the pinned Desktop does. The setting includes backend-provided `check_hours`, and the tooltip clarifies that capability widening and caution-scan reviews still require user approval. The human checkbox and registered `set_agent_plugin_auto_update` action share one profile-fenced handler. Correlate read/write responses by request ID and profile, validate interval bounds, preserve the old value when a write fails, disable changes while offline/in-flight, and clear scoped state on disconnect. An isolated WebSocket fixture checks exact read/write parameters and receipts; AccessKit coverage verifies the control is discoverable but disabled offline. Update-all, live profile acceptance and source-paired visual evidence remain open.
Revision 70 implementation note: the downloaded source contract provides check_hours as backend data but specifies no allowed range. Native validates that the receipt is a nonnegative integer and preserves the backend value without a guessed client-side range.
### Revision 71 — profile-scoped Agent Plugin Update all

Implement the pinned Desktop `plugins.manage action=update_all` flow using the selected profile and shared agent/UI action registry. Parse bounded typed result rows (`updated`, `current`, `failed`, `needs_review`), render the visible action and correlated summary, preserve review-required plugins without accepting consent, and invalidate/reload inventory after updates. Fail closed when disconnected, stale-profile, another plugin mutation is active, or an earlier outcome is uncertain. WebSocket fixture verifies exact method/profile and per-row summary; app tests cover offline action and registered action availability. The distinct expanded visual fixture is `artifacts/agent-ui/plugin-update-all-report-20261115.png`. A separate authenticated connection and worker now isolate the ten-minute operation; a concurrency fixture holds update-all while confirming the primary gateway completes a plugin-list RPC. Live-profile and source-paired acceptance remain open.

### Revision 72 — isolate long Agent Plugin RPC from primary gateway

Mint a separate one-use interactive ticket for Agent Plugin Update all, authenticate a dedicated connection against the exact attached Hermes runtime identity, and execute `plugins.manage action=update_all` on its own worker with the source 600-second timeout. Keep UI/agent action correlation and result delivery on the shared event channel while allowing the primary actor to serve other requests. A local two-socket fixture intentionally holds update-all, completes a profile-scoped plugin-list RPC before releasing it, and records the observed latency. The feature suite, default/all-target builds, and fixed-source validator pass. The automated fixture does not replace live-profile handshake, disconnect/recovery, or source-paired acceptance.

### Revision 73 — restore the last closed session tab

Match the pinned Desktop `view.reopenTab` behavior with a bounded in-memory LIFO stack scoped per profile. Closing a selected session tile advances the route to the neighboring selected session or New session while preserving profile scope. Restore through canonical DoofusDock pane reopening and focus, skipping the current primary session and stale descriptors. Bind Ctrl+Shift+T on Windows/Linux and Command+Ctrl+Shift+T on macOS, and expose the same behavior as the registered `restore_closed_session_tab` UI-agent action. Layout/app tests cover profile isolation, LIFO order, focus, route handoff, the shortcut path and registry exposure. Local evidence does not satisfy the remaining source-paired Windows visual and live acceptance gates.

### Revision 74 — transcript find-in-page interaction slice

Implement the pinned Desktop `view.findInPage` interaction for the active native transcript: Ctrl+F on Windows/Linux and Command+F on macOS opens an accessible search bar; matching is case-insensitive across loaded message text and speaker labels, with match count, previous/next, Ctrl/Command+G stepping, Escape close, and message-card highlight plus scroll-to-match. The accessible UI-agent input path exercises open, type, step, and close. This first native slice searches loaded transcript rows only and highlights matching message cards rather than browser-rendered substrings; searching other rendered panes and source-paired visual/interaction acceptance remain open. PAR-0058 stays unaccepted until those gates are met.

### Revision 75 — distinct find-in-page visual evidence

Add a dedicated offline `--transcript-find-fixture` to the one-shot automation runner and capture `artifacts/agent-ui/transcript-find-in-page-20261115.png` at 1440×900. The fixture contains synthetic retry-related turns, opens the search bar with a visible `1/3` count, and selects a matching message card. This produces a reproducible non-default state for visual review; it is evidence of the native UI surface, not a source-matched acceptance screenshot.

### Revision 76 — local transcript timestamps

Implement the pinned Desktop message timestamp display gate as an off-by-default, per-window override with `/timestamps`, `/timestamps on|off|toggle|status`. It is consumed locally before any gateway submission and reports that the override lasts only for the window. Render positive Unix-second message timestamps in local time with three fractional digits; preserve upstream `timelineTimestamp`/`timelineCompletedAt` metadata and capture start/completion boundaries for streamed assistant rows. Roles stay visible as before. Unit tests cover command transitions, invalid timestamps, metadata extraction, millisecond formatting, and event boundaries; the offline screenshot `artifacts/agent-ui/transcript-timestamps-20261115.png` shows two distinct timestamped rows. Persistent `display.timestamps` config initialization, exact locale/date tooltip formatting, tool-group timing, and source-paired Windows acceptance remain open; PAR-0065 remains pending.

### Revision 77 — record partial P0 evidence without closing acceptance

Record `ui-display-local-timestamps-and-message-role` as `partial` in the fixed 565-row UCM inventory, crosswalk, and full capability map, with EV-0016 bound to implementation commit `4d247d7ccbee6f31604923e52fc37a799100aa3d`. Keep PAR-0065 pending because config-backed initialization, exact source tooltip/locale behavior, tool-run timestamps, and source-paired Windows validation remain open. Extend the package validator to accept documented `partial`/`implemented`/`verified` states and typed implementation receipts while still requiring every acceptance row to remain pending until actual review.

### Revision 78 — read the selected Hermes display timestamp setting

Match the pinned Desktop `getHermesConfig(profile)` source path by reading only the `display.timestamps` field from the profile-scoped authenticated `/api/config` endpoint. Keep the command override window-local and authoritative over late config responses; refresh the default when the active profile changes or the gateway reconnects. The HTTP worker validates the loopback origin and ticket, uses the source profile query and bounded JSON reader, and materializes no other config fields. Gateway fixtures cover the scoped request, ticket header and accepted config value forms. Source locale/tooltips, tool-group boundaries and paired Windows acceptance remain open; PAR-0065 stays pending.

### Revision 79 — record config-backed timestamp implementation evidence

Add EV-0017 for the selected-profile authenticated `display.timestamps` read implemented in `cdeffe3b2e2dac737b8c463aea01d19bd73a866c`. Keep the fixed capability `partial` and PAR-0065 pending because locale/tooltips, tool-run timestamps, and source-paired Windows evidence remain incomplete.

### Revision 80 — semantic pointer scrolling for unattended navigation

Extend the opt-in agent UI protocol with bounded `actions.scroll` over a unique accessible role/name or stable test ID. The action moves the pointer to the target bounds center, emits an egui mouse-wheel event in logical points, enforces the current state generation, and returns a structured action receipt. Tests verify that the event changes visible content in a real egui ScrollArea and that empty/oversized deltas are rejected without advancing generation. This improves background navigation but does not add a live native window bridge, physical OS control, or source-paired visual acceptance.

### Revision 81 — exact semantic fill for native text fields

### Revision 82 — initial pinned-source Files tree

Implement the first user-visible Files workflow against Hermes snapshot `8783054ef6cbafd86f10892241436862c1171a66`. Carry the session `cwd` returned by `/api/sessions` into `SessionSummary`; derive the Files root only from the selected stored session and matching profile. Add a dedicated read-only directory worker, lazy folder expansion, folder-first sorting, pinned Desktop transport/build-noise exclusions, manual refresh and explicit folder errors/retry. Root and generation fencing prevents stale results after switching projects or refreshing. Two filesystem tests exercise enumeration and stale-root behavior; the session-list HTTP fixture asserts the cwd round trip; the full feature test suite passes. This closes no parity-matrix row because no source-paired UI, remote filesystem, gitignore/show-ignored, preview-pane or Windows-host acceptance was captured. Those remain open.

### Revision 83 — full feature-suite and agent protocol verification

Run the complete automation-feature target matrix after the Files panel and accessibility crosswalk changes: `cargo fmt --all -- --check`, `cargo test -p hermes-native --all-targets --features agent-automation`, `cargo check -p hermes-native --all-targets --features agent-automation`, and `git diff --check`. The 125 library tests and 11 agent-protocol tests pass; source-paired Files behavior and physical Windows host acceptance remain open.

### Revision 84 — transient text preview panes

Continue the Files slice against the same pinned Hermes SHA. Double-clicking a file opens a DoofusDock preview pane beside the workspace; additional previews become tabs. A dedicated worker reads only regular UTF-8 text files up to 1 MiB; binary, oversized and I/O failures render explicit errors. Preview identities include a stable path hash and the full path metadata is checked before reusing a descriptor. Previews use `PersistencePolicy::Never`, and a persistence projection prunes those transient nodes and records from cloned Dock documents before save. Tests cover preview safety limits, tab grouping, collision-safe path metadata, and absence from persisted layouts. The 1:1 Files row remains open: remote filesystem semantics, `.gitignore` handling, context actions, exact source comparison, and Windows host acceptance have not been established. Agent screenshots must navigate to the intended route/fixture first because each headless run starts a fresh New session app; repeated default screenshots are not evidence for other panes.

### Revision 85 — navigated Files preview screenshot fixture

Add a named, offline `--files-preview-fixture` to the one-shot agent runner. It creates sample project files only under the fresh isolated test profile, attaches a synthetic session profile and working directory, opens the Files pane and a transient README preview through the app's canonical layout API, and waits (bounded at two seconds) for directory/preview worker results before capture. This makes the required route explicit and gives visual review distinct state rather than repeatedly capturing New session. Use a source/build/profile/route-tagged sidecar and inspect the resulting 1440×900 PNG; this proves only the Rust target fixture, not source parity.

### Revision 86 — match fixed-source file preview limits and Markdown default

The pinned `preview-file.tsx` sets `TEXT_PREVIEW_MAX_BYTES` to 512 KiB, renders Markdown as its default view, and offers a deliberate Preview anyway action for binary or oversized files. Update Hermes Native to the same default limit and Markdown treatment; Preview anyway reads at most 512 KiB and marks truncation rather than loading an unbounded file. Cover regular text, binary refusal/override, oversized refusal/forced truncation, and preserve worker isolation. This remains only a first preview mode: source image/PDF/HTML modes, diff/edit workflows, source styling, and side-by-side acceptance are open.

### Revision 87 — make the Files preview fixture readable at target viewport

Capture review found the synthetic temporary absolute path consumed and clipped the narrow preview and Files headers, and the Markdown viewer's first glyph touched the panel boundary. Use the file name as the preview pane title, remove the redundant full path line, inset preview content, and render the project folder basename with the full path available on hover. Recapture a distinct 1440×900 image with a sidecar bound to the exact source SHA, target commit and binary/image hashes. This remains target-only visual evidence.

### Revision 88 — syntax-highlight recognized source previews

The pinned file preview uses Shiki for recognized source types. For UTF-8 source text, map the existing extension language and render a CommonMark fenced block through the cached syntax-highlighting renderer; choose a safe tilde/backtick fence that cannot terminate on file content, and fall back to bounded plain monospace for pathological fence-only inputs. The Files fixture now opens a small Rust source file so the non-default screenshot demonstrates a source-code preview. This is first syntax-highlight coverage; source line virtualization/numbers, image/PDF/HTML media and source-paired screenshots remain open.

### Revision 89 — bounded raster image previews

Match the pinned Desktop image path for BMP, GIF, JPEG, PNG and WebP files. Read and decode off the UI thread, reject files over 16 MiB and decoded images above 64 megapixels, then display through a cached egui texture. The isolated `--image-preview-fixture` creates a synthetic PNG and captures a visibly distinct image pane. Tests verify pixel decoding and the encoded-size refusal. SVG, PDF, HTML, full source size behavior, source-paired comparison and native Windows acceptance remain open; PAR-0105 remains pending.

### Revision 90 — SVG preview rendering

Extend the fixed-source image formats to SVG. Parse with `usvg::Tree::from_data_nested` so external image references are ignored, render on the existing image worker, and enforce a 16 MiB input, 16,384-pixel edge and 64-megapixel canvas bound before allocation. Test rendered SVG pixel output, malformed-document errors, and that an external `file:` image reference does not prevent local vector rendering. PDF/HTML, full source comparison, source-paired visuals and native Windows acceptance remain open; PAR-0105 remains pending.

### Revision 91 — PDF page preview and navigation

Match the pinned preview's supported PDF path with a bundled, license-preserving PDFium 8125 Windows x64 runtime. Bind PDFium once inside the read worker with the matching API, cap input at 16 MiB and rendered page output at 1280×1800, and expose Previous/Next controls that request only the selected page. The two-page fixture exercises navigation through the same accessible Next page button and records both visible page states. PDF continuous-scroll/zoom parity, non-Windows runtimes, HTML, exact source visuals and source-paired Windows acceptance remain open; PAR-0107 remains pending.

Add `actions.fill` for accessible single- and multiline-text inputs. It validates a unique semantic locator, enabled state, payload length and current UI generation, then sends AccessKit `SetValue` through egui to replace the complete field value (including clearing it). Tests prove fill, replacement, clearing, and the structured action receipt. This complements typed keystrokes while preserving the normal widget path.

### Revision 92 — pinned-source `.gitignore` filtering and project reveal

Match the downloaded Desktop's Files filtering with local Git repository discovery, ancestor and nested `.gitignore` rules, negation support, nested-repository boundary preservation, the exact always-excluded/reveal-floor filename sets, and a per-project persisted “Show gitignored files” preference. The native icon control uses the upstream's compact eye affordance and remains accessible by its show/hide label; refreshing after a filter change reloads expanded directories and stale generations are fenced. Add isolated repository fixtures, persistence and filtering tests, and an agent-click screenshot showing the ignored file become visible. Full native feature tests and checks pass. Remote filesystem scope, HTML preview, richer file actions, full Git-ignore cache lifecycle, source-paired screenshot review, and installed Windows acceptance remain open; no parity row closes from synthetic target-only evidence.

### Revision 93 — continuous PDF page stack and zoom

Match the pinned Files preview's Chromium PDF document behavior more closely by laying all pages into one vertical scroll surface, fitting each page to the pane width by default, tracking the leading visible page, and providing accessible page jumps and 50–300% zoom. Read page dimensions with the PDFium worker, render only visible and nearby pages, and cap the raster cache at eight pages. Preserve the page-at-a-time worker boundary and 16 MiB input limit. Add a six-page isolated automation fixture; navigate several pages and zoom through accessible controls, then capture the distinct scrolled state. Source still provides Chromium's richer native PDF toolbar/text selection/search and this native viewer does not yet match those controls; Windows x64, source-paired visuals and installed-host acceptance remain open.

### Revision 94 — HTML source and rendered preview modes

Match the pinned `preview-pane.tsx` local HTML path with selectable Source and Preview modes. Keep the default in syntax-highlighted source mode; lazily create a Windows WebView2 child from pinned Wry 0.57.2 only when Preview is selected, position it in the active Dock preview bounds, hide it on frames without the preview, and load the canonical local file URL so relative resources and page scripts work. Block non-file navigation and expose an accessible retry when WebView2 initialization fails. Add an HTML fixture and semantic mode-switch capture. Validation must include the all-target feature tests/check, path escaping, AccessKit mode selection, and a later native-window smoke proving the rendered DOM and relative assets; the headless runner cannot prove WebView2 rendering.

### Revision 95 — native WebView2 file URL and relative asset smoke

Normalize Windows extended-length canonical paths before forming local file URLs, including drive and UNC forms. Restrict top-level navigation to `about:blank` or the exact selected HTML document while permitting relative subresource loading. Run a standalone native Wry child-WebView smoke on an isolated Windows desktop; require the HTML `onload` script to observe the 16-pixel relative SVG and report that title through WebView2. The successful smoke validates Wry/WebView2, local URL loading, JavaScript and relative-resource resolution. It does not yet prove the Hermes Files pane's live Dock bounds, hide/reopen behavior, or source-paired Windows visuals; keep those acceptance items open.

### Revision 96 — exact HTML navigation allowlist

Bind top-level navigation to the canonical URL of the active HTML preview. Keep `about:blank` available for initial WebView2 setup, allow the selected document itself, and deny navigation to other local files or remote origins without blocking relative images and other subresources. Add explicit allow/deny cases for the selected document, another file, and an HTTPS URL. Re-run the native WebView2 relative-asset smoke and all-target Windows feature tests. Actual Files-pane docking geometry, visibility transitions and source-paired acceptance remain open.

### Revision 97 — Hermes Files-pane native lifecycle smoke

Launch Hermes Native itself on a separate Windows desktop with a fresh isolated profile and local HTML project fixture, with the Hermes gateway disabled. Require the real Files preview pane to load its local HTML, execute JavaScript, and resolve the relative 16×16 SVG; inspect the child WebView's active path, visible state, and non-zero Dock bounds. Leave rendered mode and verify the child hides, then restore it and verify the same document is visible again. This does not replace matched fixed-source screenshots, other preview formats, external navigation behavior, or the remaining 499-row acceptance.

### Revision 98 — background capture of the rendered HTML child

Capture the Hermes native HWND with Win32 `PrintWindow` after the actual Files preview returns to its rendered state; validate and atomically save the PNG beside its JSON lifecycle receipt. The captured WebView child clearly shows the distinct HTML document. Windows did not include the parent's OpenGL-rendered shell in the PrintWindow result, so preserve the raw capture, separately label the cropped child image, and leave full-window visual parity to a renderer-aware screenshot path. Do not treat this target-only fixture as source-paired acceptance.

### Revision 99 — full Hermes viewport capture from egui

Use egui's screenshot callback to capture the Hermes native renderer framebuffer on the isolated desktop, including the application shell and the navigated Files/HTML Preview layout, without foregrounding the window. Validate and atomically save the PNG and bind it to its JSON lifecycle receipt. The WebView2 child is a separate native HWND and is not present in the egui framebuffer; pair the full-shell screenshot with the separately labeled child-WebView capture from Revision 98. Keep both artifacts target-only until matched fixed-source evidence is reviewed.

The session-pane archived-view capture at `artifacts/agent-ui/session-pane-archived-view-20261115.png` follows the semantic click for `Show archived sessions` and displays the archived view offline/unavailable state. Its sidecar binds the action receipt and image hash and proves it differs from the unchanged pane fixture. This remains target-only evidence; source pairing and live-gateway behavior remain open.

### Revision 100 — pinned-source first-run evidence

Build and run the onboarding E2E from the exact archived Hermes commit `8783054ef6cbafd86f10892241436862c1171a66`, with a temporary no-provider profile and Electron on an isolated Windows desktop. Capture the source UI at 1220×800 CSS pixels and capture the native default launch at the same logical size. Source asserts `Set up Hermes Desktop`, `Connect to existing Hermes`, and `Install Hermes locally`; native currently presents a `Welcome to Hermes` empty-session state with connect/install buttons in a different layout. Preserve both captures as gap evidence only; do not accept any parity row until the same state transition and rendered outcome are paired.

### Revision 101 — native first-run setup surface

Add the pinned-source setup title, description, side-by-side choice cards and remote URL form to the native shell. Show it after initial gateway discovery fails on the New session route. Make Install, Test and Apply expose clear incomplete-flow errors instead of fake successes; do not start installers or remote requests without the source-compatible adapters. An isolated egui_kittest fixture verifies both choice transitions and captures a distinct 1220×800 target PNG with SHA-bound metadata. The source card still uses real Electron remote configuration/authentication and a local bootstrap state machine, so neither flow is parity-complete. The install location is not guessed; PAR-0001 and the 499-row matrix remain pending.

### Revision 102 — agent-addressable onboarding fixture

Add `--first-run-setup-fixture` to the isolated one-shot agent runner so setup states are intentionally reachable without opening a window, starting Hermes, or borrowing the installed profile. Add role-qualified `--type-role` for ambiguous accessible names, and make text actions focus their actual input before sending text. Verify the Connect → Gateway URL → remote setup path and the explicit Test error using a synthetic URL with no network request. Add setup booleans to bounded diagnostics; do not expose entered URLs. Capture the first-run and remote setup states as separate target-only artifacts. This makes evidence repeatable but leaves remote and local setup behaviors incomplete.

### Revision 103 — source-sized first-run layout captures

Refine the native setup modal's outer geometry to the pinned source capture at 1220×800, then regenerate three semantic target captures: setup choices, remote URL form, and the explicit unsupported Test result. Keep the screenshots bound to the source snapshot, DoofusDock revision, current source hashes, and JSON sidecars. The choice cards still lack the source globe/monitor icons; the remote and local setup flows remain unimplemented; this visual refinement does not close any of the 499 acceptance rows.

### Revision 104 — preserve both remote action controls

Render the Test and Apply controls independently so clicking Apply does not short-circuit construction of the Test widget for that frame. Extend the isolated AccessKit onboarding test to require Test connection after the Apply action, then rerun the complete all-features test suite and recapture all three semantic states against the resulting source hashes. This covers widget presence only; it does not implement remote testing or application.

### Revision 105 — source-gated remote setup actions

Disable Test for an empty or malformed gateway URL, enable it only for a minimally valid HTTP(S) URL, and leave Apply disabled because this Rust client cannot create the source-required successful test receipt yet. Add AccessKit checks for both disabled states and Test enablement with a synthetic endpoint, plus URL acceptance/rejection cases. Recapture setup, remote form and unsupported Test result; no URL is sent over the network. The actual source probe/auth/config persistence and local bootstrap are still open, so PAR-0001 remains pending.

### Revision 106 — validate remote authority and port

Tighten the setup URL gate to reject malformed ports, unbracketed/malformed IPv6, invalid IPv6 literals, credentials in the authority, and invalid host characters, while accepting HTTP(S), localhost, regular DNS names and bracketed IPv6. Add negative cases to the URL validator test, rerun all feature tests, and refresh source-hash-bound states. This is input gating only; the source probe still requires a standards-compliant URL parser and the real remote connection/test pipeline.

### Revision 107 — explicit semantic tree locator state

Extend each `ui.tree` node with `visible`, `enabled` and `parent_id`, retaining AccessKit IDs, role/name, stable test IDs, disabled/focused state, nullable bounds and nested children. Define visible as not AccessKit-hidden with positive-area bounds, and enabled as the inverse of disabled. Test a stable route node's state/bounds and resolve its parent back to the child list, then exercise the actual inherited-stdio protocol to read the tree without opening a native window or starting Hermes. This completes the semantic tree data contract only; the isolated background native window and OS-level UI control remain open.

### Revision 108 — provenance-bound stdio captures

Extend `screenshots.capture` to publish a PNG and same-stem JSON sidecar as one rollback-safe artifact bundle. Preserve the existing capture metadata convention and record the fixed source pins, target source revision and dirty state, executable/image hashes, timestamp/request ID, route and state generation, isolated profile/fixture, viewport pixel dimensions and scale factor, prior action receipts, and the headless DPI limitation. Add a protocol-level regression test that opens the written artifact and validates the sidecar against the response and image bytes. This completes reviewable headless capture provenance; a native background window, physical DPI and source-paired Windows screenshots remain acceptance requirements.

### Revision 109 — Playwright-shaped JavaScript client

Add a dependency-free Node-compatible client that launches the isolated Rust stdio runner and exposes semantic role/name and test-ID locators, user-equivalent actions, state/tree/diagnostic reads and screenshot capture. Serialize mutations with expected-generation tracking, keep timed-out mutation outcomes unknown without replay, and provide explicit process close. Validate the client with Node's test runner and a real Rust child-process navigation/screenshot/hash smoke. Bun compatibility is intended through its Node APIs but remains unverified in this environment because Bun is not installed. This provides an ergonomic headless control API, not native window or OS UI Automation.

### Revision 110 — off-screen native preview lifecycle and foreground proof

Run the actual Hermes Native Files/HTML Preview surface in a visible but off-screen, non-activating Windows window on the normal display desktop. Record the foreground process IDs before and after and fail if the smoke process becomes foreground. Preserve write-once screenshot and JSON output, with renderer capture, HTML/JavaScript/relative-SVG load, child WebView bounds, and hide/reopen checks. The separate-desktop experiment could not create a matching OpenGL config, so it is not the background host strategy. This smoke proves one isolated native lifecycle and no activation during the run; it does not provide native-window actions, full desktop UIA control, installed-Hermes/live-gateway acceptance, or source-paired parity. The egui framebuffer omits the WebView2 child and this fixed fixture may reproduce an earlier shell screenshot; use the labeled child capture for visible document pixels.

**Acceptance status snapshot (2026-11-16):** 0 of 499 in-scope fixed-source rows accepted. The matrix contains 565 pending rows total: 499 in-scope stock Hermes Desktop requirements and 66 excluded research rows. This is an acceptance count, not an estimate of partial implementation effort; no overall implementation percentage is maintained.

### Revision 111 — isolated native accessibility inspection

Add a Windows-only `hermes-automation --native-window` launch mode for the actual HermesNativeApp, with a temporary profile, gateway disabled, off-screen viewport and `WS_EX_NOACTIVATE`. Validate that Windows UI Automation can read its real window and accessible control tree without changing the foreground process. UIA mutations are not safe for this background mode: a TogglePattern route action focused the window despite the no-activate style, and direct window pointer-message injection did not navigate. Keep native inspection read-only until a process-local semantic action channel can send the same generation-checked UI events/handlers without activating the window. Do not claim the existing Playwright-shaped headless client controls this native window; native screenshot requests and UI state sharing remain open.

### Revision 112 — native background action and renderer channel

Extend the Windows-only `--native-window` host with inherited NDJSON control while preserving the off-screen `WS_EX_NOACTIVATE` window, temporary profile and gateway-disabled constructor. Add `state.get`, `app.actions.list`, generation-checked `app.action.execute` over `RegisteredUiAction`, asynchronous renderer `screenshot.capture` with PNG signature/12 MiB validation, base64 bytes, SHA-256, pixel/logical viewport dimensions and scale, and `protocol.close`. Move synthetic events to eframe's `raw_input_hook`, wake frames for incoming pipe requests, and close only after acknowledging the protocol request. Run the actual process headlessly, navigate from `/` to `/capabilities` through the same app handler as the sidebar, verify before/after route receipts, capture the distinct Skills empty state, compare PNG digest, and verify the foreground owner is unchanged. This is offline target-only evidence, not a semantic native click, live-gateway result or source-paired parity receipt. Synthetic pointer delivery is marked unverified for target effect. Full native UIA locator bridge, click/type/key actions, source-paired images and OS-DPI acceptance remain open; the 499 in-scope parity count remains 0/499.

### Revision 113 — native window diagnostic snapshots

Reuse `HermesNativeApp::automation_state` from the headless semantic protocol in native-window `state.get`; preserve the compact route summary while adding layout/profile, visible pane flags, gateway/session counts and chat lifecycle metadata. Add `diagnostics.bundle` with protocol/process/window isolation facts. Return before/after app snapshots with typed action receipts so agents can verify more than that a handler returned success. Preserve the offline temporary-profile and gateway-disabled boundaries and do not expose transcript contents or credentials. Validate through the actual `--native-window --stdio` process, checking that layout/pane snapshot is present, a route action updates both route and generation, and diagnostics identify the isolated native window. This advances agent inspection/debugging but does not supply native semantic locators, reliable generic clicks, live gateway acceptance or source-paired parity evidence.

### Revision 114 — verify native diagnostic action receipts

Build and run the actual Windows `--native-window --stdio` process. Assert that `state.get` contains the DoofusDock document, active layout profile, pane flags, gateway and chat lifecycle summary; that `diagnostics.bundle` identifies the off-screen native window with the gateway disabled; and that a typed Navigate action returns before/after compact routes plus detailed snapshots with generation 0→1. Confirm post-action route includes the selected `?tab=skills` query, protocol close exits 0, and the foreground PID stays unchanged. The first verifier attempt incorrectly expected the full snapshot route to omit the query; the app state was correct, and a corrected assertion passed. This does not accept any of the 499 source-paired requirements.

### Revision 115 — remove the prototype-only shell label

Remove `Hermes Desktop · native Rust shell` from the pane-control bar. This string is absent from the pinned Hermes Desktop UI and is clipped at the right edge of the supplied 2160×1350 screenshot. Preserve the source-visible Review, Files and Terminal controls. Validate the feature-gated app build and inspect the headless semantic tree for the three controls and absence of the development label. Do not create another default-route image for this text-only correction; source-paired 1:1 acceptance remains pending.

### Revision 116 — verify the pane bar against the semantic tree

Run the rebuilt app through the inherited-stdio semantic protocol, query `ui.tree`, and verify that Review, Files and Terminal remain visible buttons while the prototype label is absent. Close the runner through `protocol.close` and require clean process exit with no stderr. Formatting, all-target feature check, and feature binary build pass. No screenshot is generated for this correction. The source-paired parity matrix remains unchanged.

### Revision 117 — fail closed on unverified native pointer input

Change native-window `ui.click` from a successful receipt to `failed` / `target_effect_unverified` when the process can only prove it dispatched pointer events. Return `input_dispatched`, coordinates and the advanced generation so callers know an action may have occurred; require a fresh `state.get` before any retry. Prefer the typed `app.action.execute` path for registered controls. Validate the actual off-screen process returns the explicit error, route state remains queryable, close is clean and foreground PID is unchanged. This prevents false action success but does not implement native semantic locators or complete any source-parity row.

### Revision 118 — verify fail-closed pointer receipts

Build and run the actual native-window process; send one bounded synthetic pointer probe over an empty area, assert the response is `failed` with `target_effect_unverified`, `input_dispatched: true`, and generation 1; reread state before closing and verify route remains `/`. Confirm protocol close exit 0, no stderr and unchanged foreground PID. The probe is deliberately not retried and no screenshot is captured from this unchanged route.

### Revision 119 — expose native semantic tree reads

Add a read-only `ui.tree` method to the actual off-screen Windows native process. Query Windows UI Automation on a worker thread so the app message loop remains available; hide the helper process, bound it to three seconds, cap the tree to 256 controls/depth 16, omit editable values and text-role content, and return hierarchy, role, bounded accessible names, automation IDs, enabled/offscreen/focused state and bounds. Verify tree reads on `/` and `/capabilities` around a typed navigation action, clean close, and unchanged foreground PID. This adds locator discovery only; native generic locator actions and source-paired parity remain open.

### Revision 120 — verified native semantic locator actions

Add `ui.action` to the actual off-screen Windows process. Resolve exactly one native control from the complete `ui.tree` snapshot at the current generation, then dispatch AccessKit `Click`, `Focus`, `SetValue`, or `ReplaceSelectedText` through egui without OS activation. Confirm click by the widget response; focus by egui memory; full-field set by a matching value-change event; selected-text replacement by a changed value event. Do not include entered text in receipts. Re-query the UIA tree after each state change; reject stale, truncated, missing, ambiguous, disabled, unsupported and malformed requests. Increase the async tree worker limit to eight seconds for populated routes. Validate the real process with search-field editing, Capabilities navigation, stale-action rejection, clean close, and monitoring that never sees the Hermes process as foreground. UIA's native focus flag is not a proxy for egui's focus state. This milestone enables a subset of native user-equivalent controls only; keyboard, menus, drag/drop, client integration, live gateway behavior and pinned-source parity remain open.

### Revision 121 — source command palette foundation

Implement the pinned Desktop's Ctrl/Cmd+K and Ctrl/Cmd+P command-palette entry points as an accessible, centered, non-dimming native HUD. Add query filtering and keyboard navigation using the app's registered navigation/layout actions, expose open/selection state in the automation snapshot, and verify open → search → select → navigate plus Escape dismissal. The current result list and substring/AND ranking are a usable foundation, not complete source parity: settings-scoped search, all source/contributed commands, source fuzzy ranking, new-window context, matched visual evidence, and Windows physical keyboard acceptance remain open. Do not advance the 499-row acceptance count.
### Revision 122 — pinned command-palette ranking parity

Match the fixed Desktop palette ranking in `scoreItem`: all query terms must exist across label/keywords; rank exact label, label prefix, whole label word, label word prefix, label substring, scattered all-label terms, then keyword-only matches, preserving source order for ties. Use the pinned source's trim/lowercase normalization and Unicode alphanumeric word boundaries. Tests cover each rank tier, AND rejection, keyword-only and empty queries. The native palette still lacks contributed command groups, source-backed sessions/projects/settings/appearance pickers, nested pages, match highlighting, and the source-specific settings search hand-off; PAR-0025 remains pending.
### Revision 123 — complete supported Go to route list

Expand the root `Go to` group to the pinned Desktop order for native-supported destinations: New session, Settings, Capabilities, Messaging, Artifacts, Scheduled jobs, Profiles, Agents, and Star map. Mirror the source keywords for Capabilities, Scheduled jobs and Star map. A single test checks ordering and dispatches every route through the shared registered action handler, asserting the resulting route. New-window opening is omitted because the current native host has no equivalent action; source-provided dynamic sessions/projects, contributed commands, command-center actions, appearance/settings pages and paired visual/physical acceptance remain open. PAR-0025 remains pending.
### Revision 124 — query cached session records in the palette

When a search is present, add source-shaped Pinned, Sessions and Archived chats results from the app's existing session inventories. Search title, preview, session ID and profile metadata with the same score/AND matcher, and dispatch through `OpenSession` with the session's profile. Recognize the pinned Desktop's `YYYYMMDD_HHMMSS_abcdef` ID format and expose a direct session jump even when that session is outside the cached list. Validation seeds live/pinned/archived rows, searches their preview text, exercises the direct-ID result, and opens the matching session. Limitation: this native slice searches loaded records; it does not perform the source palette's fresh all-profile 200-row session and archived-session fetches or preserve pin ordering from the separate pin store. PAR-0025 remains pending.
### Revision 125 — refresh palette sessions from all profiles

On palette open, request the pinned Desktop's first 200 recent active-profile-session records across all profiles (`min_messages=1`, `archived=exclude`, `order=recent`, `profile=all`) through the verified native HTTP ticket; refresh archived records through the existing all-profile path and expose only its first 200 recent rows in palette search. Use a request-ID fence, retain cached results during refresh, re-request on open, and retry the palette fetch after initial session connection if the palette opened offline. Fill missing session profile ownership from the active gateway profile as the source does; overlay local title/pin/unread/archive state from known live rows. Automation state reports bounded result-count/pending/error flags. HTTP fixture validates exact URL, ticket, field mapping and owner fallback; app fixture validates the searchable groups and profile-scoped open action. Remaining gap: local ordered pin IDs and live authenticated source-paired behavior are not verified, so PAR-0025 remains pending.
### Revision 126 — persist connection-scoped pinned session order

Store a bounded list of pinned session IDs per gateway scope in the existing atomically written `ui-preferences.json`. The key uses the verified API origin plus gateway instance ID and deliberately excludes profile so gateway-wide pins retain order across profile switches; separate gateway instances cannot share the order. Successful pin receipts append IDs, successful unpins and archives remove them. Palette Pinned results resolve local IDs first, then append server-flagged pins in the fetched API order; non-pinned rows exclude all resolved pins. The test persists order across reload, checks two gateway scopes, unpins, and verifies palette order. Remaining gap: drag-based manual reorder, optimistic archive/pin synchronization and exact stable source base-URL key mapping are not implemented/verified, so PAR-0025 remains pending.

### Revision 127 — reorder pinned sidebar sessions

Render active pinned sessions in a saved-order sidebar group before recent sessions. Add a dedicated accessible drag handle to each pinned row; release over another pinned row reorders the visible IDs through the existing atomic preference store. Keep unresolved saved IDs in their prior slots, and append server-flagged pins when they first appear in a reorder. A gateway-scope and saved-order snapshot cancels stale drags before commit. Searches and archived sessions do not expose reorder handles. App and preference tests cover local/server pin grouping, persisted drag order, preservation of unloaded pins and cancellation after a concurrent pin update. The source snapshot's exact side-by-side visual, physical Windows pointer acceptance, remote scope equivalence and authenticated gateway behavior remain open, so PAR-0075 is not accepted.

### Revision 128 — date groups and manual ordering for recent sessions

Port the pinned Desktop's recent-session head-run cutoff, local 4 a.m. day boundary, coarse calendar buckets and locale week start. Persist a manual recent-session order per gateway and active profile, apply it only inside each date group, and expose accessible pointer handles only in the unfiltered active single-profile view. Keep date groups in recency order; reject cross-group drops and cancel a pending drag if its gateway/profile, saved order, view or group membership changes. Add a headless fixture showing six synthetic rows in two date ranges beside a session transcript. Verify the actual egui drag through the agent protocol, same-group persistence, cross-group rejection, fresh-row reconciliation, calendar boundaries and stale-order cancellation. Source-paired Windows visuals/physical input, authenticated gateway behavior and the other source sidebar modes remain pending; PAR-0076 is not accepted.

### Revision 129 — per-session color appearance

Add the pinned Desktop's 12 evenly spaced HSL swatches to each session row's Appearance submenu, render the chosen swatch beside its row, persist a local session-color override, and support clearing the override. Validate the saved value against the exact palette and bound IDs/counts. Exercise open-menu → select → preference readback → reopen → clear through the actual headless egui semantic protocol; separately verify preference reload and rejection of invalid values. PAR-0078 remains pending: native color keys currently use the stored session ID because the gateway summary does not yet carry the upstream `_lineage_root_id`, clearing returns to neutral because project-color inheritance is not implemented, and matched source/native Windows visuals plus authenticated behavior are still open.

### Revision 130 — durable compression-lineage color keys

Port `_lineage_root_id` from the pinned REST session-list rows through `SessionListRow` and `SessionSummary`, including all-profile and archived session reads; keep the `lineage_root` value from full-history search results when synthesizing rows. Resolve a color key as lineage root or stored ID, matching upstream `sessionPinId`, for both display and set/clear actions. Exercise session-list decoding and the actual semantic color menu with a fixture whose visible ID differs from its durable root; assert the preference is stored and cleared only under the root key. Project-color fallback and source-paired Windows/live acceptance remain open, so PAR-0078 is still pending.

### Revision 131 — inherit profile-scoped project colors

Request the pinned Desktop's profile-scoped `projects.tree` over the authenticated gateway socket for each profile represented by visible sessions. Resolve row ownership from the tree's authoritative `sessionIds`, with preview and hydrated lane-row fallbacks matching `projectOwnerBySessionId`; use the owning project's color only after a session's local durable-ID override. Decode the pinned source HSL swatches and legacy six-digit hex colors, leaving uncolored/unknown projects neutral. Fence responses by profile and request ID; refresh after connection and session-list updates, and retain cached colors only while disconnected. Tests cover tree rows, project color lookup formats, explicit override precedence and neutral fallback. PAR-0078 remains pending because source-paired Windows visuals and authenticated live behavior acceptance have not been captured.

### Revision 132 — fence project-color refresh failures

Verify the project-color receipt lifecycle against stale, denied and fresh profile-scoped results. Ignore stale request IDs without removing the current pending request or changing cached colors; on a matching error, clear only that request and keep the last known good profile cache; on a matching success, replace only that profile's rows and mark the profile loaded. Add an app-level test covering cache preservation, profile isolation, stale receipt rejection and successful replacement. PAR-0078 remains pending source-paired Windows and authenticated live acceptance.

### Revision 133 — native off-screen keyboard dispatch

Add `ui.keypress` to the actual off-screen native window protocol. Parse the same bounded egui key/modifier vocabulary as the headless protocol, require the current state generation, dispatch a press/release pair through `RawInput` without activating the OS window, then advance generation and invalidate the UIA tree. Return `target_effect_unverified` and require a fresh `state.get` before retry. Validate the actual process by Ctrl+P opening and Escape closing the command palette, assert the fail-closed receipts and clean close. Native selectors, menus, drag/drop, HermesPage integration, live gateway access and source-paired parity remain open; this does not change the 0/499 acceptance count.

### Revision 134 — connect HermesPage to the native window

Add `HermesPage.launchNative()` for the Windows `hermes-native-window/1` process. Normalize bounded UIA nodes into window-relative locator trees, then route exact locator click/fill/type, state reads, fail-closed keypress with state verification, and renderer screenshot buffers over the native protocol. Validate with client-level fixtures and a real Windows process that locates and clicks Capabilities, confirms `/capabilities`, opens/closes the command palette through Ctrl+P/Escape, captures and validates the PNG signature/hash, and closes cleanly. Native select, scroll and drag remain open; the protocol still uses an offline temporary profile, so no live gateway or source-parity acceptance is claimed.

### Revision 135 — select native ComboBox options

Make the Windows UIA tree tolerate non-finite popup rectangles by surfacing `bounds_valid:false` and emitting a zero-area rectangle for that node. Implement `HermesPage.selectOption()` for native ComboBox controls: open or reuse the current popup, require one exact clickable menu label scoped beneath the ComboBox and unique across the window, click through the generation-fenced native action, verify Interface mode/Layout profile state when exposed, and dismiss any remaining popup with Escape. Validate actual native selection of Simple/Advanced and Basic/Default plus state readback, and keep the Hermes profile temporary and gateway disabled. Native scroll/drag, live gateway and source-paired parity remain open.
### Revision 136 — wheel scrolling on dense native views

Expose native wheel input at an explicit logical viewport point through `ui.wheel` and `HermesPage.wheelAt({x, y, deltaX, deltaY})`. Validate finite coordinates/deltas, the 1440×900 logical viewport, bounded non-zero deltas, and the current state generation; dispatch through egui without activating the window; invalidate the prior locator tree and require state or screenshot inspection after the fail-closed `target_effect_unverified` receipt. Keep `ui.scroll` as the exact-locator option when a complete UIA snapshot is available. The real off-screen Plugins route loaded 2,379 entries; a wheel at logical (900,700) changed the renderer SHA-256 and visibly moved different catalog cards into view. Dense-route UIA traversal still exceeded its eight-second bound, so locator scroll on that route remains open. Native drag/drop, live gateway and pinned-source acceptance remain open; the acceptance matrix remains 0/499.

### Revision 137 — unambiguous parity status reporting

Report parity progress as the accepted in-scope requirement count, separately from implementation features. Remove the `0%` label because it describes only accepted parity rows and has been confused with overall engineering completeness; no aggregate implementation percentage is maintained without a defined denominator and evidence. Keep the fixed 499-row acceptance scope, all pending statuses, and the full replacement objective unchanged.

### Revision 138 — first-run remote gateway discovery

Port the pinned Desktop's credential-free remote auth-mode discovery into the first-run form. Normalize HTTP(S) base URLs, debounce URL edits by 500 ms, fetch public `/api/status`, and best-effort fetch `/api/auth/providers` when OAuth is required. Bound requests to eight seconds and 512 KiB, disable redirects, keep work off the UI thread, discard stale request results, and render reachability/auth mode/provider/version. Validate scheme-less URL normalization, invalid host/scheme rejection, a local HTTP fixture proving no auth headers are sent, and visible OAuth provider state in egui. Keep PAR-0001 pending: token/OAuth sign-in, authenticated HTTP+WebSocket test, remote config/apply/persistence, and local bootstrap lifecycle remain incomplete.

### Revision 139 — token-authenticated first-run connection test

Add a masked token input for gateways discovered in token mode. Keep the UI token in zeroizing storage, clear it when the URL changes or the form closes, and pass a zeroizing copy to the isolated worker. Mirror the pinned Desktop's real test with authenticated `GET /api/status` (`X-Hermes-Session-Token`) followed by the separate `/api/ws?token=...` WebSocket handshake; the result is successful only after both legs pass. Bound the HTTP request and response, disable redirects, reject empty/control-character/oversized secrets, run off the UI thread, fence stale URL/token results, and expose only pending/pass/error diagnostics. Local fixtures verify both transport legs and secret placement; the egui harness verifies masked token input and Test gating. Keep PAR-0001 pending: OAuth login, exact-payload test receipt/invalidation, Apply/config persistence, remote runtime attachment, and local bootstrap remain open.

### Revision 140 — native OAuth PKCE sign-in and test

Port the pinned Desktop's RFC 8252 gateway-brokered PKCE flow for gateways that advertise `native_pkce`: create a 32-byte verifier/S256 challenge and independent state, bind a loopback callback only on 127.0.0.1, open the generated authorize URL only after the user invokes Sign in, validate callback path/state, redeem the code at `/auth/native/token`, and hold returned access/refresh tokens in zeroizing memory. Discover `auth_flows` and enable native sign-in only for a compatible provider shape. OAuth Test uses the bearer on `/api/status`, mints a single-use `/api/auth/ws-ticket`, then checks `/api/ws?ticket=...`. Validate with local loopback/token/WebSocket fixtures and egui state. Keep PAR-0001 pending: older/password-provider embedded login, token refresh and secure persistence, exact-payload test receipt, Apply/config persistence, live remote gateway attach, and local bootstrap remain open.

### Revision 141 — OAuth compatibility and secret-redaction checks

Match the pinned strategy for mixed provider lists: allow native PKCE when at least one provider does not require a password, while rejecting password-only lists and unsupported auth-flow versions. Normalize and reject unsafe gateway URLs at the OAuth worker boundary. Prevent OAuth session `Debug` output from revealing either token and add explicit mismatched-state rejection coverage. Re-run the complete all-target suite; this is implementation hardening only and does not add a parity acceptance receipt.

### Revision 142 — redact single-use ticket failures

Do not forward the raw WebSocket client error into UI diagnostics because it may contain the one-use OAuth ticket embedded in the handshake URL. Surface a bounded generic WebSocket-test failure while preserving the separate HTTP status and ticket-mint error context. This is a secret-redaction guard, not a parity acceptance receipt.

### Revision 143 — exact remote test payload gate

Bind each successful first-run connection test to a SHA-256 fingerprint of normalized gateway URL, auth mode and the current token/bearer. Keep the fingerprint private, fence completion by the unique request ID, and enable Apply only while the current payload fingerprint matches the successful receipt. URL/token changes, new OAuth login, or failed tests clear the receipt; diagnostics report only whether it matches. The Apply handler remains unimplemented and must not persist configuration yet. Validate egui Test/Apply gating and credential-edit invalidation; PAR-0001 remains pending.

### Revision 144 — native OAuth refresh and encrypted token store

 Before an OAuth connection test, refresh a session when expiry is unknown or within the pinned Desktop's 60-second safety window by POSTing `refresh_token` and `provider` to `/auth/native/refresh`. Use the rotated bearer for HTTP and WebSocket-ticket checks, return the refreshed session through the request-ID-fenced worker, and bind Apply eligibility to the resulting current session. Persist successful login and refresh results as one Windows DPAPI-protected token set in `native-oauth-tokens.json` beneath Hermes Native's own profile directory, using validated temp-write plus atomic replacement; never place tokens in UI preferences or the installed Hermes profile. Tests cover refresh endpoint/body, rotated bearer transport, token replacement, store readback, ciphertext-only disk state and removal. Still open: load/decrypt the stored session during startup/remote setup, token refresh on ordinary runtime requests, connection-config persistence/apply, live remote runtime attachment, legacy embedded/password-provider login and local bootstrap. PAR-0001 remains pending.

### Revision 145 — persist first-run remote setup

After an exact-payload successful connection Test, Apply atomically persists the normalized gateway URL in the isolated UI preferences. Reopening Connect pre-fills it and schedules the standard credential-free probe; after matching OAuth discovery, restore the URL-scoped DPAPI session into the setup form. Test URL normalization, rejection of non-HTTP schemes and persistence across Workspace reload. Keep PAR-0001 pending: this does not attach a remote runtime, auto-connect on startup, or persist token-mode credentials.

### Revision 146 — protect token-mode setup credentials

On exact-payload Apply in token mode, store the static Hermes session token with the OAuth token sets under the isolated Windows DPAPI store; keep preferences URL-only. After public status discovery of the same saved URL, restore only the credential matching the discovered auth mode. Reject invalid token input, and test that encrypted token storage never writes plaintext and that token and OAuth records cannot be confused. Startup attachment and remote runtime attach remain pending.

### Revision 296 — Render owner-scoped session usage (2026-11-21)

PAR-0048 now captures `session.usage` for a uniquely matched active Gateway connection, profile, runtime session and stored-session view. It accepts nested Desktop `usage` fields and canonical top-level counters, retains values omitted by sparse events, and shows cumulative tokens plus context occupancy in the chat toolbar with an estimate marker when appropriate. Existing session views preserve the cached usage value when chat state is saved.

Validation: PASS focused usage parse/merge and rendered owner-fencing tests; full locked `agent-automation` suite (519 library + 15 protocol + 3 launcher); `cargo check --all-targets --locked --features agent-automation`; rustfmt check and `git diff --check`. Live Gateway, packaged Windows, and source-paired acceptance remain open.

### Revision 297 — Plan safe prior-message edits (2026-11-21)

PAR-0051 is selected for the next chat workflow. The pinned Desktop edits a user prompt by resubmitting with truncation parameters; its canonical adapter translates that to an owner rewind followed by plain submission. Hermes' Gateway contract supports `truncate_before_row_id` and deep-truncation confirmation on `prompt.submit`. The native implementation has neither an edit action nor truncation parameters yet. The safe first slice will address only persisted user rows with a positive stable `row_id`, preserve the current draft and attachments through edit/cancel, explicitly confirm cuts that archive later user turns, and revalidate the exact target and later-turn count before sending. Unsaved/ambiguous rows and uncertain destructive retries must not guess or replay.

Validation: read-only source and native-path audit only; no product code changed and no tests run for PAR-0051. Implementation and owner-fenced protocol/render regressions remain next.

### Revision 147 — attach the tested remote gateway

After a payload-matched Test, Apply starts the remote gateway worker with the matching token or OAuth session. Token mode connects to `/api/ws?token=...`; OAuth mode mints a single-use `/api/auth/ws-ticket` and connects with `/api/ws?ticket=...`. The client advertises `desktop_local:false`, reads `runtime.describe`, and loads `session.list`. Startup loads a saved URL-scoped credential and uses the same attach flow. Credentials remain redacted in Debug output. Validate compilation, setup egui coverage, and all-target tests. Remote HTTP-backed operations, runtime OAuth refresh persistence, live remote-service verification, remaining parity rows, and local bootstrap remain open.

### Revision 148 — authenticate remote HTTP operations

Use the configured static token header or refreshed OAuth bearer for remote session list/archive/search/history, skills/toolsets, display timestamps, and session pin/unread/archive/rename and toolset writes. Keep the local one-use Hermes ticket transport unchanged. Disable redirects, cap responses at 512 KiB, validate the target authority and normalized gateway path, and persist rotated OAuth credentials back to DPAPI under a shared credential lock. Validate remote token header, URL boundary, and fenced session snapshot/PATCH using local HTTP fixtures plus the full suite. Other remote APIs and live-service acceptance remain open.

### Revision 149 — connected Artifacts route and source extraction

Index up to 30 recent unarchived sessions using exact Hermes query scope, then page each transcript oldest-first in 100-message batches on a dedicated gateway worker. Validate page confirmations and size bounds; isolate per-session failures. Extract assistant media/link/path references, `MEDIA:` and `#media:` forms, browser vision screenshots, producer payloads and terminal output while suppressing package-download noise. Render type filters, query search, paginated image cards with asynchronous local previews, paginated file/link rows, open actions and origin-session navigation. Validate parser edge cases, authenticated remote request scope, the all-target suite, and distinct non-default headless captures. Remote file resolution/open, exact query/tab route state, source-matched visuals, live gateway and fixed-source acceptance remain open.


### Revision 150 — scoped remote artifact downloads

For remote token/OAuth artifacts, issue a redirect-free GET to the pinned `/api/fs/download` endpoint with percent-encoded path, originating session ID, and profile; keep the credential in the existing token/bearer header. Read only response headers before showing a native Save File dialog, then stream the response to a unique sibling temporary file and atomically rename it to the user-selected destination. Honor RFC 5987 `filename*` and safe basename fallbacks. Keep the HTTP operation and dialog on a dedicated worker, correlate completion/cancel/failure by request ID, and preserve local file opening and external link behavior. Test exact route/query/auth, canceled save, invalid scope, filename sanitization, body streaming, overwrite replacement, and the full feature suite. Remote image preview, live remote-service verification, and source-paired acceptance remain open.

### Revision 151 — remote artifact image thumbnails

For gateway-owned image artifacts, mirror the pinned source resolver through authenticated `/api/fs/read-data-url` with encoded path, originating session and owning profile. Keep HTTP and image decoding on a dedicated worker; reject invalid scope, non-image data URLs, oversized payloads and malformed image bytes. Convert file URLs to gateway-native paths, render aspect-preserving thumbnails bounded to 512×384, correlate results by request and artifact ID, and cap cached image content/textures at 32 entries. Local image previews keep using the existing local-file path. Validate the exact remote request and token header with a local HTTP fixture plus path, malformed image and full-suite checks. Inline remote HTTPS image fetching, live gateway and source-paired acceptance remain open.

### Revision 152 — external remote Artifacts image proxy

Mirror the pinned media fallback for external HTTP(S) Artifacts images: request `/api/media/proxy?url=<encoded>&profile=<owner>` from the configured remote Hermes gateway using the existing session-token or OAuth bearer header. Require an HTTP(S) URL with a host and no embedded credentials; keep the token out of the URL. Decode the bounded returned data URL and feed the same thumbnail cache/render path as gateway-local images. Preserve exact URL query and profile scope. Validate route encoding, auth header, credential rejection, data decode and the full suite with a local HTTP fixture. Live remote fetch behavior and source-paired UI evidence remain open.

### Revision 153 — profile-scoped Messaging channel inventory

Implement the first source-backed Messaging page slice against Hermes snapshot `8783054ef6cbafd86f10892241436862c1171a66`: load `/api/messaging/platforms` through the typed gateway actor using the active profile, bound and validate platform rows, display source status mapping with counts/search/filters/selection/details, and present explicit loading/offline/error/retry states. Clear pending requests and cached inventory on gateway owner changes and disconnect so one profile cannot display another profile channel state. Validate remote query/auth behavior, duplicate-row rejection, source status mapping, owner reset, the full Rust feature suite, formatting, compile and package consistency. Do not advance PAR-0282: channel setup/configuration, pairing/QR, bot management, localization, paired source/Windows visuals and live authenticated acceptance remain open.

### Revision 154 — confirmed profile-scoped Messaging channel toggle

Add the pinned Desktop enable/disable action using `PUT /api/messaging/platforms/{id}?profile=<owner>` and `{"enabled": bool}`. Remote calls use the configured token or refreshed OAuth bearer in headers; local calls require verified loopback and a one-use gateway ticket. Bound the platform ID, validate `{ok, platform, hot_served}`, correlate the UI result to request/profile/platform/target state, reject relay-managed switches, and only apply the displayed state after a matching receipt. Surface live-hot-served versus restart-required feedback. Validate encoded platform path, exact profile/auth/body, invalid IDs, UI disabled state while offline, stale profile resets, full suite, formatting and source package consistency. Configuration fields, pairing/QR, bot management, localized source visuals and live/source-paired acceptance remain open; do not advance PAR-0282.

### Revision 155 — source-backed Messaging channel configuration

Implement the pinned Desktop configuration form using `MessagingEnvVarInfo` metadata from `/api/messaging/platforms`: required/recommended/advanced grouping, password drafts that never preload redacted secrets, visible saved allowlists, list normalization, explicit clear, HTTPS field docs, and a save action. Send profile-scoped `PUT /api/messaging/platforms/{id}` with bounded `env` and `clear_env` via existing local ticket or remote token/OAuth header transport; correlate results to request, platform and active profile, clear drafts only after a confirmed receipt, and refresh the server-owned config schema. Relay-exclusive platforms cannot be edited. Validate field transformation, secret-safe display semantics, encoded endpoint/auth/body/receipt, payload bounds, offline and stale-owner behavior, full feature tests, formatting, and fixed-source package consistency. Pairing/QR, bot management, gateway restart execution, source-matched visuals/localization and live authenticated acceptance remain open; do not advance PAR-0282.

### Revision 156 — profile-scoped pairing approval and revocation

Load the pinned `/api/pairing` snapshot for the active profile on the gateway HTTP worker; show per-channel pending and approved users, pending counts, elapsed wait, and no permanent empty-state chrome. Approve only with the row's `request_id`; revoke only after explicit confirmation with its `user_id`. Both writes use the pinned POST endpoints, active profile query and body scope, remote token/OAuth headers or verified-loopback one-use ticket, and exact request/platform/target/profile receipt fencing. Reload pairing state after confirmed writes; clear all cached rows and pending reads/writes on owner changes. Validate row bounds/identity, target encoding, POST profile/body/auth, matching receipts, offline-disabled actions, confirmation, stale-owner clearing, full feature suite and package consistency. Telegram QR onboarding, bot management, localization and source-paired acceptance remain open; do not advance PAR-0282.

### Revision 157 — profile-bound Telegram QR onboarding

Implement Telegram's pinned QR setup lifecycle in the Messaging route: start a pairing session, render the returned one-time payload at the source's 224 px scale, poll status without blocking the UI, show expiry, open the validated Telegram deep link, accept the detected owner or manually entered numeric allowlist, apply only after the backend reports ready, and cancel the captured pairing session. Every worker receipt is fenced by request ID, pairing ID and captured profile; gateway owner changes clear QR payload and pending state. Remote requests use the configured token/OAuth header; local requests require the verified loopback origin and one-use ticket. Bound and validate payload, link, IDs, timestamps and response sizes; do not log the QR credential. Validate all four HTTP methods/routes/profile/auth/body with a local fixture, input rejection, Messaging headless rendering, owner-reset behavior, full feature suite, format, package consistency and diff integrity. Gateway restart execution after a `needs_restart` receipt, bot management, localized source styling, live authenticated behavior and source-paired Windows acceptance remain open; PAR-0282 stays pending.

### Revision 158 — gateway restart action and terminal status

Complete the pinned Desktop restart follow-through: after Telegram setup returns `restart_started`, monitor its returned action name; when `needs_restart` is true without a started action, POST `/api/gateway/restart`; query `/api/actions/{name}/status?lines=200` until a terminal exit code or a bounded timeout. Carry the captured profile on start and status, keep the UI responsive with at most one outstanding status request, validate action names and returned identity, retry transient status failures up to 18 polls, display running/succeeded/failed/unknown outcomes, and provide a retry control when configuration still needs restart. Validate exact route/query/auth and terminal receipt using a local HTTP fixture, headless disabled/retry UI, full feature suite, check, format, package consistency and diff. Live gateway restart behavior and source-paired Windows acceptance remain open; do not advance PAR-0282.

### Revision 159 — source-style Telegram allowlist editing

Match the pinned Hermes Desktop Telegram QR card's per-user allowlist workflow: render each selected ID as a removable accessible chip, add one validated numeric ID at a time using Add or Enter, identify the detected owner when included, reject apply with the source-style inline error when the allowlist is empty, and warn that starting QR setup replaces an already configured bot for the current profile. Keep the existing profile/session/request fencing and apply the exact resulting list. Validate valid, duplicate, malformed and removal behavior plus headless labels and actions. Bot credential management, localization, live authenticated verification and source-paired Windows acceptance remain open; PAR-0282 stays pending.

### Revision 160 — source-aligned Telegram QR panel layout

Match the pinned quick-setup card's two-column order: setup state, allowed users and save/cancel actions occupy the left content column; the 224 px QR, expiry and Telegram launch controls occupy the right column. Place Cancel beside Save when the pairing is ready and beside Open Telegram while it is waiting, as in the source. Preserve QR generation, expiry, profile fencing and request handling. Validate the ready-state headless widget tree and full feature suite. Source locale, pixel-paired Windows capture and remaining Messaging behavior stay open; PAR-0282 remains pending.

### Revision 161 — profile-scoped Scheduled Jobs inventory

Replace the unavailable `/cron` route with the first source-backed Scheduled Jobs surface: asynchronously load `GET /api/cron/jobs?profile=<active-profile>` on the gateway HTTP worker, authenticate remote token/OAuth headers or verified-loopback one-use ticket, validate bounded unique job rows, and fence results to request and profile. Render loading/offline/error/retry/empty states, source-name search across name/ID/prompt/schedule, a sorted master list, and selected-job details for state, schedule, next/last run, model, delivery, prompt and last error. Clear data and pending reads on gateway/profile owner changes. Validate exact route/auth/profile with HTTP fixture and headless UI fixture plus full suite/check/format/package validator. Create/edit, pause/resume, run/stop, delete, run history, delivery targets, blueprints, localization, live authentication and source-paired Windows acceptance remain open; PAR-0282 remains pending.

### Revision 162 — Scheduled Jobs pause and resume

Implement the pinned Desktop job-state action with profile-scoped empty-body `POST /api/cron/jobs/{id}/pause` and `/resume` calls through the bounded gateway worker. Encode and bound the ID, use remote token/OAuth header auth or a verified-loopback one-use ticket, validate returned job identity and paused/enabled state, correlate request/profile/job/target, show pending/error UI and refresh the list only after a matching receipt. Expose Pause/Resume on the selected detail and disable while disconnected or pending. Validate encoded IDs, exact method/path/profile/auth/empty body, mismatch rejection, headless action state, full suite, check, format and package consistency. Create/edit, trigger/stop, delete, history, delivery/blueprints and source-paired acceptance remain open; PAR-0282 stays pending.

### Revision 163 — profile-scoped Scheduled Job run history

Load the pinned Desktop's latest 20 records from `GET /api/cron/jobs/{id}/runs?limit=20&profile=<active-profile>` when a job is selected. Encode and bound the job/profile values, use the existing remote token/OAuth or verified-loopback one-use ticket transport, reject oversized, malformed, or duplicate run rows, and correlate every result to request, profile, and selected job. Render source-style loading, empty, error/retry, title/preview and local-time rows in the job detail; discard stale results when selection or gateway ownership changes. Validate the exact route/auth, bounds and duplicate rejection with a local HTTP fixture, headless details with synthetic run data, full feature suite, check, formatting and pinned-source package validator. Trigger/Stop, session navigation from run rows, create/edit, delete, delivery/blueprints and source-paired acceptance remain open; PAR-0282 remains pending.

### Revision 164 — profile-scoped Scheduled Job Run now and Stop

Add the pinned Desktop's active-profile `POST /api/cron/jobs/{id}/trigger` and `/cancel` flows. Keep a potentially long-running trigger off the shared HTTP worker with bounded trigger capacity; let Stop complete independently. Correlate all receipts by request/profile/job, show a queued history row and replace it when the matching run appears (or expire it after 90 seconds), poll live job state every 1.5 seconds and history every second while queued. Keep Stop available while cancellation settles and distinguish cancelled from finished-first using the targeted execution ID. Validate both endpoint payloads and the independently completing cancel through a local HTTP fixture, headless UI controls, the full feature suite, all-target check, formatting, diff and package validator. Create/edit/delete, run-to-session navigation, blueprints/delivery, live gateway behavior, and source-paired acceptance remain open; PAR-0282 remains pending.

### Revision 165 — evidence-based partial completion overview

Add a concise, repository-backed workstream overview that separates implementation maturity, local/headless evidence, live runtime proof and strict pinned-source acceptance. Preserve the fixed 499-row acceptance denominator and the 0/499 source-paired count. Explain that the supplemental 491-row package validator is an inventory consistency check and is not an implementation score; reconcile those source inventories before presenting row-level partial counts or an aggregate percentage. Validate every linked claim against the plan/backlog, rerun the feature suite/check/format/diff and package validator, and record the snapshot's evidence and limitations. Update the overview as workstreams change; keep source acceptance pending until its own gates pass.

### Revision 166 — crosswalk the fixed and supplemental capability inventories

Add a deterministic crosswalk generator keyed only by unique capability IDs; join each package's requirement and acceptance rows by capability ID and derive fixed scope from the pinned `source_snapshot` in the 2026-11-12 acceptance matrix. Produce one-sided rows for unmatched requirements and prohibit evidence transfer pending semantic review. Verify 565 fixed rows, 499 pinned Hermes rows, 66 excluded Hermes-Doofus rows, 457 exact capability overlaps, 42 in-scope fixed rows deferred by the supplemental package, and 34 supplemental-only additions. Do not alter either supplied package or any acceptance result.

### Revision 167 — seed the requirement-level implementation evidence overlay

Generate a separate 499-row overlay keyed by the fixed matrix's exact `PAR` IDs. Seed only explicitly reviewed requirements with current source/test/document locators and known gaps; leave all other rows `unknown`, not absent. Keep live-runtime, visual-pair and source-acceptance dimensions independent and leave every source-pair state pending. Verify each evidence locator exists before writing, validate the pinned source denominator, and report counts by implementation state without a weighted overall percentage. Expand coverage incrementally; the overlay does not accept source parity.

### Revision 168 — correct Scheduled Jobs acceptance references

Correct the active progress summary: fixed-source Scheduled Jobs cases are PAR-0300 through PAR-0309; PAR-0282 is the Messaging channel-status case. Earlier revisions 161–164 and appended work records contain stale Scheduled Jobs references to PAR-0282; preserve those records and record this correction rather than rewriting the history. The immediate-trigger requirement is PAR-0305; Stop/cancel has no separate matrix row and remains a sub-behavior to validate against the pinned source contract. No acceptance result or denominator changes.

### Revision 169 — Scheduled Jobs editor, CRUD, model catalog and blueprints

Implement the pinned Desktop's profile-scoped Scheduled Jobs create/edit/delete editor and delivery-target checkbox group. Use authenticated bounded gateway requests for create, update, delete, model options, profile-specific blueprints and blueprint instantiation; preserve omitted-versus-null behavior for optional catch-up/model/provider updates and protect script-only jobs. Match preset/custom schedules, connected delivery destinations, eligible model filtering, typed blueprint fields and the pinned delivery/default semantics. Add confirmation before delete, keep failed forms open with actionable errors, fence every asynchronous result to request/profile/job, and render delivery names plus last execution result in details. Validate typed transport against local token/OAuth/ticket fixtures, semantic field/default transforms, headless create/edit/delete/templates and full feature suite/check/format/diff/package validation. PAR-0301/0302/0306/0307 may gain implementation-level evidence only after tests pass; do not record source acceptance. The fixed acceptance row PAR-0302 requests timezone editing, but the pinned Desktop editor shows no timezone control; keep that contract discrepancy explicit. Live authenticated Windows behavior, paired visuals, localization, run-to-session navigation, async transcript rendering and strict source acceptance remain open.

### Revision 170 — review session-tab evidence and identify native-window gap

Review P0 PAR-0002 through PAR-0006 against the pinned requirement matrix, Rust host entry point, session-pane lifecycle, canonical Dock operations and headless pointer tests. Record PAR-0002 as not implemented because the Rust host has only its root eframe window and no child viewport/window registry. Record open-new-session, close, restore and reorder as partial based on existing local evidence, preserving live-runtime, physical Windows and source-paired acceptance gaps. Update the generated overlay and overview counts, but do not change any fixed acceptance result. Next implementation slice: design and implement shared native-window ownership and lifecycle for PAR-0002, then extend to PAR-0010/0011 without losing session state or background event routing.

### Revision 171 — launch an isolated native Hermes window

Add an Open new window toolbar control and shared registered action. In the interactive eframe host, launch a bounded child Hermes Native process with the current route and session profile; never launch an OS window from the headless/agent constructor. Give each child a unique `LayoutId` and isolated preference file while sharing the Hermes profile directory for credentials. Validate CLI argument bounds, queued request limits, profile inheritance and independent layout/preference persistence with unit tests and all-target compilation. Record PAR-0002 as partial only: physical Windows creation/close, live gateway behavior, cross-window event synchronization and source-paired acceptance remain open. Keep PAR-0010/0011 separate.

DoofusDock layout reload exposed checksum failures for split weights because JSON float parsing did not round-trip the original values. Enable `serde_json`'s `float_roundtrip` feature so the pinned `LayoutStore` can validate and reload those checksummed layouts; include main/window layout reload in regression coverage.

### Revision 172 — move an idle session into a separate native window

Add a shared `move_current_session_to_new_window` action and a visible session-toolbar control. Capture the current session route/profile, refuse a non-empty draft or busy session, and queue the child launch without spawning from headless/automation instances. After the interactive host successfully creates the child process, close the source session pane; preserve the source pane when process creation fails. Validate route/profile propagation, draft guard, deferred source close and action-catalog visibility in headless tests; run the full feature suite, all-target check, formatting, diff check and progress-generator locator validation. Keep PAR-0010 partial: process creation is not child-window readiness, Windows visual/physical move has not run headlessly, and PAR-0011 cross-window event synchronization remains separate and pending.

### Revision 173 — portable task checkpoint and cross-provider handoff

Inspect existing task/progress sources first, then add a stdlib-only `doofus-task` CLI and versioned schemas for tracked `.doofus/handoff.json`, `.doofus/task-ledger.json`, and append-only `.doofus/events.jsonl`. Treat manifest and ledger as canonical disk state; use same-directory temp + validation + fsync + atomic replace, optimistic state revisions, an exclusive short-lived mutation lock, idempotent request IDs, explicit owner leases/relinquishment/takeover, and an explicit reconciliation path for uncertain operations or worktree drift. Never put absolute host paths, secrets, conversation transcripts or local SQLite files in tracked records. Bootstrap the fixed 499 parity rows by exact `PAR` identity without changing scope; expose implementation, automated evidence, live/source-paired proof, acceptance, checklist and blocked/unknown counts separately. Report ETA only after sufficient phase-specific duration samples; otherwise state unavailable. Add provider-simulation tests for Codex→Antigravity→Hermes, ownership conflicts, permission preservation, crash-safe replacement, drift, dependency ordering and evidence-derived progress. Define versioned Doofus/DoofusDock/URNE/Hermes/provider, MATC and provenance contracts only; do not add recursive orchestration or replace the Python gateway. Update architecture/backlog/README, validate CLI and schemas, run tests, and produce a copyable resume prompt from canonical state.


Revision 173 implementation record (2026-11-17): versioned schemas, the stdlib CLI, tracked state, and the manual provider-simulation/crash-reconciliation suite are implemented. The live repo was bootstrapped at revision 1 with Codex as the active owner; validation reports consistent manifest/ledger/event state and no HEAD drift. Thirteen isolated Python tests pass. The full Rust feature suite passes (220 library, 15 protocol, 2 launcher tests); formatter and diff checks pass. Progress continues to report 21 reviewed of 499, 6 implemented, 15 partial, 478 unknown, and 0/499 formal source acceptance. User-provided 33/59 remains separate and unverified. This is project-continuity infrastructure only and does not increase Hermes UI parity.

### Revision 174 — preserve Scheduled Jobs blueprint defaults and validate time fields

Match pinned blueprint field behavior: preserve an absent enum default as blank so required selection remains explicit, keep a valid source enum default, and map missing/empty/`origin` delivery defaults to the source `local` choice. Treat weekdays as one selected value, not a multiselect. Represent time as bounded hour/minute controls, preserve a blank optional or missing time without inventing 00:00, reject malformed, partial and out-of-range values before save, and keep a saved model visible when it is absent from the refreshed catalog. Add source-contract fixtures for defaults and valid/invalid time cases plus a headless model-picker test. Keep PAR-0301/0302 partial and formal source acceptance pending; PAR-0302's timezone field remains absent in the pinned source editor.


### Revision 175 — acknowledge child window readiness before moving a session

Add `native_window` as a bounded, versioned first-frame readiness channel: bind only to loopback on an ephemeral port, use a fresh 256-bit one-use nonce, cap receipts at 512 bytes, and enforce a 20-second deadline. Pass only the bounded address/nonce/window identity to the child. Emit the receipt after its first native UI frame; monitor child exit, malformed/mismatched receipts and timeout. A Move session source pane may close only after a valid matching receipt and a fresh check that the source identity remains present and neither active nor carrying an unsent draft. Spawn/startup failure, timeout or changed source state leaves the pane open. Keep headless constructors from launching OS windows. Test ready/failure/timeout, receipt validation, draft rechecks, default-profile CLI parsing and queue bounds without opening native windows. Keep PAR-0002/PAR-0010 partial until physical Windows and source-paired acceptance; continue PAR-0011 cross-window session/event synchronization separately.


Revision 175 implementation record (2026-11-17): the child now reports a bounded, versioned, one-use loopback receipt after its first native UI frame. The parent validates the nonce/window identity, monitors child exit and a 20-second timeout, then rechecks source session identity/activity/draft before a move. Failure/timeout/stale source retains the pane, and headless constructors still do not launch native windows. Focused receipt, CLI, source-guard and timeout tests pass. Physical Windows lifecycle, cross-window session/event synchronization and source-paired acceptance remain open.

### Revision 176 — refresh profile-scoped session lists on backend change events

The pinned Desktop gives each window its own gateway socket and renderer store. Backend `sessions.changed` events trigger a session-list reload and open transcript reconciliation; local client-side session mutations also ping peer windows through `BroadcastChannel('hermes:sessions')`. For the first bounded native slice, handle backend `sessions.changed` before the active-chat event path can return, issue a request-ID/profile-fenced session-list refresh, coalesce bursts without losing a trailing change during an in-flight refresh, and discard results when the active gateway/profile or request identity has changed. Add headless tests for no-active-session refresh, burst/trailing behavior, stale/wrong-profile receipts, and read-only behavior. Keep the row partial: this slice does not emulate the source BroadcastChannel for local changes, refresh open transcripts/project state on the event, or prove cross-window IPC. Those gaps and source-paired Windows acceptance remain explicit for PAR-0011.


### Revision 177 — refresh profile-scoped session snapshots after backend changes

Handle backend `sessions.changed` before the active-session-only event path returns. Queue a read-only profile session-list refresh through the existing HTTP actor; fence the result by request ID, endpoint profile and pending profile; coalesce bursts and issue one trailing refresh. Replace rows belonging to the refreshed profile from the returned snapshot while retaining rows from other profiles. Clear or recover stale in-flight state after gateway/profile replacement. Add headless tests for no-active-session events, wrong-profile events/receipts, stale request IDs, trailing refresh, removed-row reconciliation and recovery after profile change. Keep PAR-0011 partial: renderer-local `hermes:sessions` BroadcastChannel updates, open transcript/project refresh, focus/reconnect backstops, physical Windows IPC and source-paired acceptance remain open.

Revision 177 implementation record (2026-11-17): pinned-source evidence was checked in `store/session-sync.ts` and `use-background-sync.ts`. Native backend event refresh is implemented through the existing gateway HTTP read worker, with profile/request fencing, trailing coalescing and per-profile snapshot replacement. Focused Rust tests pass 5/5. The row remains partial; cross-window local broadcasts, open transcript/project reconciliation, focus/reconnect recovery, live gateway behavior and source-paired acceptance remain unverified.

### Revision 178 — reconcile the active transcript from a read-only latest-page request

Add a distinct gateway HTTP command/result for refreshing the current stored session's latest transcript page. Use the pinned `/api/sessions/{id}/messages` GET contract at `offset=0`; do not reuse `session.resume` or the older-page prepend handler. Schedule only for an idle, non-streaming active transcript on the current profile. Fence the response by request ID, stored session, profile and runtime identity, and recheck that the same session is still active and idle before applying. Merge the returned latest page with loaded historical pages using overlap, preserving local pending/error rows and the user's draft; reject stale, mismatched, empty-over-populated and busy results. Add local HTTP and app tests for GET-only behavior, overlap/deduplication, historical-page retention, stale receipts, session switches, and busy-turn protection. Keep PAR-0011 partial: peer-window local mutation broadcast, project tree, tile transcript refresh, focus/reconnect backstops, physical Windows IPC and source-paired acceptance remain separate gaps.

### Revision 179 — match pinned capability-catalog master/detail resize

Implement the pinned `/capabilities` catalog's `MasterDetail resizeId="capabilities-split"` behavior: retain a wide two-column list/detail page; make the vertical seam pointer-resizable; clamp the list to at least 180 px and the detail to at least 320 px using the pinned responsive max formula; persist the pixel override under the stable resize ID in UI preferences; double-click resets to the default 0.75fr/1fr split. Keep user state outside the canonical DoofusDock layout tree because the pinned source stores this override in pane preferences. Validate geometry/clamps/reset, atomic preference round-trip, pointer drag and keyboard/accessibility semantics headlessly. Keep PAR-0016 partial until all source cases and source-paired Windows behavior pass.


### Revision 180 — verify capability-catalog master/detail resizing

The capability catalog now presents selectable plugin results and selected-item details in separate columns. Its capabilities-split sash uses the pinned 180 px list and 320 px detail constraints, retains the source 0.75fr/1fr default, persists a pixel override in atomic UI preferences, and resets that override on double click. The sash is discoverable by its accessible name. The pinned source provides pointer drag and double-click reset but no keyboard resize contract; narrow-width visual behavior remains unpaired.

Revision 180 implementation record (2026-11-17): added and headlessly exercised the catalog master/detail UI, pointer drag persistence, width clamps/default ratio and preference round-trip/reset. Full Rust validation passed (235 library, 15 automation protocol, 3 launcher tests); the provider-neutral handoff suite passed 14/14; all-target check, formatter, source evidence locator generator and handoff state validation passed. PAR-0016 is partial, the 499-row review coverage is 23/499 (4.6%), and formal source acceptance remains 0/499. Physical Windows pointer behavior and source-paired visual acceptance remain open.


### Revision 181 — reconcile the active transcript after session changes

On a matching backend sessions.changed event, issue a distinct read-only request for the active stored session's latest page through the existing bounded gateway HTTP actor. The request uses the pinned GET /api/sessions/{storedId}/messages contract at limit=120, offset=0, order=latest, include_compacted=true with active profile scope. Keep this event and command separate from the older-page prepend flow. The transport uses the existing remote token/OAuth headers or verified-loopback one-use ticket and validates session/profile/page echoes.

Schedule only for an active Session route with a known runtime, matching endpoint profile, no pending write/interrupt, no streaming/local pending/error rows, and no other transcript read. Capture request, stored session, profile, endpoint profile identity, runtime identity, and a compact fingerprint/length of the current transcript. On receipt, recheck all identities, idle state, and exact transcript fingerprint. Discard stale responses. Merge a refreshed tail only with a durable suffix/prefix overlap, preserve loaded historical rows and the unsent draft, and reject an empty page over populated history or an unprovable non-overlap. A legacy complete snapshot may be used only when the loaded transcript is contained in it.

Validate the exact offset-zero HTTP route/auth, latest-order and profile receipt checks, overlap/deduplication, historical-prefix retention, draft retention, empty/non-overlap rejection, transcript-change/session/profile/runtime/busy fencing, and the existing older-page flow. Keep PAR-0011 partial: refresh deferral while busy, all open session tiles, local peer-window BroadcastChannel updates, project-tree reconciliation, focus/reconnect recovery, live gateway, physical Windows IPC and source-paired acceptance remain open.

Revision 181 implementation record (2026-11-17): backend sessions.changed now schedules a separate read-only active transcript latest-page GET at offset zero. Request/session/profile/endpoint-profile/runtime identity and transcript fingerprint are checked before applying. Safe overlap retains loaded history; empty, unprovable, stale, busy and local pending/error cases do not replace the current transcript; unsent drafts are untouched. Full Rust validation passed (238 library, 15 automation protocol, 3 launcher tests); Python continuity tests passed 14/14; all-target check, formatter, evidence generator, fixed-source package validator and handoff state validation passed. PAR-0011 remains partial; formal acceptance remains 0/499.


### Revision 182 — propagate local session-list mutations between native windows

Match the pinned `store/session-sync.ts` contract: a successful local session-list mutation sends a payload-free peer ping, and other windows re-read the canonical backend session list. Verify exact source only from `refs/codex/parity/hermes-8783054`; the staging worktree is older. Native windows are separate processes, so use an opaque per-user local event signal under the existing Hermes Native profile directory rather than carrying session data or trusting network exposure. The transport must be versioned, bounded, atomic temp → validate → rename, crash-tolerant, concurrent-writer safe, and private to the current user profile. Peers must ignore old startup residue and their own ping, coalesce bursts, and invoke only the existing read-only profile/request-fenced session refresh. If no safe cross-platform event delivery can be established, keep the source parity gap explicit instead of claiming parity.

Wire pings only after successful local session mutations that the pinned source broadcasts (at minimum creation and rename; inspect archive/pin and turn-completion behavior before wiring). Do not ping on rejected/uncertain outcomes or send session IDs, titles, credentials or transcript data. Validate two peer instances against an isolated temporary profile: a sender does not receive its own ping, a peer receives one ping and refresh is coalesced, invalid/stale/partial records fail closed, concurrent writers do not lose notifications, startup does not replay old events, and a crash during temporary write leaves the last valid record usable. Add app-level request/profile fencing tests. Preserve no-GUI/headless operation. PAR-0011 remains partial until peer transcript/tile/project sync, focus/reconnect recovery, authenticated live gateway, physical Windows IPC and source-paired acceptance are complete.

Revision 182 implementation record (2026-11-17): added a versioned per-user event-file hint bus that publishes random-ID-only receipts by create-new temp file, bounded write, sync, decode validation and same-directory rename. Readers ignore startup residue, temporary/invalid records and their own events; concurrent writers keep independent receipts; old entries are pruned and scan size is capped. Real native windows poll every 250 ms and schedule the existing profile/request-fenced canonical session-list read; successful session create, rename and matching transcript completion publish pings. Headless automation does not start the bus. Rust suite passed (243 library, 15 automation protocol, 3 launcher); continuity tests passed 14/14; all-target check and formatter passed. A separate-process test verifies peer receipt delivery against an isolated temp profile. The existing `%APPDATA%\\HermesNative` parent ACL grants current user/SYSTEM/Administrators full control and the Codex sandbox group read/execute only; emitted receipts contain random IDs only. Physical parent/child window interaction and authenticated live gateway remain unverified; PAR-0011 stays partial and 0/499 source acceptance is unchanged.


### Revision 183 — refresh matching transcripts in peer windows

Match the pinned `store/transcript-sync.ts` / `use-transcript-peer-sync.ts` flow. After a matching completed turn with a stored session ID, publish a typed transcript-change event containing that stored ID and message count. A peer should refresh its matching active route and each currently open DoofusDock session tile, deduplicating identical profile/runtime targets. Resolve profile ownership from the active route or the pane descriptor metadata; do not infer from a colliding stored ID alone.

Use the existing profile-scoped read-only latest-page gateway path. Schedule only for an idle target with a known runtime, no streaming/local pending/error transcript, no older-page request, no pending submit/interrupt, and a live endpoint matching the target profile. Capture request, stored ID, profile, endpoint profile, runtime, transcript fingerprint and tile identity. On response, revalidate these values and that the tile remains open; stale results are discarded. Merge through the existing safe-overlap function so loaded history remains, reject empty-over-populated and unprovable pages, preserve local rows and draft, and keep pagination conservative. The active route must continue using its stronger existing snapshot fence. Event parsing must reject invalid payloads and never carry transcript contents.

Test the typed event receipt, invalid payloads, no sender echo, matching and unrelated sessions, profile collisions, active/tile deduplication, multiple open tiles, busy/pending suppression, pane close/runtime switch/transcript mutation during request, overlap/history retention and draft preservation. Keep the requirement partial: real Windows interprocess UI behavior, authenticated live gateway, every source page/focus recovery behavior and paired source/target acceptance remain open.

Revision 183 implementation record (2026-11-17): implemented typed `sessions_changed` and `transcript_changed` peer events in the bounded v2 local event-file protocol. Transcript receipts contain only stored session ID and loaded message count; peers refresh the matching active route or open profile-owned Dock session tile through the canonical latest-page GET. Targets are deduplicated by profile/runtime, idle and endpoint checked, and response application is fenced by request, stored ID, profile, endpoint profile, runtime, transcript fingerprint and currently open tile identity. Safe overlap merge retains history and drafts; empty, busy, stale and closed-pane receipts are ignored. Full Rust validation passed (245 library, 15 automation protocol, 3 launcher tests); Python continuity tests passed 14/14; all-target check, formatter, progress locator generator and diff check passed. PAR-0011 remains partial: live gateway, physical Windows peer interaction, focus/reconnect and project-tree behavior, and source-paired acceptance remain open.


### Revision 184 — recover session and project state after focus, sleep and reconnect

Continue PAR-0011 against immutable pinned source ref `refs/codex/parity/hermes-8783054` (commit `8783054ef6cbafd86f10892241436862c1171a66`). Implement bounded, profile-scoped recovery paths for gateway reconnect and visible/focused return after sleep, covering the selected transcript and open session tiles without duplicating an in-flight read. Add authoritative active-session status rehydration with stale snapshot and connection/profile fencing; coalesce concurrent refresh signals into one trailing pass. Preserve busy-turn, draft, pending-write and endpoint identity protections already present in transcript refresh. Focus/visibility callbacks must be independently gated and throttled, and must not introduce polling while hidden/unfocused. Keep real Windows focus/wake behavior and authenticated live gateway acceptance explicitly open.

### Revision 185 — reconcile the authoritative project tree on sync events

Extend PAR-0011 with source-faithful project/tree reconciliation. Refresh the active profile's authoritative project tree after `sessions.changed`; refresh both project list and tree after `projects.changed`; refresh on reconnect and on the source-supported focus/visibility backstop. Preserve cached tree on transient failures. Fence results by request generation, gateway connection and normalized profile; stale profile/connection results must be discarded. Project membership is backend-owned: do not derive it from local rows or assume an active-profile response is global. If native all-profile project views remain unsupported, expose that as a separate unimplemented gap. Preserve deletion tombstones against late responses. Keep the project tree's implementation evidence and the strict source-pair acceptance dimensions separate.

Validation for revisions 184–185: deterministic headless tests for event coalescing/trailing refresh, hidden/unfocused throttling, reconnect and focus wake recovery, active-list snapshot staleness, transcript/tile refresh deduplication, sessions-versus-project event routes, active-profile and all-profile scope, delayed response rejection after profile/connection change, cache preservation on failure, and deletion-race protection. Run the complete native and continuity suites, format/check, progress locator validator, and package consistency validator. Update the partial-progress overview with exact changed evidence and remaining runtime/visual/source-pair gaps; do not claim PAR-0011 accepted.


Revision 184 implementation note (2026-11-17T17:23:47Z): native focus regain now requests a canonical profile session refresh through the existing coalescing path and rechecks active/open transcript targets; a successful gateway reconnect also rechecks open transcripts. The focused test verifies the edge trigger, connected-gateway requirement, five-second throttle, and trailing refresh behavior. Session active-list status rehydration, project-tree reconciliation, actual OS focus/wake delivery, live gateway behavior, physical Windows verification and source-paired acceptance remain open.


Revision 184 active-status implementation note (2026-11-17T17:42:52Z): added the bounded, typed `session.active_list` gateway read and profile/connection-fenced snapshot application. Active status is visible in the session row for `working` and `waiting`; a same-profile absence removes only a runtime already present at request time and unchanged by a newer stream event. Reconnect and `sessions.changed` trigger immediate reads, focus recovery triggers a read, and a focused 30-second backstop handles missed events. Headless parser, RPC, stale-snapshot, profile-reap and accessible-row tests cover the implemented slice. Method-not-found fallback behavior, source visibility semantics, live status/pane recovery and paired UI acceptance remain open.

Revision 185 partial implementation note (2026-11-17T17:42:52Z): `projects.changed` now invalidates and re-requests the existing profile-scoped project color projection, rejects cross-profile events and preserves cached colors until a successful replacement. This is not the pinned structural project tree/project list: hierarchical project/repository/group membership, all-profile ownership, tile/group UI, tombstones and full generation-fenced responses remain open.

Revision 185 implementation continuation (2026-11-17T17:56:43Z): added a bounded typed `projects.tree` gateway read using the active profile, retaining backend project/repository/group membership instead of deriving it from local session rows. The Sessions sidebar now exposes a collapsed Projects hierarchy with project/repo counts and paths, recent preview sessions, nested group sessions, and accessible actions that open a session in its owning profile. `sessions.changed` session-list refresh and matching `projects.changed` both reload the structural tree through the same read path. Results require matching request, normalized profile, gateway instance, authority epoch and latest generation; transient failures keep the last tree and colors. A headless regression test verifies generation rejection and cache/profile isolation; the exact RPC and nested parser have gateway tests. This remains a partial slice: all-profile REST ownership, projects.list consistency, local repo discovery, tombstones, grouped-view preference, authenticated live service, physical Windows behavior and source-paired acceptance are still open.

Revision 186 implementation continuation (2026-11-17T18:06:08Z): added the separate pinned all-profile `GET /api/profiles/projects/tree?preview_limit=3` path with token/OAuth remote auth, native loopback ticket auth, a 60-second timeout and an 8 MiB response cap. It runs on a dedicated worker so the long aggregate scan cannot block other HTTP requests. Typed profile errors and project merge metadata are retained; aggregate session previews/lane rows without a valid owning profile are rejected, not opened under synthetic profile `all`. Partial profile errors render alongside the last good tree. A `projects.changed` event from any profile invalidates the all-profile snapshot; focus regain refreshes the visible tree. Tests cover the aggregate request path, cross-profile ownership/errors and cache invalidation. Remaining: projects.list consistency, project drill-in, local single-profile repository discovery, deletion tombstones, cross-gateway synthetic rows, live gateway, OS focus and paired acceptance.

### Revision 187 — refresh entered project and fence archive races

Continue PAR-0011 from fixed snapshot `8783054ef6cbafd86f10892241436862c1171a66`. When the selected project's overview node changes, refresh its hydrated `projects.project_sessions` payload without discarding the last good project view. Fence the response by project, profile, endpoint instance, authority epoch and navigation generation. Capture session-removal lifecycle generations before the read and filter rows still removed when the response arrives; preserve a later explicit restore edge. Apply the lifecycle guard to preview and nested group lanes.

Validation requires a deterministic overview-change refetch test and a delayed project response after archive proving the row is not reintroduced, plus full Rust/continuity validation, formatting, progress locator generation, package validation, ledger validation and diff check. Keep PAR-0011 partial. All-profile project entry, show-all 50-row paging, project-list consistency, local repository discovery, non-archive deletion, live Windows behavior and paired acceptance remain separate work.

Revision 187 implementation note (2026-11-17T18:39:07Z): overview-node changes now trigger a profile-scoped project hydration refresh while preserving cached rows. Successful archive/restore actions advance per-profile lifecycle generations, and the response filter rejects rows whose archive tombstone remains active. Headless tests cover refresh dispatch and stale archived-session filtering. PAR-0011 and 0/499 source acceptance remain unchanged.

### Revision 188 — project overview “Show all” and profile-safe paging

Continue PAR-0011 against the pinned Hermes Desktop source. The overview “Show all” action now hydrates only the selected profile's `projects.project_sessions` payload; in all-profile mode it opens the already aggregated tree locally and never sends a synthetic `profile=all` request. Hydrated rows are merged with the three-row overview preview, filtered against profile-scoped removal generations, and revealed 50 at a time with an accessible “Show more N sessions” control. Retry and loading states remain visible, and expanded nested repo/group copies are suppressed to avoid duplicate rows.

Focused tests cover the all-profile no-RPC route, profile-scoped hydration, 50/100/remaining page sizes, archive-race filtering, and accessible controls through a headless egui harness. PAR-0011 remains partial: the pinned source's larger result ceiling, projects.list consistency, all-profile detail hydration semantics, repository discovery, non-archive deletion tombstones, live runtime/Windows behavior and all source-paired acceptance remain open.

Revision 188 implementation note (2026-11-17T19:00Z): added the local aggregate route and single-profile show-all hydration/paging to the Sessions → Projects overview; the pinned source's 50-row page size is matched. The focused headless UI test confirms page expansion when the full control is within the harness viewport. No live gateway or visual source-pair evidence was recorded; strict acceptance remains 0/499.

### Revision 189 — persisted global project session preview preference

Continue PAR-0011 against pinned snapshot `8783054ef6cbafd86f10892241436862c1171a66`. Add the pinned `sidebarShowAllSessions` preference to Hermes Native's atomic UI preferences. Expose an accessible Sessions → Projects checkbox; toggling it refreshes the tree and requests `preview_limit=2000` while enabled or `3` while disabled. Apply the same setting to single-profile `projects.tree` and the all-profile aggregate REST path. When enabled, render all preview rows returned in the 2000 window and hide each project's separate hydration action; per-project hydration continues to reveal 50 at a time.

Validation requires preference persistence across workspace reload, UI toggle and refresh behavior at both limits, an all-profile 2000-limit request, visible expanded rows without a duplicate Show all action, and the complete Rust/continuity, format/check, progress-locator, package and task-state validations. This closes the native implementation gap for the global preference and request limit. Project-list metadata consistency, project deletion/discovery behavior, cross-gateway completeness, live service/runtime and source-paired Windows acceptance remain open.

Revision 189 implementation note (2026-11-17T19:20Z): implemented the persisted preference and accessible control, applied the source's 3/2000 preview limits to single-profile and all-profile project-tree reads, and verified expanded preview rendering, per-project 50-row paging compatibility and persistence. This is headless local evidence only; strict acceptance remains 0/499.

### Revision 190 — profile-scoped project-list pointer and tree separation

Continue PAR-0011 against pinned Hermes Desktop snapshot `8783054ef6cbafd86f10892241436862c1171a66`. Implement the explicit `projects.list` read using its `{projects, active_id}` contract and the active profile only. Refresh on connection, matching `projects.changed`, and focus recovery; never send `profile=all`. Fence receipts by request ID, profile, endpoint instance, authority epoch, and generation. Preserve the last successful list on transient failures, reject stale owner/generation results, and keep its `active_id` separate from the structural `projects.tree` snapshot. Use the list-owned active pointer to mark the active single-profile project in the Sessions overview. Keep PAR-0011 partial and the 499-row acceptance gate unchanged.

Pinned source references: `.staging/hermes-pinned-878305/apps/desktop/src/store/projects.ts#refreshProjects`, `.staging/hermes-pinned-878305/apps/desktop/src/types/hermes.ts#ProjectInfo`, and `.staging/hermes-pinned-878305/apps/desktop/src/app/chat/sidebar/projects/overview-row.tsx#isActive`.

Validation requires the explicit-profile gateway request/parser tests, a no-synthetic-all-profile test, stale-generation and stale-endpoint rejection, cache preservation on failure, distinct list/tree active IDs, a rendered active-project indicator, complete Rust and continuity suites, formatting, compile, fixed-scope progress generation, task-state validation, pinned package validation, and `git diff --check`. Full project metadata-to-tree reconciliation beyond the active pointer, cross-gateway synthetic rows, local repository discovery, non-archive deletion tombstones, live gateway/Windows behavior and source-paired acceptance remain open.

Revision 190 implementation note (2026-11-17): the typed gateway reads bounded project metadata from `projects.list` per explicit profile. Connect, matching project-change and focus-recovery paths refresh it. App receipts are fenced by profile, endpoint instance, authority epoch and generation; failed refreshes retain the last known good list, and stale endpoint responses cannot publish. The active-project indicator reads only the list snapshot and leaves the tree snapshot's `active_id` untouched. Headless gateway, cache/fencing and rendered UI tests provide local evidence; live service, physical Windows behavior and source-paired acceptance remain unverified.

### Revision 191 — confirmed explicit project removal

Continue PAR-0011 against the pinned Hermes Desktop snapshot. Add the explicit project-menu action for non-auto project nodes only. Require an in-app destructive confirmation that states project files and session data are retained. Send `projects.delete` to one verified writable profile; never send a synthetic `profile=all`. Optimistically remove the project from the list/tree caches, clear its active pointer, leave its drill-in view, and keep a profile-keyed project tombstone so already-started list/tree reads cannot reintroduce it. On a matching success, apply the returned project list and refresh the authoritative tree; clear the tombstone only when a current tree confirms the project is absent. On failure, restore the captured list/tree/detail state and remove the tombstone. Auto-discovered repos remain a distinct local-dismiss/Undo behavior and are not sent to `projects.delete`.

Pinned references: `.staging/hermes-pinned-878305/apps/desktop/src/app/chat/sidebar/projects/project-menu.tsx#useProjectActions`, `.staging/hermes-pinned-878305/apps/desktop/src/store/projects.ts#deleteProject`, `.staging/hermes-pinned-878305/apps/desktop/src/store/projects.ts#applyProjectTreePayload`, and `.staging/hermes-pinned-878305/apps/desktop/src/i18n/en_projects.ts#deleteConfirm`.

Validation requires exact explicit-profile RPC and response parsing, no synthetic all-profile request, auto-project exclusion, confirmation accessibility, success/active-pointer handling, failure rollback, drill-in exit/restore, stale pre-delete list/tree rejection and post-delete tombstone pruning, complete Rust/continuity/format/check/progress/task/package/diff validation. Local repo scanning, auto-project dismiss/Undo, full cross-gateway delete behavior, live service, Windows interaction and source-paired acceptance remain open. Keep PAR-0011 partial and 0/499 acceptance unchanged.

Revision 191 implementation note (2026-11-17T20:10:30Z): Hermes Native now exposes a confirmation-gated action only for explicit non-auto, non-placeholder projects. The `projects.delete` command requires the currently connected concrete profile; success uses the returned project list and requests a fresh authoritative tree. List/tree active pointers clear independently. A profile-keyed tombstone suppresses late list/tree rows and is pruned only when a current tree omits the ID. Failure restores prior list/tree/detail state. The confirmation states files and session data are retained. Focused coverage verifies exact wire params, rejection of `all` and auto-projects, optimistic state, rollback, stale-tree suppression and absence-based tombstone clearing. The full local Rust, continuity, format, check, progress, package, task-state and diff validations pass. Auto-project dismiss/Undo, local discovery, live service, physical Windows behavior and source-paired acceptance remain open; PAR-0011 remains partial with 0/499 source acceptances.

### Revision 192 — persistent auto-project hide and Undo

Match the pinned local `layout.ts#dismissAutoProject`, `restoreAutoProject`, and `filterVisibleProjects` contract. Persist dismissed auto-project IDs (auto IDs are repo-root paths) in the per-window Hermes Native UI preferences using the existing atomic preference writer. Filter only rows marked `isAuto`, including aggregate tree rows; an ID collision must never hide an explicit project. Provide an accessible “Hide from sidebar” row action only for auto projects. The operation is local preference state: never call `projects.delete`, scan disk, mutate project tree caches, or touch files/sessions. If the dismissed project is currently entered, exit its detail view. Show “Hidden from sidebar” with Undo for eight seconds, capturing the ID before the row disappears. Undo removes the ID and immediately makes the cached tree row visible. After the window expires, keep the hide persisted with no separate restore control, matching the source.

Validation requires persistence across workspace reload, idempotent hide/restore, auto-only filtering with explicit-ID collision, sidebar and scoped-detail behavior, accessible hide/Undo controls and expiry behavior, and a spy asserting zero gateway commands. Run full Rust and continuity suites, format/check, progress locator generation, task validation, pinned package consistency and diff check. Keep PAR-0011 partial, live/Windows/source-paired acceptance pending.

### Revision 193 — share auto-project dismissals across native windows

Correction from the pinned storage contract: `persistentAtom` uses the same app-origin localStorage across Hermes windows, so a dismissal is shared even though window layout preferences are independent. Keep `dismissed_auto_project_ids` in a dedicated profile-wide state file under the shared Hermes Native data directory, separate from each window's `ui-preferences.json`. Use bounded validated JSON, atomic temp-write/readback/rename, and a short cross-process writer lock so simultaneous hide/Undo operations merge instead of clobbering. Stale locks must be recoverable after process exit, and lock retries must be bounded with a contextual error. Each native window refreshes shared dismissal state on a bounded low-frequency poll while visible; own writes publish immediately. All window views filter only auto rows. Validate two independent Workspace instances, persistence/reload, concurrent add/remove preservation, stale-lock recovery, failure atomicity, zero gateway mutation, and accessible eight-second Undo. Preserve independent Dock layouts and other UI preferences.

### Revision 194 — keep effort estimates unavailable when remaining task sizes are unknown

Keep progress reporting evidence-qualified. A phase ETA may be calculated only when it has at least three positive, size-normalized observed samples and every remaining task in that phase has a positive size estimate. If remaining tasks exist but any size is missing, return a null ETA with an explicit unavailable status and the IDs of tasks needing estimates; never treat missing values as zero. Preserve the pinned 499-row denominator, separate the 33/59 historical checklist, and keep project-wide elapsed time and critical path unavailable unless their authoritative start/dependency evidence is recorded.

Validation: add an isolated repository test with three measured phase samples and a remaining task without a size, proving the estimate remains unavailable; then add a positive task size and prove the EWMA result is calculable. Run the full continuity suite, CLI schema/status/progress validators, parity progress generator, and diff check. Do not claim elapsed project time or a project-wide ETA from the parity row count.

### Revision 195 — source-backed local and remote repository discovery plan

Pinned snapshot 8783054ef6cbafd86f10892241436862c1171a66 confirms native repo discovery is still absent. Source implementation: .staging/hermes-pinned-878305/apps/desktop/src/store/projects.ts scanAndRecordRepos; scanner .staging/hermes-pinned-878305/apps/desktop/electron/git-repo-scan.ts scanGitRepos; triggers in apps/desktop/src/app/chat/sidebar/index.tsx; settings save trigger in apps/desktop/src/app/settings/config-settings.tsx; host RPCs in .staging/hermes-pinned-878305/ui_gateway/methods_config.py.

Implement in this order:

1. Add a native Workspace Settings screen for desktop.repo_scan_enabled, desktop.repo_scan_roots, and desktop.repo_scan_exclude_paths, preserving active-profile scope and existing config merge/save behavior. Default enabled to true unless explicitly false; empty roots remain a no-op. Never silently scan the home directory.
2. Add a bounded, deterministic local scanner for configured roots only: max depth 3, normalized/deduplicated roots, segment-aware exclusions (case-insensitive on Windows), hidden and junk directory skips, valid .git directory plus readable .git/HEAD, nested-repository boundary, and bounded concurrency. Use temporary fixture directories in tests; never crawl the operator's home during validation.
3. For local profiles, capture the profile and policy before scanning, send projects.record_repos with the exact policy/repo payload, fence stale results by gateway/profile/policy generation, and refresh only if the original project context is still active. Identical and in-flight policy signatures must not rescan unless forced. Disabled policy records an empty repository list without invoking the scanner.
4. For remote profiles, never inspect local paths. Request host projects.discover_repos with scan: true, require a repos field, and refresh the tree only on a successful same-profile response. Failed or malformed scans retain the prior tree and expose an error/retry state. All-profiles mode skips discovery; never issue mutations against synthetic profile all.
5. Trigger discovery after the single-profile grouped-project tree's initial refresh, on visible focus/wake with the pinned 30-second heavy-scan throttle, and after an active-profile discovery-policy change. Keep all-profile views read-only for discovery.

Target files: add apps/hermes-native/src/repo_discovery.rs; extend the settings route/UI and async state in apps/hermes-native/src/app.rs; extend profile-scoped config transport, repo-scan RPC/events, and request fencing in apps/hermes-native/src/gateway.rs; update module wiring, parity locators, completion overview and logs.

Acceptance tests: config default/empty-root behavior; normalization and Windows path containment; depth/exclusion/hidden/junk/nested repo and malformed Git directory cases; deterministic/deduplicated results; local disabled and exact policy payload; captured-profile and stale-generation rejection; remote scan success/failure/malformed response with cache preservation; no local filesystem access in remote mode; no discovery in all-profile mode; settings save triggers exactly when the active policy signature changes. Run focused plus full Rust/continuity, format/check, progress generator, task/schema, package and diff validations. Keep PAR-0011 partial and all 499 strict source-pair rows pending until separately paired against Windows Hermes screenshots and runtime behavior.

This is the next implementation plan; it does not claim discovery exists. The codebase currently has neither a native settings route for these three policy keys nor local scan integration.

Revision 195 implementation note (2026-11-17T21:02:16Z): added and wired `repo_discovery.rs` with configured-root-only scanning, depth-three traversal, path normalization/deduplication, Windows-aware segment exclusions, hidden/junk/media pruning, and nested repository boundaries. Six temporary-fixture tests pass. A malformed `.git` directory with unreadable `HEAD` is treated as a traversal boundary but not a repository, matching the pinned behavior. This is only the local scanner core: settings, config transport, gateway RPCs, profile/generation fencing and UI triggers remain unimplemented, so PAR-0011 remains partial and no requirement evidence row is promoted.

### Revision 196 — repository discovery integration and calibrated progress checkpoint

Implementation continuation of Revision 195 against pinned source 8783054ef6cbafd86f10892241436862c1171a66. Hermes Native now has profile-scoped repository-scan settings load/save, configured-root local scanning dispatched off the UI thread and recorded through projects.record_repos, remote-host projects.discover_repos(scan=true), single-profile-only behavior, stale-generation/profile/policy fencing, deduplicated policy triggers, and settings/focus hooks. All-profile settings remain read-only and discovery is skipped there. No implicit home-directory scan is introduced.

Validation on 2026-11-17: repo-config/local-scan gateway tests 4/4; scanner tests 7/7 (the Unix-only .git symlink case is not run on Windows); settings overlay tests 2/2; complete Rust feature suite 294 library + 15 automation protocol + 3 launcher tests passed; provider-continuity tests 16/16; cargo check --all-targets, cargo fmt --check, pinned package validator (565 rows), generated overlay, and git diff --check passed. The package validator skipped optional PyYAML parsing because PyYAML is absent.

Progress remains dimensioned: 23/499 requirements reviewed (4.6% review coverage), 6 implemented locally, 17 partial, 476 unknown; 0/499 accepted, 499 runtime-unverified and 499 visual pairs unpaired. This feature does not increase review coverage or count as live/source-paired proof. PAR-0011 remains partial. Remote live gateway success/failure/cache behavior, actual Windows filesystem/focus behavior, visual matching, remaining project-list reconciliation and all-profile nested hydration require more work. Project-wide ETA and critical path remain unavailable because authoritative dependency/sizing evidence is incomplete.

### Revision 197 — refresh project tree after successful repository discovery

A source-to-code audit found that the discovery success handler called the ordinary project-tree loader, which intentionally returns early after a profile tree is marked loaded. A successful repo scan could therefore record repos on the host yet leave them invisible in the sidebar until an unrelated refresh. The completion path now invalidates the captured profile's loaded marker and older pending tree request, then starts a request-fenced refresh while retaining the last good tree until a new snapshot settles. Failure leaves the cached tree intact and surfaces an error; late success for a profile that is no longer current is discarded.

Deterministic tests cover: successful discovery forcing a tree request after cache load; failure preserving cached state and exposing the error; a previous-profile receipt causing no refresh; exact remote projects.discover_repos params and valid repos response; malformed response rejection; and all-profile refusal. Validation: the all-target feature suite passed 298 library + 15 protocol + 3 launcher tests. Remote live gateway receipts, physical Windows scan/focus behavior, source-paired screenshots, and whole-PAR-0011 acceptance remain open. Sequential Rust traversal versus source's up-to-32 directory concurrency has not been benchmarked; do not imply latency parity.

### Revision 198 — expand evidence review for pinned workspace and pane behavior

Read-only audits against the fixed PAR matrix and pinned Hermes source mapped additional local evidence for built-in sidebar orientation profiles, Simple/Advanced mode, source layout recipes, layout persistence, session-pane hide/close/restore, Dock tab context menus, active-tab persistence and close-policy handling. The implementation overlay now records 34/499 reviewed (6.8%): 6 implemented locally, 28 partial, 465 unknown. PAR-0012, 0013, 0014, 0024, 0027, 0028, 0030 and 0031 remain unknown in the overlay; missing explicit controls/deep-link behavior require implementation or stronger mapping before classification. The new partial rows preserve specific gaps such as custom named profiles, physical restarts, keep-alive resource semantics and complete context menus.

Validation used existing passing full-suite evidence: 298 Rust library + 15 protocol + 3 launcher, continuity 16/16, plus current reproducible progress generation. The output preserves 0/499 acceptance, 499 live states unverified, 499 visual pairs unpaired, and unavailable ETA/critical path. The 34-row review is not completion. Next code gate: source-map and implement the missing semantic session-sidebar and file-browser visibility controls (PAR-0013/0014), then add focused headless state and interaction tests.


### Revision 199 — persisted semantic sessions and file-browser visibility

Implement the pinned semantic controls for the sessions sidebar and file browser, separate from the source's positional left/right edge-fold controls. Native toolbar buttons, the shared typed `toggle_pane` action, and Ctrl/Cmd+B / Ctrl/Cmd+J route through the same app handler. Visibility persists across Simple/Advanced mode changes and workspace reload. The Sessions panel uses DoofusDock `HideOnly`; because a required source profile region cannot be assigned an empty panel set, profile projection restores the required Sessions panel first and then closes it through a revision-checked Dock operation when the persisted state is hidden. Legacy preference files migrate file-browser visibility from the pre-existing `pane_open.files` flag.

Headless tests prove hidden/show round-trip, persisted reload, mode preservation, retained Workspace panel, and typed agent action behavior. Progress now maps PAR-0013 and PAR-0014 as **partial**, increasing evidence review to 36/499 (7.2%): 6 implemented, 30 partial, 463 unknown. This does not advance the strict gate: 0/499 source acceptance, 499 live-runtime states unverified, and 499 visual pairs unpaired. Remaining gaps include positional folding against arbitrary rearranged trees, narrow overlay behavior, physical Windows keyboard/pointer behavior, live runtime and source-paired acceptance.

Validation: 300 Hermes library tests, 15 automation protocol tests, 3 launcher tests, 16 continuity tests; format, all-target check, fixed-scope overlay generation, task-state validation, pinned supplemental validator and diff check. The supplemental 491-row validator is structural only and is not a parity completion measure.


Validation addendum (2026-11-17T22:17:00Z): after adding the legacy preference migration regression, the final all-target suite passed 301 library + 15 automation protocol + 3 launcher tests; continuity passed 16/16. All checks listed above passed.


### Revision 200 — canonical positional group minimize/restore dependency

The PAR-0013/0014 semantic toggles now persist and are available to people and automation, but pinned titlebar behavior has a second positional contract. `.staging/hermes-pinned-878305/apps/desktop/src/store/layout.ts#toggleLeftSide` and `#toggleRightSide` inspect the live root-row layout, minimize the outer leaf group physically left/right of the main pane, and restore that same group. Ctrl/Cmd+B is pane-semantic for Sessions; Ctrl/Cmd+J folds the physical right side when present, then falls back through the source's file-browser/terminal behavior. Pane flips and arbitrary rearrangement can make the physical side differ from Sessions/Files identity.

Hermes Native depends on DoofusDock core revision `f6eb49b9e488f4e851d8d3abe18e95d296201bba`. That core models Tabs, DocumentWell, Split, Placeholder and Extension nodes and supports per-panel `AutoHide`, but has no group-minimized state or canonical group-minimize operation. Per-panel auto-hide would not match the source's retained group rail/tab identity and is not accepted as a parity substitute. The DoofusDock checkout is independently dirty; any required core change must be isolated from those operator-owned edits and validated against the exact dependency revision before Hermes integration.

Next implementation contract: extend DoofusDock with versioned canonical group-minimized state and a revision-checked `SetGroupMinimized` operation that participates in persistence, undo/redo, snapshots/diffs, validation, renderer projection and restore affordances. In Hermes, resolve left/right outer groups from the live tree and use those canonical operations for titlebar edges; preserve semantic-pane shortcut behavior and source fallbacks. Cover normal/flipped arrangements, arbitrary pane movement, Browser main-placement, nested splits, terminal-bottom fallback, main outermost, round-trip identity/active tab, persistence/restart and revision conflicts. Then perform Windows source-paired visual/input acceptance. Do not use an approximate per-panel auto-hide implementation to claim this row complete.

PAR-0013 and PAR-0014 remain partial. 36/499 rows have mapped evidence (6 implemented, 30 partial, 463 unknown); 0/499 formal acceptances, all runtime states unverified, all visual pairs unpaired. Separately, the local repo scanner is still sequential while the pinned Electron scanner caps recursive workers at 32; because native scanning already runs off the UI thread, measure deterministic temporary high-fan-out fixtures and report p50/p95/count before deciding whether concurrency changes user-visible parity.


### Revision 201 — explicit process and external-operation handoff records

The versioned manifest already contains `active_processes` and `external_operations`, but the portable CLI cannot register or update either collection. Add lease- and revision-checked `process record` and `operation record` commands that upsert one strictly typed record by stable ID, require an explicit state (`running`, `stopped`, or `unknown` for processes; `running`, `succeeded`, `failed`, or `unknown` for external operations), and append an audit event through the existing atomic operation protocol. Never infer that an agent, build, test, server, or other external operation stopped when its provider/session disappears. Include the records in `status --json` so an incoming provider can reconcile them before continuing.

Records may include process ID, kind, provider/model, optional OS PID, state, observation timestamp and a short note; external-operation records include stable operation ID, kind, owner, state, timestamp, note and repository evidence references. Do not store credentials or raw transcripts. Bounded schemas must reject unknown fields, duplicate IDs, invalid provider/state values, invalid evidence locators and oversized notes. Retrying the same request ID with different contents must fail; exact retry must be idempotent. Handoffs must retain both record collections.

Validation: isolated-repository tests for process and operation upsert, repeat-request idempotency, unknown-state preservation across Codex → Antigravity handoff, invalid/duplicate records, and stale lease refusal; run the full 16-case continuity suite, CLI schema/status validation, `git diff --check` and the progress report. This does not claim automatic process discovery; providers must explicitly record observations. Keep the 499-row parity denominator and acceptance states unchanged.


### Revision 202 — vendor pinned DoofusDock group minimize and wire Hermes restore rails

Vendor `doofusdock-core` and `doofusdock-presentation` from the already-pinned DoofusDock revision `f6eb49b9e488f4e851d8d3abe18e95d296201bba` beside the existing vendored egui renderer. Keep crate source/license provenance in each vendor note and use repository-relative Cargo patches; do not edit the dirty DoofusDock main checkout, alter the pin, commit, or push.

In Hermes, retain each tab group's canonical `minimized` state in UI traversal, render minimized groups as visible title rails with accessible buttons, and restore the selected tab with one revision-checked transaction. Add a context-menu minimize action. Ctrl/Cmd+B and Ctrl/Cmd+J first inspect the live root horizontal split and fold an eligible direct edge Tabs group only when another root-row child contains a main surface; if no eligible group exists, use the existing semantic Sessions/Files fallback. Main-surface identity follows the pinned source (`workspace`, `session-tile:*`, `route-tile:*`), so Browser preview placement does not misclassify it as main.

Validation: vendor manifests resolve offline through the locked workspace; compile all targets; unit-test minimized group preservation and execute the full Hermes Native feature suite. Preserve strict parity state: this establishes a local implementation slice only. Titlebar edge controls, nested/hidden-side owner reopening, narrow viewport behavior, arbitrary layout/source visual pairs, and live Windows interaction remain open.

Validation addendum (2026-11-17T23:23:50Z): `cargo check --workspace --all-targets --locked` passed; `cargo test -p hermes-native --all-targets --features agent-automation --locked --quiet` passed 303 library + 15 automation + 3 launcher tests; provider continuity passed 18/18; implementation progress regenerated at 36/499 reviewed (6 implemented, 30 partial, 463 unknown; 0 accepted); task state validated at revision 71 / ledger revision 9; `git diff --check` passed with only repository-wide LF-to-CRLF notices. One initial compile/format attempt caught an invalid let-else parse; the expression was parenthesized and the full checks then passed.


### Revision 203 — accessible positional side controls in the Hermes titlebar

Expose dedicated “Hide/Show left side” and “Hide/Show right side” controls in Hermes Native's top titlebar band. Their state reads the same eligible live root-row group used by Ctrl/Cmd+B/J; when no physical edge group exists, labels and actions use the semantic Sessions/Files fallback. Buttons and shortcuts dispatch through one `toggle_positional_side` handler. Keep the semantic pane toolbar controls available as distinct actions.

Validation: headless AccessKit/egui test finds both side controls, clicks the right fallback, observes the file-browser state change and updated accessible label; root-edge canonical toggle test proves group minimize/restore retains the active tab. Run the full feature suite, workspace check, format, continuity, fixed-scope progress generator, task validator and diff check. Do not promote source acceptance or visual pairing.

Validation addendum (2026-11-17T23:33:53Z): all-target Cargo check passed; full feature suite passed 304 library + 15 automation + 3 launcher tests; provider continuity passed 18/18; fixed-scope generator remains 36/499 reviewed (6 implemented, 30 partial, 463 unknown; 0 accepted); task validator revision 72 / ledger revision 9 is valid; `cargo fmt --all -- --check` and `git diff --check` passed. Headless titlebar interaction covers button visibility, click, semantic fallback state and refreshed accessible label. No source-paired or live Windows acceptance was claimed.


### Revision 204 — semantic-owner cross-restore for collapsed physical sides

Keep semantic Sessions/Files visibility independent from physical left/right collapse. Persist the collapsed physical-side set, derive a presentation-only layout that removes collapsed root-side children while leaving the canonical Dock document and node identities untouched, and when a positional edge is restored reopen its semantic owner based on the live tree. If preference persistence fails after a canonical group restore, compensate by re-minimizing the same group. Preserve the active tab and revision-checked mutation behavior.

A focused headless regression constructs Workspace + right-side Files/Terminal tabs, hides Files semantically, verifies the canonical tree and active tab remain unchanged while the presentation omits the hidden side, then restores the physical right edge and verifies Files reopens with the same group ID/active tab and persisted state.

Validation addendum (2026-11-17T23:52Z): focused test passed; `cargo test --workspace --locked` passed 165 Hermes library + 3 launcher tests; `cargo fmt --all --check` passed. The stricter automation-feature suite, continuity/checkpoint validators, and final diff review are pending. Fixed-scope parity remains 36/499 reviewed (6 implemented, 30 partial, 463 unknown; 0 accepted); no live Windows or source-paired acceptance is claimed.

Validation addendum (2026-11-17T23:56:59Z): `cargo check --workspace --all-targets --locked` passed; the full `agent-automation` feature suite passed 305 library + 15 automation + 3 launcher tests; continuity passed 18/18; progress generator reports 36/499 reviewed (6 implemented, 30 partial, 463 unknown; 0 accepted); task-state validator passed revision 74 / ledger 9; supplemental package validator passed with 491 pending capabilities; Python compilation, format and `git diff --check` passed. Only existing dead-code warnings and Git LF→CRLF notices were emitted. No live UI was launched.


### Revision 205 — source root-row lookup and nested-edge fallback

Extend the positional and semantic-side helpers to resolve Hermes' main-containing horizontal root row when it is a direct child of a column root, matching pinned `tree/store.ts#rootRow`. Keep the physical fold limited to an eligible direct edge leaf; when the edge is a nested split, preserve the canonical tree and use the semantic pane fallback. Apply collapsed-side projection inside the resolved row while retaining the outer column layout. Map fallback ownership using the active advanced/simple sidebar orientation.

Headless regressions cover Files cross-restore in a column-root layout, presentation pruning of the nested row, identity and active-tab preservation, and fallback on a nested split edge. The pinned source audit confirms a nested row under a column root is supported, but a split occupying the physical edge is not a foldable group.

Validation addendum (2026-11-17T23:57Z): focused tests for column-root cross-restore and nested-edge fallback passed. Full feature-suite revalidation, all-target check, continuity and state checkpoint are pending. Strict parity remains 36/499 reviewed with 0 accepted; no visual or Windows acceptance is claimed.

Validation addendum (2026-11-18T00:09:45Z): final headless validation passed: `cargo fmt --all -- --check`; `cargo check --workspace --all-targets --locked`; 307 Hermes Native library + 15 automation protocol + 3 launcher tests; provider continuity 18/18; progress generator 36/499 reviewed (6 implemented, 30 partial, 463 unknown; 0 accepted); task validator revision 75 / ledger 9; supplemental package validator 491 pending; Python compile; `git diff --check`. Focused cross-restore and nested-edge fallback tests both passed. Existing dead-code warnings and Git line-ending notices remain. No UI was launched.


### Revision 206 — narrow viewport pane overlays

Match the pinned Desktop narrow breakpoint (`SIDEBAR_DOCK_MIN_WIDTH_PX=640`, max-width `639.98px`) in the usable native content area. At narrow widths, render edge-side dock groups out of the normal DoofusDock projection and expose Sessions/Files as a transient overlay. The overlay follows the semantic pane's physical side under the active sidebar orientation, opens from the matching 6 px screen edge, closes on pointer exit while unpinned, supports pin/unpin, Close and Escape, and offers pane tabs when Sessions and Files share a canonical tab group. Narrow toggles must not mutate `LayoutDocument` revision or persisted preferences; wide toggles continue through the canonical Dock workflow. Keep native behavior aligned with the source's no-backdrop model.

Headless regressions cover narrow Sessions and Files overlay toggles with unchanged canonical revision, close control, the 640 px host boundary, and a wide canonical pane toggle. Validate the full Hermes Native automation-feature suite, workspace all-target check, continuity suite, fixed-scope progress generator, both task/package validators, formatting and diff checks. Keep PAR-0013/0014 partial: physical Windows pointer/keyboard interaction, all mixed-pane group cases, live runtime and source-paired screenshots remain open; do not infer formal acceptance from these local tests.

Validation addendum (2026-11-18T00:27Z): narrow Sessions/Files overlay and Close interaction passed, 640 px usable-content boundary passed, and wide canonical pane toggle passed. Full feature suite passed 310 library + 15 automation + 3 launcher tests; continuity 18/18; all-target check, task validator revision 76 / ledger 9, supplemental validator 491 pending, progress generator 36/499 reviewed (6 implemented, 30 partial, 463 unknown; 0 accepted), formatting and diff checks passed. No native window was opened. Windows pointer behavior and source-paired visual receipts remain pending.


### Revision 207 — pinned radial docking drop geometry and P0 evidence mapping

Port the fixed Hermes snapshot's `drag-session.ts#radialPosition` rule for panel drops. Normalize pointer coordinates to [-1, 1], target center when radial distance is below 0.62, and otherwise choose the dominant axis, resolving exact corner ties horizontally as the source does. Keep canonical mutation on release through the current DoofusDock `CenterPanel` / `SplitPanel` transaction and split-resize path. Add geometry tests for square, wide and tall zones, center-radius boundaries and corner resolution.

Map PAR-0007 and PAR-0008 as partial only after linking the pinned drag/sash source, existing native dock transaction and pointer/resize tests. Retain explicit gaps: per-panel rather than source whole-zone targets, no Shift spanning/merging or selected tab-block drag, no source insertion caret/tear-off slack, and physical Windows/source-paired evidence. PAR-0009 remains unreviewed until its exact source behavior is established. Update current evidence counts without treating review coverage as completion or changing formal acceptance.

Validation addendum (2026-11-18T00:41Z): pinned radial-geometry regression passed; full feature suite passed 311 library + 15 automation + 3 launcher tests; all-target check passed; provider continuity passed 18/18 after updating its review-count assertion to derive from the CSV rather than hardcode the prior count; progress now 38/499 (6 implemented, 32 partial, 461 unknown; 0 accepted); supplemental validator 491 pending; Python compile passed. Final format, diff and checkpoint validation are in progress.


### Revision 208 — reveal every native built-in collapsible pane at narrow width

The pinned narrow overlay source resolves every live collapsible pane and exposes its same-zone mates. Extend the native narrow overlay from Sessions/Files to the complete built-in source set: Sessions, Files and Review. Derive the side's edge reveal from the live canonical tree; include Review in the same-zone overlay tab list and title; route the narrow Review control through transient reveal state. Match the source's 237px default pane width with an 85vw cap. The overlay stays presentation state and does not mutate `LayoutDocument` or preferences.

Validation: headless narrow interaction opens Review, observes its visible title, and proves the canonical revision remains unchanged. Keep PAR-0013/0014 partial. Dynamic collapsible contributions such as the Bots plugin, source reveal-alias event semantics, live zone-width overrides, physical Windows interaction, and source-paired acceptance remain open.

Validation addendum (2026-11-18T00:54Z): focused `narrow_pane_overlay_is_transient_below_dock_breakpoint` passed 1/1 with `agent-automation`; `cargo fmt -p hermes-native -- --check` passed. A first no-feature command selected zero tests, then an initial formatting check and unsupported `Node::is_visible` assertion failed; formatting and assertion were corrected and the feature-enabled focused regression passed. Full suite, all-target check, continuity, current progress generation, task/package validation and final checkpoint remain pending.

Validation addendum (2026-11-18T00:58:21Z): final validation passed: 311 library + 15 automation + 3 launcher tests; `cargo check --workspace --all-targets --locked`; provider continuity 18/18; progress 38/499 (6 implemented, 32 partial, 461 unknown, 0 accepted); task schema/state validation revision 79 / ledger 9; supplemental package validator 491 pending; Python compilation; rustfmt; and `git diff --check`. Existing dead-code and line-ending warnings remain. Task checkpoint is being advanced after this documentation and execution-log update. PAR-0013/0014 remain partial; Bots/dynamic collapsibles, alias event semantics, live zone-width overrides, Windows interaction and source-paired acceptance remain open.


### Revision 209 — expose pinned pane reveal aliases to the agent control surface

The pinned pane registration uses the source IDs `chat-sidebar` and `file-browser` as reveal aliases for Sessions and Files. Normalize those aliases in the shared `toggle_pane` action, publish them in the typed action schema, and keep the same handler for human/agent parity. Narrow actions continue to update only transient overlay state; wide actions retain the canonical `DockingService` toggle. The Review title also resolves through the common panel-title helper.

Validation: the headless narrow UI test invokes both source aliases and verifies their resulting overlay identities without a canonical revision change; the protocol test invokes `file-browser` through `app.action.execute`; action catalog assertions include both names. This maps two pinned aliases and does not claim a generic event bus or dynamic pane contribution support.

Validation addendum (2026-11-18T01:10Z): the action catalog, narrow egui interaction and automation protocol alias tests pass; full validation is in progress. The first protocol run caught stale expected state generations in downstream rejection assertions after the accepted alias action. Updated those fixtures and both focused feature tests now pass. Remaining: Bots as a real plugin pane, arbitrary contribution aliases and explicit reveal open/close modes, source zone width overrides, physical Windows and source-paired acceptance.

Validation addendum (2026-11-18T01:11:18Z): full validation passed: 311 library + 15 automation protocol + 3 launcher tests; `cargo check --workspace --all-targets --locked`; provider continuity 18/18; progress 38/499 (6 implemented, 32 partial, 461 unknown, 0 accepted); task validator revision 81 / ledger 9; supplemental package validator 491 pending; Python compilation; rustfmt; and `git diff --check`. The alias tests verify the source `chat-sidebar`/`file-browser` names through the shared UI and automation paths. Existing dead-code and line-ending warnings remain; no UI or live gateway was opened. Local implementation remains partial.


### Revision 210 — source-identified Hermes Bots pane and profile roster

Port the pinned `hermes-bots:pane` as a real, typed native DoofusDock panel. Register it as `HideOnly`, place it in the Sessions tab group across each native layout profile, use the pinned 260 px pane width contract, and expose the same toggle through the human toolbar and the shared agent action (`hermes-bots:pane`, with a concise `bots` alias). Below the dock breakpoint, reveal it only in transient overlay state.

Read the active gateway/profile's pinned `profiles.list` with an explicit profile parameter and no session pointers. Bound and validate the returned profile rows, display Loading / Error / Empty / populated states, refresh at five-second intervals while visible, retain the last good same-profile roster on transient errors, and reject responses after profile, endpoint, authority epoch or request generation changes. Publish the visible roster to the native automation state so an agent can inspect what the person sees.

This is a read-only first vertical slice, not Bots parity. The pinned source also enforces the pane back into the Sessions group at boot, conditionally registers it with the Bot Mode plugin, uses exact profile routes, merges `host.agents()` across connections, and supports bot creation/edit/deletion, search, filters, groups, activity and source-health states. Those behaviors, exact pane/zone sizing, runtime, physical Windows and source-paired acceptance remain explicit gaps. Keep PAR-0013/0014 partial and all formal acceptance pending.

Validation: parser tests reject malformed, duplicate, control-bearing and overlong roster data; a local WebSocket fixture asserts `profiles.list` and exact active-profile scope; app tests verify endpoint/profile fencing, last-good retention, the agent snapshot and rendered roster; layout tests assert HideOnly policy, active Sessions tab grouping and every profile's Bots assignment. Run the full Hermes automation-feature suite, locked workspace check, continuity validator, progress/package/task validators, format and diff checks. Do not open the installed app or live gateway.

Validation addendum (2026-11-18T15:14:31Z): full Hermes feature suite passed (317 library + 15 automation protocol + 3 launcher tests); locked workspace/all-target check passed; provider continuity tests passed 18/18; progress generator reports 38/499 reviewed (6 implemented, 32 partial, 461 unknown, 0 accepted); supplemental validator reports 491 pending; task state validates at revision 83 / ledger 9; Python compilation, rustfmt and diff checks passed. A first compile caught a partial-move error in the aggregate-profile message and a first progress-generation attempt used a nonliteral source locator; both were corrected before the passing validation. No installed app or live gateway was opened. Durable checkpoint follows the execution and change logs.


### Revision 211 — open Files preview on file-row activation

The pinned `apps/desktop/src/app/right-sidebar/files/tree.tsx#handleActivate` sends file activation to the preview callback on click, double-click and Enter, independently of row selection; it suppresses activation while that exact file is being renamed. Native Files now routes a file row's `response.clicked()` through one selection/open-path transition so the existing `HermesApp::files_panel` opens the dynamic preview using `Workspace::open_file_preview`. Folder clicks retain their current expand/collapse behavior, and preview panes continue to use the canonical DoofusDock descriptor.

Validation: focused activation transition test passed; full feature suite passed 318 library + 15 protocol + 3 launcher tests; workspace check, continuity 18/18, progress generator, package validation, rustfmt and diff checks passed. This slice has no dedicated PAR row, so evidence coverage remains 38/499 and acceptance remains 0/499. The focused test does not synthesize actual egui pointer/Enter events. Rename suppression, context actions, remote Files behavior, keyboard activation, Windows runtime and source-paired visuals remain open.


### Revision 212 — route Scheduled Jobs through its overlay host

Pinned `apps/desktop/src/app/routes.ts#APP_ROUTES` declares `/cron` as an overlay. Native already had a profile-scoped `cron_content`, but `show_route_overlay` rendered a generic “Connect to Hermes” message over it, and `workspace_content` continued painting the overlay behind the modal. Overlay routes now skip background page rendering, and the `/cron` modal invokes the existing Cron renderer. The headless route-level regression asserts the generic fallback is absent and the scheduled-jobs list and details render from the modal route.

Focused route test passed after the change. Full feature/workspace/continuity/progress/package/format/diff validation is recorded after this revision. This is local route reachability evidence; source-paired visuals, Windows/live gateway and all Scheduled Jobs acceptance remain pending. Command Center remains an identified major route gap.


Validation addendum (2026-11-18T15:32Z): Revision 211 Files activation and Revision 212 Scheduled Jobs route-host regressions both pass. Full feature suite passed 318 library + 15 automation protocol + 3 launcher tests; locked workspace/all-target check passed; continuity passed 18/18; progress remains 38/499 (6 implemented, 32 partial, 461 unknown, 0 accepted); supplemental package validator passed with 491 pending; Python compilation, rustfmt, diff check and task validation revision 85 / ledger 9 passed. The validator was first invoked at the wrong path, then rerun successfully from the pinned reference package. No installed app or live gateway was opened.


### Revision 213 — Command Center Sessions overlay

The pinned `apps/desktop/src/app/command-center/index.tsx#SECTIONS` orders the route tabs Sessions, System, Usage, Maintenance and stores the active section in the `section` query. Native now renders Command Center inside the actual overlay host, seeds the selected section from `/command-center?section=...`, refreshes the canonical profile session list when entered, searches session title/ID, sorts by latest activity, and opens a selected session through the shared `RegisteredUiAction::OpenSession` with the session profile. This keeps opening behavior common to human and agent controls.

The modal presents the four source section controls; System, Usage and Maintenance are explicitly marked incomplete. Pin/unpin, export, confirmed delete, profile-union/truncated-page loading and exact 180 ms debounce are not ported in this slice. Focused headless coverage drives the real `draw`/overlay host, filters a two-session fixture, and verifies the profile-aware route transition. This slice does not map a new fixed matrix row; progress remains 38/499 and formal acceptance remains 0/499.


Validation addendum (2026-11-18T15:43Z): Revision 213's Command Center Sessions route, filtering and profile-aware open regression passed. Full feature suite passed 319 library + 15 automation protocol + 3 launcher tests; locked workspace/all-target check passed; continuity 18/18; progress remains 38/499 reviewed (6 implemented, 32 partial, 461 unknown, 0 accepted); pinned package validator passed with 491 pending; Python compile, rustfmt, diff and task validation revision 86 / ledger 9 passed. Files activation and Cron route changes also remain in the full suite. Existing dead-code and LF-to-CRLF warnings only. No installed Hermes or live gateway was opened.


### Revision 214 — Command Center session pin action

Extend Revision 213's Sessions row with Pin/Unpin. The button uses the row's current server-backed `SessionSummary.pinned` value, is disabled when the gateway is offline or the profile-owned pin request is pending, and calls the existing `start_session_pin_update` path. That path applies the native exact-session/profile identity, receipt fencing and canonical pin-order persistence; no second pin store is introduced.

The route-level egui test now checks the accessible Pin action and offline disabled state. The connected mutation receipt remains covered by the shared handler's existing tests, but no live gateway action was executed. Command Center export, confirmed delete, cross-profile union/load-more, System/Usage/Maintenance and exact route-query updates remain open. No fixed-snapshot row or acceptance count changes.


### Revision 215 — Command Center System status and logs

The pinned Command Center System view loads the active profile's `/api/status` and `/api/logs` through the profile-scoped authenticated gateway HTTP path. Log requests select one of the four source files and ALL/INFO/WARNING/ERROR levels with a bounded 200-line window. Native validates bounded response fields, rejects unsupported filters and unsafe content, and fences completion by request, active profile, endpoint instance, authority epoch, generation, and selected filters. Same-owner cached status remains visible during a refresh or transient error. The modal displays gateway running/stopped state, Hermes version, active session count, heartbeat/exit details when provided, selectable recent logs, and local text search.

Focused validation passes for the remote-authenticated profile-scoped status/log wire contract and the real egui overlay rendering a matching cached status and log snapshot. The prior full suite/checkpoint does not include this slice; full validation is recorded below after it runs. Command Center Usage and Maintenance, source export/delete/pagination and exact query/debounce behavior remain open. This does not change fixed-snapshot review or formal acceptance counts; live service, Windows, and source-paired acceptance remain pending.


Validation addendum (2026-11-18T16:02:41Z): focused authenticated HTTP and real-overlay System tests pass. Full suite passed 321 library + 15 automation protocol + 3 launcher tests; locked workspace check passed; continuity 18/18; progress remains 38/499 reviewed (6 implemented, 32 partial, 461 unknown, 0 accepted); pinned package validator reports 491 pending; tools compileall, rustfmt and diff checks passed. No live gateway or installed UI was opened. The UI fixture initially used the wrong selected log level and was corrected before the passing rerun.


### Revision 216 — Command Center Usage analytics

The pinned `apps/desktop/src/app/command-center/index.tsx` selects 7-, 30- and 90-day ranges (30 by default), reloads on section entry/range change, and binds bare `r` to refresh unless a modifier or editable control owns keyboard input. It renders session/API/input-output totals, a daily stacked input/output token chart, six top models and six top skills, with loading, empty and retained-data refresh-error states. The wire helper in `apps/desktop/src/api/models.ts` calls `/api/analytics/usage?days=N`; the backend response is typed in `apps/desktop/src/types/hermes.ts`.

Native now reads the bounded analytics response from the active profile's authenticated gateway HTTP worker and explicitly attaches that profile to the query. Only the pinned 7/30/90 ranges are admitted. Response arrays, text, dates, percentages and finite nonnegative costs are validated. UI completion is fenced by request ID, period, profile, endpoint instance, authority epoch and generation. The last-good cache stays scoped to its gateway owner and remains visible across period refreshes, matching the source; only the requested period's current response may replace it. The real overlay renders the summary, daily chart and top-six model/skill lists; changing period or pressing bare `r` requests a refresh.

Focused remote-authenticated HTTP, rendered-overlay and bare-key refresh tests pass. No fixed PAR row is promoted by this route slice: review remains 38/499, formal source acceptance 0/499, live runtime unverified, and visual source pairs absent. Maintenance, remaining Sessions actions, live gateway/Windows behavior, localization and source-paired acceptance remain open.


### Revision 217 — Preserve last-good Usage data across range refreshes

Review against the pinned React state flow found that selecting a new range does not clear the current `usage` response. Native now retains the same active-owner snapshot while the selected 7/30/90-day request is pending or fails; the HUD period can therefore lead the chart data until the new response arrives, matching the source's stale-while-refresh behavior. The current response still must match request ID, selected period, profile, endpoint instance, authority epoch and generation before replacing the cache.

The headless overlay fixture now starts with a cached 30-day response and a selected 7-day range, then asserts the existing model remains visible. Full feature/workspace and continuity/parity validators pass; fixed-snapshot row review and acceptance counts do not change.


### Revision 218 — Command Center Maintenance section

The pinned `apps/desktop/src/app/command-center/maintenance.tsx` loads the active profile's `/api/curator` and `/api/memory` on entry, exposes spawn actions (`Doctor`, `Security audit`, `Backup`, `Curator`) that poll `/api/actions/{name}/status?lines=200` every 1.2s up to 240 times (~5 minutes), toggles Curator pause via `PUT /api/curator/paused`, captures the profile owner before opening confirmation for `POST /api/ops/debug-share` (`{"consent": true}`), and confirms `MEMORY.md` / `USER.md` resets (`POST /api/memory/reset`, disabled when file size is 0).

Native now implements `CommandCenterMaintenanceOperation` over the profile-scoped authenticated gateway HTTP worker (`LoadSnapshot`, `StartAction`, `LoadActionStatus`, `SetCuratorPaused`, `ResetMemory`, `DebugShare`). Responses validate action names, line bounds, HTTPS debug-share URLs, provider status enums, and receipt flags, and UI completion is fenced by request ID, concrete profile (`all` rejected), endpoint instance and authority epoch. Confirmations for `DebugShare` and `ResetMemory` capture the active profile/instance/authority owner when opened and reject execution if the profile changed while the dialog was open. `Reset MEMORY.md` and `Reset USER.md` are disabled when `bytes == 0`. Bare `r` refreshes the Maintenance snapshot when no modifier or editable control owns keyboard input.

Validation: focused remote-authenticated HTTP wire test (`command_center_maintenance_loads_snapshot_runs_actions_and_validates_receipts`) and headless egui overlay + confirmation owner-fence test (`command_center_maintenance_renders_snapshot_and_fences_confirmations_by_owner`) pass. Full feature suite (325 library + 15 automation protocol + 3 launcher), locked workspace check, provider continuity 18/18, progress generator (38/499 reviewed, 0/499 accepted), supplemental package validator (491 pending), compileall, rustfmt and diff checks pass. Remaining Command Center Sessions actions (confirmed delete, export, cross-profile pagination), live gateway/Windows behavior and source-paired visual acceptance remain open.


### Revision 219 — Command Center Sessions confirmed deletion

The pinned `apps/desktop/src/app/command-center/index.tsx` and `delete-confirm.test.tsx` (#99410) gate each Command Center session row's Delete action behind a destructive confirmation dialog (`setPendingDelete(session)` -> `ConfirmDialog` -> `onDeleteSession(pendingDelete.id)`), which invokes `deleteSession(id, profile)` (`apps/desktop/src/api/sessions.ts#mutateSessionHttp`: reads `/api/sessions/{id}/mutation-snapshot?profile=...` and issues `DELETE /api/sessions/{id}?profile=...&expected_revision=...&expected_generation=...&request_id=...`).

Native now exposes an accessible `"Delete…"` action (`Delete Command Center session {id}`) on each Command Center session row, disabled offline or while a delete request is pending for that session. Clicking `"Delete…"` opens `"Delete session?"` and captures the session and active gateway owner (`endpoint_instance_id`, `authority_epoch`, and resolved profile); Cancel dismisses the dialog without mutating state, while Confirm verifies the gateway owner has not drifted and dispatches `GatewayDiscovery::delete_session`. The HTTP worker fetches the profile-scoped mutation snapshot and sends the CAS-fenced `DELETE` query over remote auth or a fresh one-use loopback ticket. On `GatewayEvent::SessionDeleted`, the matching session is evicted from `sessions`, `archived_sessions`, `command_palette_sessions`, `session_search_results`, `session_chat_views`, and local pin order, records a project-session lifecycle tombstone so stale project reads cannot resurrect it, and broadcasts a local peer session-list change hint.

Validation: focused remote-authenticated HTTP test (`session_delete_fetches_mutation_snapshot_and_sends_fenced_delete_query`) and headless egui confirmation/receipt test (`command_center_sessions_delete_requires_confirmation_and_applies_receipt`) pass. Full feature suite passes 327 library + 15 automation protocol + 3 launcher tests; locked workspace check, continuity 18/18, progress generator (38/499 reviewed, 0/499 accepted), supplemental package validator (491 pending), compileall, rustfmt and diff checks pass. Session JSON export, cross-profile truncated pagination, live gateway/Windows behavior and source-paired visual acceptance remain open.


### Revision 220 — Command Center Sessions JSON export + Load more & System restart/update actions (2026-11-18T21:25:00Z)

- Source contract:
  - `.staging/hermes-upstream-8358fc/apps/desktop/src/app/command-center/index.tsx`:
    - Session row action `"Export"` (`exportSession(session.id, session.title, session)` in `apps/desktop/src/lib/session-export.ts`), paging `getAllSessionMessages` (`GET /api/sessions/{id}/messages?limit=500&offset=N&order=oldest&include_compacted=true`) up to `32_000_000` JSON chars (`200` pages max) and writing `{titlePart || 'session'}-{idPart || 'session'}.json`.
    - `"Load more (+200)"` (`loadMore`) when `!search.trim() && sessions.length >= limit`, incrementing the session list limit by `200`.
    - System actions `"Restart gateway"` (`POST /api/gateway/restart`) and `"Update Hermes"` (`POST /api/hermes/update`) in `runSystemAction`, polling `GET /api/actions/{name}/status?lines=180` every `1200` ms up to `18` times and refreshing System status on completion.
- Native slice:
  - Added `GatewayHttpCommand::ExportSession`, `GatewayEvent::SessionExportLoaded`, `GatewayDiscovery::export_session`, and `load_all_session_messages_http` in `apps/hermes-native/src/gateway.rs`.
  - Added `CommandCenterSystemAction`, `CommandCenterSystemOperation`, `CommandCenterSystemActionResult`, `GatewayHttpCommand::CommandCenterSystemAction`, `GatewayEvent::CommandCenterSystemAction`, `GatewayDiscovery::command_center_system_action`, and `command_center_system_action_http` in `apps/hermes-native/src/gateway.rs`.
  - Wired `"Export"` (`Export Command Center session {id}`) and `"Load more (+200)"` (`Load more Command Center sessions`), atomic export writing to `<data_directory>/exports/{title}-{id}.json`, and System `"Restart gateway"` / `"Update Hermes"` controls + 18-poll status tailing in `apps/hermes-native/src/app.rs`.
- Validation:
  - Focused HTTP tests `gateway::tests::session_export_pages_all_messages_in_oldest_order_and_enforces_size_limit` and `gateway::tests::command_center_system_actions_start_restart_and_update_and_poll_180_line_status` and headless UI tests `app::tests::command_center_sessions_export_and_load_more_follow_pinned_contract` and `app::tests::command_center_system_runs_restart_and_update_actions_and_polls_status` pass.
  - Full feature suite passes 331 library + 15 automation protocol + 3 launcher tests; locked workspace check, continuity 18/18, progress generator (38/499 reviewed, 0/499 accepted), supplemental package validator (491 pending), compileall, rustfmt and diff checks pass.


### Revision 221 — Command Center profile-union pagination (2026-11-18T22:08:45Z)

Correction to Revision 220: the pinned Command Center passes `SIDEBAR_SESSIONS_PAGE_SIZE` to `SidebarLoadMoreRow`; the pinned constant is 50. Native's prior `+200` label and fixed `/api/sessions?limit=200` refresh were a mismatch.

Native Command Center refresh now requests the pinned `/api/profiles/sessions/sidebar` endpoint with `recents_profile` equal to the selected profile or `all`, a 50-row initial window that grows by 50 to a bounded maximum of 2,000, pinned recents/messaging source exclusions and the pinned 60-second request timeout. It reads the response's per-profile `profiles_truncated` flags and shows Load more only when one is true and the search is empty. A 404-only route fallback uses `/api/profiles/sessions` and derives per-profile truncation from each profile's returned row count. Unowned rows in an all-profile response fail closed. Partial profile failures retain that profile's existing rows and truncation flag while successful profiles update; error details remain visible in the session surface. The Command Center route-entry refresh and subsequent refresh events use the same 50-row window.

Validation: focused HTTP fixtures cover exact all-profile query scope/exclusions, owner tags, per-profile truncation, partial failure and legacy 404 fallback; the Command Center harness verifies a larger `limit=100` request after Load more; app state coverage verifies failed-profile row/flag carry-forward. Full validation is recorded in the following addendum. This does not close the exact 180 ms search debounce, broader sidebar state transitions, live runtime, Windows or matched visual requirements. Fixed progress remains 38/499 reviewed and 0/499 accepted.

Validation addendum (2026-11-18T22:12:40Z): PASS `cargo test -p hermes-native --features agent-automation --locked` (334 library + 15 automation protocol + 3 launcher); PASS `cargo check --workspace --all-targets --locked` (pre-existing dead-code warnings only); PASS `python apps/hermes-native/tools/test_doofus_task.py` (18/18); PASS pinned package validator (491 pending); PASS progress generation (38/499 reviewed: 6 implemented, 32 partial, 461 unknown; 0/499 accepted); PASS Python compileall, rustfmt check and `git diff --check`. No live gateway or installed Hermes UI was opened. Live runtime remains 0/499 verified and source visual pairs remain 0/499 paired.


### Revision 222 — Command Center 180 ms search debounce (2026-11-18T22:26Z)

The pinned `.staging/hermes-upstream-8358fc/apps/desktop/src/app/command-center/index.tsx` debounces `query.trim()` by 180 ms before filtering and uses the debounced value for the empty state and Load more visibility. Session text is the same title fallback as `sessionTitle`: trimmed title, then trimmed preview, then `Untitled session`; matching is case-insensitive over that displayed title and the session ID. While a new or cleared query is pending, the current filtered result set and Load more visibility remain unchanged.

Native now keeps raw and debounced Command Center queries separately, schedules an egui repaint at the exact remaining debounce interval, filters against the source title/preview/Untitled fallback and ID, and gates the empty state and Load more from the settled query. Headless UI coverage verifies pending search, filtering after 180 ms, pending clear, restored results/Load more, title fallback and the 179/180 ms boundary. No fixed source row is promoted from these tests; review remains 38/499 (6 implemented, 32 partial, 461 unknown), formal acceptance remains 0/499, and live runtime/source-paired visual evidence remains absent.

Validation addendum (2026-11-18T22:26Z): PASS focused debounce tests (2); PASS `cargo test -p hermes-native --features agent-automation --locked` (336 library + 15 automation protocol + 3 launcher); PASS `cargo check --workspace --all-targets --locked` (pre-existing dead-code warnings only); PASS task continuity tests (18/18); PASS pinned package validator (491 pending); PASS progress generation (38/499 reviewed, 0/499 accepted); PASS Python compileall, rustfmt check and `git diff --check`. An initial full-suite run exposed nondeterministic fixture setup (335 passed, 1 failed); anchoring the pending fixture timestamp in the future made the 180 ms transition deterministic and the full rerun passed. No Hermes gateway or installed UI was opened. The repo remains main-only; commit/push verification follows documentation and checkpoint updates.


### Revision 223 — Command Center section route state

Pinned `useRouteEnumParam('section', SECTIONS, 'sessions')` replaces the current location when a section is selected, writes `?section=...` for System/Usage/Maintenance and removes the query for Sessions. Native section buttons already selected the correct panel and refreshed its data; the agent-visible route now reflects that state using the same canonical form. A headless test clicks System and Sessions in the real overlay and verifies `/command-center?section=system` then `/command-center`.

This is native route-state/readback evidence; no browser URL or navigation history exists in the standalone egui window. It does not add formal source-matrix acceptance. Fixed-source review remains 38/499 and acceptance 0/499; live runtime and paired screenshots remain open.

Validation addendum (2026-11-18T22:40Z): PASS route-click regression; PASS full feature suite (337 library + 15 automation protocol + 3 launcher); PASS locked workspace/all-target check (only prior dead-code warnings); PASS task continuity 18/18, pinned package validator 491 pending, progress generation 38/499 reviewed / 0 accepted, Python compileall, rustfmt and diff checks. A first check run exposed an unused helper in non-automation builds; feature-gating it removed the new warning, and the full rerun passed. No live UI/gateway was opened. Search debounce commit `8daf857` is verified on `origin/main`; section-route slice publication follows.


### Revision 224 — Command Center Sessions row presentation

Pinned Command Center rows render a truncated title and `fmtDateTime(last_active || started_at)` in a compact two-line layout; pin/export/delete icons appear on row hover or focus. Native now removes the session count/profile/message-count/preview/ID details from this overlay, adds the activity timestamp in local time using an English medium-date/short-time form, renders compact pin/export/delete marks with accessible names, reveals them visually when the row is hovered or focused, and sizes the session scroller to available content height. The source hover/focus behavior and two-line contract are covered by the real-overlay headless fixture. An isolated `--command-center-sessions-fixture` creates eight synthetic, varied rows without starting Hermes; its screenshot is stored at `artifacts/agent-ui/command-center-sessions.png`.

The screenshot confirms the Command Center is a distinct populated overlay with multiple session rows. The row icons are native glyph approximations rather than the source icon components, and date formatting currently uses an English format with the OS local time zone instead of locale-specific `Intl.DateTimeFormat`. No live gateway, installed app, or source-paired screenshot was used, and this does not add formal source-matrix acceptance. Validation is recorded below.

Validation addendum (2026-11-18T23:04Z): PASS focused timestamp, row-render/open, and offline fixture tests; PASS full feature suite (339 library + 15 automation protocol + 3 launcher); PASS locked workspace/all-target check (pre-existing dead-code warnings only); PASS continuity tests 18/18, pinned package validator (491 pending), progress generation (38/499 reviewed; 6 implemented, 32 partial, 461 unknown; 0/499 formal acceptance), Python compileall, rustfmt and diff checks. PASS headless fixture inspect and distinct 1440x900 capture. The first final row test caught a failed accessible title query after a label-widget experiment; restored the prior frame-less button and reran successfully. No live UI or gateway was opened.


### Revision 225 — Command Center split navigation and overlay framing

The pinned Command Center uses a 13rem persistent `OverlayNav` rail above the 47.5rem breakpoint and a section dropdown below it. The active `OverlayBreadcrumbHeader` places the root/section breadcrumb and Sessions search in the same header; `OverlayView` occupies almost the full viewport with a floating close control. Native now follows those wide/compact navigation modes, mirrors section choice into replace-style route state, moves Sessions search into the breadcrumb header, removes the duplicate outer title/separator, and sizes the overlay to the viewport. The UI renders vector section marks because the available icon font does not provide these source icons.

Real-overlay headless tests cover wide and compact section selection, route readback, session opening and delete confirmation. An edge-clipped Delete action was found by the full suite and fixed by reserving row width for the action buttons; the same rerun also caught and removed the duplicate Maintenance heading. The 700px capture confirms the compact picker, but the global toolbar behind the overlay overlaps at this width. The screenshots are target-only, synthetic, offline captures; there is no source screenshot pair, live Hermes connection, Windows installed-app proof, or formal 499-row matrix acceptance.

Evidence: `artifacts/agent-ui/command-center-sessions-navigation.png`, `artifacts/agent-ui/command-center-sessions-compact.png`. Fixed-source review remains 38/499 and formal acceptance remains 0/499.

Validation addendum (2026-11-18T23:45:00Z): PASS full feature suite (340 library + 15 automation protocol + 3 launcher); PASS wide and compact isolated runner inspect/capture; PASS delete-confirmation regression and Maintenance accessible query; workspace check, task continuity, pinned package/progress validators, compileall, rustfmt and diff checks recorded in the execution log. No live UI/gateway was opened.


### Revision 226 — Command Center session row gestures (2026-11-19T00:13:00Z)

The pinned session-row resolver applies Alt+Shift archive, Ctrl/Cmd+Shift new window, Ctrl/Cmd new tab, Shift pin/unpin, and an unmodified in-place resume; middle-click independently opens a tab. Native now reads modifier state from the primary pointer-release event, dispatches those actions with profile-aware session routing, opens an already-visible session tile in place without creating a duplicate, and queues a new window for the clicked session without moving the current pane.

A headless test drives the real row widget through each gesture and checks pin/archive state, clicked-session window route/profile, tab identities including middle-click, and plain in-place routing. The pure resolver also has precedence coverage. Validation: full feature suite 342 library + 15 protocol + 3 launcher; locked workspace/all-target check (existing dead-code warnings only); continuity 18/18; pinned package validator 491 pending; fixed-source review 38/499 (6 implemented, 32 partial, 461 unknown), acceptance 0/499; compileall, rustfmt and diff checks pass.

This verifies native headless behavior only. No Windows installed-app, live gateway, source-paired screenshot, or formal requirement acceptance is claimed. Explicit `requestSessionResume` behavior for an already-active stored session remains a follow-up gap.


### Revision 227 — Explicit reattach on stored-session reselect (2026-11-19T00:32:25Z)

Pinned `apps/desktop/src/app/contrib/wiring.tsx#openStoredSession` queues `requestSessionResume` before `openSession` for every stored-session row click. `app/session/hooks/use-route-resume.ts` treats the explicit sequence as a reason to bypass the warm `alreadyActive` check, then runs `resumeSession`; the pinned regression covers an already-active selected session. Native previously skipped this call when `runtime_session_id` was cached.

Native sidebar in-place reselect now forces the profile-scoped `session.resume` RPC even when the session is already active or has another resume request pending. It preserves the visible runtime, transcript and unsent draft while the new request is pending, replaces the correlated request ID so older results are ignored, and applies the returned transcript/runtime only for the current request. Retry uses the same force path. Pending archive/delete mutations suppress the request, following the pinned removal guard. This path sends no prompt.

A real-row headless regression verifies one resume command for an active row, owner profile, no prompt or duplicate command, preserved draft/transcript, stale-response fencing, and successful refreshed snapshot. A second regression covers pending archive/delete suppression; existing resume error handling covers a denied response. Validation: full suite 344 library + 15 protocol + 3 launcher; locked workspace/all-target check (existing dead-code warnings only); continuity 18/18; pinned package validator 491 pending; review 39/499 (6 implemented, 33 partial, 460 unknown), formal acceptance 0/499; compileall, rustfmt and diff checks pass.

This is headless implementation evidence, not live reattachment proof. A real Hermes gateway/in-flight turn, Windows installed UI, multi-connection owner routing, and source-paired visual evidence remain open; PAR-0510 is not formally accepted.


### Revision 228 — Loopback in-flight resume stream and refusal recovery (2026-11-19T00:58:36Z)

Add a local WebSocket actor fixture for the active-session reattach contract. The fixture refuses the first profile-scoped `session.resume`, accepts the retry, emits `message.start` and `message.delta` while the snapshot RPC is pending, returns the resumed transcript, and then emits `message.complete`. Assert event ordering, stored/runtime session identity, profile, transcript count and refusal correlation. This validates the native gateway protocol path against an isolated loopback server; it does not claim a real Hermes backend or installed-UI result.

The fixture was initially blocked because its test WebSocket had no read timeout, so `gateway_actor` could wait in `socket.read()` before observing the queued retry. Configuring the same bounded read timeout used in the production actor exposed and fixed the fixture setup; the focused test now passes. Keep the capability partial: native session rows still lack the pinned source's `(connectionId, profile)` owner route, and production live in-flight/reconnect, Windows, and source-paired proof remain open.

UCM evidence addendum (2026-11-19): EV-0019 is bound to implementation commit `885bfd278bd39dfbe309f4a54c7283a258e35342` and covers the `gateway-loopback-inflight` scenario. The UCM capability remains `partial`; `headless-trigger` and `gateway-loopback-inflight` pass, while `live-inflight` and `failure-recovery` remain open.


UCM evidence addendum (2026-11-19T00:40:50Z): `ui-reattach-to-in-flight-turn-without-duplicating-submit` is now recorded as `partial` in the supplemental UCM map with EV-0018 bound to implementation commit 82426709e09654d34e47493913b2bc360be39a26. The headless trigger scenario is covered; live in-flight, recovery, and full connection-owner scenarios remain open. The UCM checker reports the target capability as partial. Its global run remains red on historical EV-0016/17 schema errors and the separate EV-0017 timestamp evidence reconciliation; those prior records were left intact.

### PAR-0017 — User-created layout presets (2026-11-19)

The pinned source supports saving a named current layout, applying it, and deleting user presets; it has no rename behavior. Native now persists custom preset documents in UI preferences and exposes Save/Delete controls in the Advanced Layout profile picker. Saved geometry strips ephemeral session tiles while retaining closed/resting built-in panes. Applying a preset merges in the session pane descriptors currently owned by the live workspace, preserves closed session panes, and puts open session tiles back into the Workspace tab group. The persistence/apply/delete regression and real-egui picker test both pass. This remains partial implementation evidence; no source acceptance, live-runtime verification or paired visual evidence is claimed.

Validation addendum (2026-11-19T01:32:36Z): PASS focused layout persistence/apply/delete test (1/1); PASS headless profile-picker save/list/reload test (1/1); PASS `cargo fmt --manifest-path apps/hermes-native/Cargo.toml --all --check`; PASS `git diff --check`. The first picker-test attempt was blocked by the concurrent session-owner model's incomplete test fixtures; after that work landed, formatting and both focused tests passed. No live Hermes gateway or installed Windows UI was used.

Parity gate reminder: completion means functional support for every feature and setting in the pinned snapshot. Visual fidelity and polish follow functional coverage and are not completion gates. DoofusDock is reusable infrastructure for layout/docking/presentation; Hermes remains the authoritative runtime and Rust must not duplicate its agent/tool execution loops.

### Native keybinding settings and dispatch — 2026-11-19

The native Settings overlay now has Workspace and Keybindings sections. The latter loads persisted overrides from the app data directory and exposes only actions with working native handlers: command palette; transcript find, next and previous; session next/previous; close/reopen tab; and left/right sidebar toggles. Existing shortcut paths now resolve the store's current bindings. Recording suppresses application shortcut dispatch, Escape cancels, conflicts remain visible and dispatch uses a deterministic first-match guard to avoid one key event firing multiple colliding actions. Bare-key overrides are ignored while egui requests keyboard input, preserving text entry. Route and shortcut dispatch are exercised headlessly through the actual draw path. Remaining: compare conflict precedence and key normalization against the pinned source, test capture against physical Windows keyboard layouts, exercise every action after rebinding, add persistence migration coverage if schema evolves, and collect source-paired acceptance. No progress-matrix row is promoted by this implementation slice.


### Revision 229 — Capability evidence and backport sequencing (2026-11-19T01:58:30Z)

Record the already-published PAR-0017 and PAR-0333/0334 headless evidence as UCM evidence EV-0020 through EV-0022, bound to implementation commit c0e1713bff47dcb4a0bfb137be93cac2bcfa8d06. Named layout preset save/apply/delete covers the declared behavior. Keybindings remain partial: only actions with existing native handlers are exposed, so full pinned-source action coverage remains open. Targeted UCM reports cover all currently implementable scenarios; the global checker still exits nonzero on historical EV-0016/EV-0017 schema errors and the EV-0017 timestamp reconciliation. Those historical records remain unchanged.

The user clarified delivery sequencing: Doofus Hermes will be backported to the new UI after the native UI reaches functional parity with the pinned downloaded Hermes source. Until then, the existing Hermes app/runtime remains in place. Hermes continues to own runtime/tool loops; DoofusDock supplies reusable UI hosting and docking. Visual polish follows feature/settings parity.


### Revision 230 — Exact session-owner registry foundation (2026-11-19T02:15:20Z)

Add SessionOwnerRegistry<T> in session_owner.rs as a reusable exact-connection resolver for stored session owners. Registration normalizes stable IDs and rejects duplicates without replacing a live entry. Tagged owners resolve only to the same registered connection and preserve their profile; unknown tagged IDs fail closed even when a legacy path exists. Untagged rows resolve only through one explicitly configured registered legacy connection; removing it clears that designation.

The focused registry tests cover exact lookup, duplicate preservation, unknown-tag refusal, legacy isolation/configuration/removal. Full workspace tests, all-target compile, formatting, task-protocol tests and package validation pass. This is foundation-only: SessionOwnerRegistry has no production caller yet, app session identity still collides on (profile, session_id), and Gateway requests do not route by connection ID. Next: wire registry selection through session rows, caches, Gateway messages/events and mutation/read paths; retain the Hermes actor and HTTP worker loops.\n

### Revision 231 — Persist stable Gateway connection metadata (2026-11-19T02:25:50Z)

Add serializable local/remote Gateway descriptors to workspace preferences with stable IDs, normalized remote base URLs, display labels, and selected connection identity. Existing last_remote_gateway_url settings migrate atomically on load; deterministic SHA-256-derived remote IDs survive restart, duplicate descriptors are removed, and credentials remain in the protected token store rather than descriptor JSON. Four focused layout tests cover legacy migration, ID stability after reload, multiple descriptors and secret-free serialization.

This remains configuration infrastructure only. The app still chooses/holds one GatewayDiscovery, there is no connection picker or per-descriptor Gateway actor yet, and session rows/cache keys/commands/results are not routed by connection ID. The next slice must make the selected descriptor drive discovery and carry exact ownership through UI state and the existing Hermes Gateway actor/HTTP path.\n

### Revision 232 — Honor the selected Gateway descriptor at startup (2026-11-19T02:34:30Z)

Workspace preferences now expose an atomic selected-connection operation that rejects unknown IDs. Selecting Remote preserves its normalized URL as the compatibility last_remote_gateway_url; selecting Local leaves the saved remotes available. Application startup chooses the selected descriptor, attaches to Local when selected, and uses the selected Remote endpoint with its existing token/OAuth store when remote is selected. The existing setup's Apply remote path saves and selects that descriptor.

Tests cover remote/local selection persistence, missing ID refusal without changing selection, and retaining a saved remote across local selection. Full workspace tests pass. This is not yet multi-connection session behavior: the UI has no saved-connection picker, app still owns one GatewayDiscovery at a time, and all session state/commands/results do not carry connection owner yet.\n

### Revision 233 — Fail closed on non-active session owners (2026-11-19T15:23Z)

The app now resolves each tagged sidebar session owner through the saved connection registry before opening the session, launching it in a window, or issuing pin, unread, rename, archive, delete, or export actions. Unknown connection IDs and owners belonging to another saved connection are refused before any Gateway command is sent. Untagged legacy rows resolve only through the currently selected connection. `GatewayDiscovery::shutdown(self)` now retires its event receiver before closing the command/worker channels; the socket actor observes channel closure after its existing 100 ms read timeout. The API explicitly does not join in-flight HTTP calls or cancel a network attach already in progress.

This is an owner-validation and lifecycle foundation only. The app still has one `GatewayDiscovery`; the saved-connection picker, exact connection/profile/session keys across app state, owner metadata on Gateway requests/results, and same-ID cross-connection isolation are not implemented. Formal source acceptance, live Gateway behavior and Windows UI acceptance remain open.

Validation addendum (2026-11-19T15:23Z): PASS focused owner-boundary regression (1/1); PASS full Hermes native feature suite (378 library + 15 automation protocol + 3 launcher); PASS `cargo check --workspace --all-targets --locked` with existing dead-code warnings; PASS `cargo fmt --manifest-path apps/hermes-native/Cargo.toml --all -- --check`. `git diff --check` initially flagged an existing pending changelog receipt's extra blank line at EOF; it will be rerun after appending this revision. The first test compile caught a private local-connection constant reference and a field/method typo; both were corrected before the passing runs. No live gateway or installed Windows UI was used.


### Revision 234 — User narrows target to chat and tool functionality (2026-11-19T15:41Z)

The user has changed the completion target from replacing the full Hermes Desktop feature set to supporting all pinned-source chat and tool functionality. Pixel-level parity is not a gate. The project retains the full 499-row pinned-source matrix as its reference inventory and measures the current goal against a separate explicit 138-row scope at `docs/status/CHAT_TOOL_SCOPE.csv`; its generated status is `docs/status/CHAT_TOOL_PROGRESS.csv`.

The scoped gate includes chat startup and tabs, prompt composition and transcript behavior, saved-session lifecycle, Gateway/chat protocol and blocking prompts, delegated/background tool work, in-chat model controls, skill/toolset availability, plugin tool output, voice chat, chat history search/export, terminal-output-to-chat, and per-session/profile resource scope. The visual shell may use DoofusDock; Hermes remains the authoritative runtime and tool loop. The Doofus Hermes backport stays after this scoped gate.

Current scoped evidence is 1 implemented, 8 partial, and 129 unknown; 9/138 have mapped evidence, 138/138 lack live-runtime verification and source-paired acceptance, and 138/138 lack visual pairs. These are separate measures, not a single completion percentage. The full-desktop review/acceptance history remains available in the original matrix and is not substituted into the new denominator. Standalone Files, Terminal, Review, Messaging, Scheduled Jobs, broad model catalog/quota, maintenance, layout-profile and unrelated administration workflows are outside this goal unless another scoped requirement depends on them.

Validation addendum (2026-11-19T15:41Z): `build_chat_tool_progress.py` expands every explicit scope selector, rejects duplicate or missing requirement IDs, and atomically writes a 138-row progress overlay from the 499-row source evidence. Direct execution reports 1 implemented, 8 partial, 129 unknown, 9 requirements with mapped evidence, 138 runtime-unverified, 138 source-pair pending and 138 visual-pair absent. Python compilation passes; full task-state and repository checks follow before publication.

Validation addendum (2026-11-19T15:47:28Z): PASS scoped progress generator (138 unique IDs; 1 implemented, 8 partial, 129 unknown); PASS `python -m py_compile`; PASS task-state schema validation (revision 185, ledger revision 20, 439 events); PASS `git diff --check`. No product tests were run because this change only changes goal scope tracking and documentation.


### Revision 235 — Include skills, MCP integrations, and plugins in the active goal (2026-11-19T15:52:00Z)

The user explicitly added skills and plugins to the chat/tool target. Expanded the scoped denominator from 138 to 173 pinned-source requirements. The scope now covers skill and toolset profile state, browsing/install/update/configuration, MCP tool integration lifecycle, desktop plugin permissions and contributions, safe plugin lifecycle, scoped data/backend access, notifications, Hermes plugin RPC session events, and plugin diagnostics/provenance. The original 499-row matrix remains the full source inventory; Doofus Hermes backport remains sequenced after scoped parity.

Current scoped evidence after expansion: 1 implemented, 8 partial, 164 unknown; 9/173 have mapped evidence. All 173 remain runtime-unverified and lack source-paired acceptance and visual pairs.

Validation/publication addendum (2026-11-19T15:53:08Z): PASS generator (173 unique scope rows; 1 implemented, 8 partial, 164 unknown; 9 with mapped evidence); PASS Python compilation; PASS task schema validation; PASS `git diff --check`. Scope commit `79635cad1b6152e690b088e1c06aa0791c0c7c93` pushed to `origin/main`; fetched `HEAD` and `origin/main` matched exactly before recording this receipt. No product tests were run because this slice changes scope tracking and documentation.


### Revision 236 — Connection-owned active session resume views (2026-11-19T16:41:18Z)

Carry the stable selected Gateway connection ID through session-pane identity and persistence, app session-view/cache keys, active-session resume completion fencing, and peer transcript refresh ownership. `SessionResumed` events are attributed by the owning `GatewayDiscovery` actor. Identical profile/session IDs on two connections now map to distinct pane identities; closing/restoring a pane preserves its connection owner. Sidebar reselect resolves and opens under the exact selected connection, while ambiguous or mismatched legacy panes fail closed.

Evidence is recorded on PAR-0510 as partial. Focused tests cover exact pane owner isolation and persistence, sidebar resume routing, Gateway event attribution, and request/result fencing. This slice does not add a saved-connection picker or concurrent discovery actors, and it does not route every session mutation by connection ID. Live Gateway and installed Windows behavior remain unverified; source-paired visual proof and formal acceptance are pending.

Validation addendum (2026-11-19T16:44:23Z): PASS `cargo test --manifest-path apps/hermes-native/Cargo.toml --features agent-automation --locked` (382 library + 15 automation protocol + 3 launcher); PASS `cargo check --workspace --all-targets --locked` (existing dead-code warnings only); PASS `cargo fmt --manifest-path apps/hermes-native/Cargo.toml --all -- --check`; PASS task protocol tests (18/18); PASS task schema validation at revision 192; PASS 173-row scoped progress generator (1 implemented, 8 partial, 164 unknown; 9 rows mapped); PASS `git diff --check`. Live Hermes Gateway behavior, installed Windows behavior, source-paired visuals, and formal acceptance remain unverified.

UCM evidence addendum (2026-11-19T16:51:05Z): Added EV-0023 for connection-owner isolation to `ui-reattach-to-in-flight-turn-without-duplicating-submit`, declared the `connection-owner-isolation` scenario, and preserved earlier EV-0018/19 history. Package validator passes for all 565 target behaviors, with its optional PyYAML parse skipped because PyYAML is not installed. The capability remains partial; live and full multi-connection scenarios are open.


### Revision 237 — Recover transcript on Gateway replay gap (2026-11-19T16:58:47Z)

Handle the pinned Gateway `session.replay_gap` event by resolving the affected runtime session to exactly one active-route or open-pane identity under the selected Gateway connection and profile. Queue an authoritative `session.resume` for that stored session, coalesce repeated gap events while a resume is pending, and retain the current transcript and unsent draft. Unknown or ambiguous owners are ignored rather than routed to a guessed pane. This follows the pinned `replay-gap.test.tsx` active-route and mounted-tile behavior.

Headless regressions pass for the active chat and an open owner-scoped pane, including repeated-event coalescing, request routing, visible transcript preservation and draft preservation. PAR-0511 is partial: automatic WebSocket reconnect and live replay delivery are not implemented or verified; installed Windows behavior, source-paired visuals and formal acceptance remain open.

Validation addendum (2026-11-19T17:01:09Z): PASS complete Hermes Native feature suite (384 library + 15 automation protocol + 3 launcher); PASS `cargo check --workspace --all-targets --locked` with existing dead-code warnings; PASS task protocol tests (18/18); PASS PAR-0511 task update and schema validation at revision 200; PASS scoped progress generator (1 implemented, 9 partial, 163 unknown; 10/173 mapped evidence); PASS UCM package validator (565 target behaviors; optional PyYAML parse skipped); PASS rustfmt and diff check. Automatic Gateway reconnect, live replay behavior, Windows acceptance and source-paired visuals remain open.

UCM evidence addendum (2026-11-19T17:02:14Z): EV-0024 and EV-0025 now document the tested active-route and mounted-tile `session.replay_gap` scenarios for `ui-replay-session-transcript-after-disconnect`. The UCM capability is partial; its live-reconnect scenario remains open. The native package validation passed before this addendum; UCM package validation follows.

### Revision 238 — Native composer attachment transport (2026-11-19T17:26:31Z)

Implement pinned-source image and file attachment staging in the native Rust composer. The Windows multi-file picker accepts images and general files, creates a blank Hermes session when invoked from New Chat, and sends user-selected bytes through `image.attach_bytes` or `file.attach` data URLs with the pinned 16 MiB limit. Requests and receipts retain session/profile identity; composer chips cache per session, file refs precede typed text, and image path/MIME metadata travels in `prompt.submit.attachments`. Prompt submission refuses incomplete or failed attachment state. PAR-0062 is partial. PAR-0063 remains not implemented because prepared image drafts are not yet persisted or explicitly restored after restart.

### Revision 288 — Composer OS file-drop slice (2026-11-20)

The native message input now gives a visible target hint while OS files are dragged over it, routes multiple local paths into the existing attachment upload flow on release, and creates a blank Hermes session before queueing dropped files when no runtime session is active. Drops with any entries that lack a local path are rejected as a unit and report the existing picker fallback, avoiding partial attachment. PAR-0116 and PAR-0062 remain partial: custom Hermes path references, clipboard images, pathless byte transfer, pinned path-versus-bytes routing, live Gateway outcomes, packaged Windows interaction, and source-paired acceptance are still open.

Validation: attachment payload tests cover exact image/file RPC parameters, profile scoping and size rejection; composer tests cover reference ordering and session mismatch. Full package tests pass (391 library + 15 automation protocol + 3 launcher); workspace/all-target check, live Gateway RPC outcomes, Windows picker, restart restoration and source-paired acceptance remain to be validated.

UCM evidence addendum (2026-11-19T17:35:00Z): EV-0026 records the tested native composer attachment transport as partial and is bound to implementation commit `3dc32577292e9a9596d1e93cfc772a64d59739da`. The UCM package validator passes; PyYAML is absent, so optional YAML schema parsing is skipped. Gateway live behavior, Windows interaction, durable restore and source-paired acceptance remain open.


### Revision 239 — Restart-safe prepared image draft restore (2026-11-19T17:54Z)

Add a bounded, versioned, atomic prepared-image draft journal keyed by connection, profile, and stored session. The composer lists only exact-owner entries and enables Restore only when a live runtime session is ready and the composer is empty. Restore copies text and staged attachment references into the composer, persists the view, and makes no Gateway call; the user must press Send. The journal is retired only after a matching `prompt.submit` admission receipt. Editing the restored text updates the same journal entry; removing its last image retires the stale entry. PAR-0063 is partial, not complete.

Headless coverage verifies atomic store update/read/retire, identity and size bounds, exact owner visibility, attachment restoration, occupied-composer no-op, and no Gateway dependency or request on Restore. PAR-0063 still lacks live Gateway validation of persisted staged paths across process restart, packaged Windows restart/picker behavior, source-paired review, and formal acceptance. Current 173-row scope status is 1 implemented, 11 partial, and 161 unknown; 12 rows have mapped evidence. All 173 remain runtime-unverified, source-pair pending, and visually unpaired.

Validation addendum (2026-11-19T17:54:06Z): PASS focused PAR-0063 headless test; PASS prepared-image store tests (2/2); PASS 173-row progress generator; PASS rustfmt. Broader workspace validation and task continuity checks follow before publication.

Full validation addendum (2026-11-19T17:56:00Z): PASS `cargo test -p hermes-native --features agent-automation --locked` (394 library + 15 automation protocol + 3 launcher); PASS `cargo check --workspace --all-targets --locked` (pre-existing dead-code warnings only); PASS Doofus task protocol tests (18/18); PASS UCM package validator (565 target behaviors, 11 implementation receipts; optional PyYAML parse skipped); PASS scoped progress generator (173 rows; 1 implemented, 11 partial, 161 unknown; 12 mapped evidence); PASS rustfmt, Python compilation and `git diff --check`. Live Gateway reference survival, packaged Windows restart, source-paired visuals, and formal acceptance remain unverified.

UCM evidence addendum (2026-11-19T17:59:00Z): Added EV-0027 for the tested no-send image-draft recovery behavior, bound to code commit `981609e38e6d08afad19db09cb707d68ce878b46`. The capability remains partial because staged Gateway reference survival after restart and source-paired acceptance have not been verified. Package validator passes; optional PyYAML schema parse is unavailable in this environment.


### Revision 240 — Surface failed turns in the transcript (2026-11-19T18:09Z)

Project pinned `error` events and terminal `message.complete` failures into a single assistant error row. The optimistic user message remains, streamed partial output is retained only when the terminal frame says it is partial, structured `error_surface` is preserved, and matching busy state is released. Error/complete events merge in either order and broadcast to cached peer windows. PAR-0064 is partial: source-specific retry/edit actions and error-code policy remain open.

Headless coverage exercises error-before-complete and completion-before-error, ensures one error card, verifies the user row survives, confirms partial output and structured surface fields, and checks failed-turn busy state is released. Current 173-row status is 1 implemented, 12 partial, 160 unknown; 13 requirements have mapped evidence. Live Gateway and source-paired acceptance remain open for all 173.

Validation work is in progress; the focused PAR-0064 test passes.

Validation addendum (2026-11-19T18:11:00Z): PASS `cargo test -p hermes-native --features agent-automation --locked` (395 library + 15 automation protocol + 3 launcher); PASS `cargo check --workspace --all-targets --locked` (existing dead-code warnings only); PASS task continuity tests (18/18); PASS scoped generator (173 rows; 1 implemented, 12 partial, 160 unknown; 13 mapped); PASS rustfmt, Python compilation and diff check. UCM evidence and package validation follow. Live Gateway, retry/edit UI parity and source-paired acceptance remain open.

UCM evidence addendum (2026-11-19T18:13:00Z): Added EV-0028 for both-order failed-turn event merging, bound to code commit `98cfb4a3235451ce274f2e9bb8bbdd2a982ec9bd`. PAR-0064 remains partial because pinned code-specific Retry/Edit behavior and live/source-paired acceptance are not implemented. Package validation follows.


### Revision 241 — Retry retryable failed turns with original identity (2026-11-19T18:24Z)

Error rows now offer an accessible “Retry same message” action when the Gateway marks the failure retryable or no structured retryability field is supplied. The retry reuses the original submission ID, exact prompt text, session/profile owner, and staged image metadata; it does not append a second optimistic user row. The action is disabled while the composer contains a new draft or a message is pending. Explicitly non-retryable failures do not dispatch. PAR-0064 remains partial because source-specific Edit/model/auth/new-session actions and the full error action taxonomy are not implemented.

Headless UI and Gateway-command tests verify the visible action dispatches exactly one command with the original ID, text and attachment metadata; the transcript retains one user row. Negative tests verify non-retryable errors and occupied composers do not send.

Validation addendum (2026-11-19T18:28Z): PASS `cargo test -p hermes-native --features agent-automation --locked` (397 library + 15 automation protocol + 3 launcher); PASS `cargo check --workspace --all-targets --locked` (existing dead-code warnings only); PASS Doofus task continuity (18/18); PASS UCM package validator (565 target behaviors/inventory/pending tests; 14 source and 13 implementation receipts); PASS Python compilation, rustfmt and diff check. Optional UCM YAML parse skipped because PyYAML is absent. Same-ID retry remains partial pending code-specific alternate actions and live/source-paired acceptance.

UCM retry evidence addendum (2026-11-19T18:30Z): Added EV-0029, bound to implementation commit `c8d6d4a4988f7f54854e6cfe60b5707eaccaaa9c`. It records exact submission identity/payload reuse and no duplicate user row while keeping PAR-0064 partial.


### Revision 242 — Precise local transcript timestamp details (2026-11-19T18:38Z)

When transcript timestamps are enabled, hovering the compact local clock now reveals the full local date, millisecond precision and numeric UTC offset for both start and completion. Epoch seconds are split into whole seconds and fractional milliseconds before formatting so large modern timestamps do not lose a millisecond to floating-point conversion. Message role labels remain visible. PAR-0065 is partial: native tool-run lifecycle timestamp mapping, live Gateway proof and source-paired Windows acceptance remain open.

Headless formatting coverage checks full date, milliseconds, offset-aware output, a start/completion range and invalid input.

Validation addendum (2026-11-19T18:42Z): PASS `cargo test -p hermes-native --features agent-automation --locked` (397 library + 15 automation protocol + 3 launcher); PASS `cargo check --workspace --all-targets --locked` (existing dead-code warnings only); PASS task continuity 18/18; PASS UCM package validator (565 target behaviors, 14 source and 14 implementation receipts); PASS rustfmt and diff check. Optional YAML parse skipped because PyYAML is absent. PAR-0065 remains partial for structured tool-run lifecycle mapping and live/source-paired acceptance.

UCM timestamp evidence addendum (2026-11-19T18:44Z): Added EV-0030 bound to `2db85e2a3b3d853411fac0a57d554a9c14e29e95`; capability remains partial for nested tool lifecycle timestamps and live/source-paired acceptance.


### Revision 243 — Terminal selection and slash completion dependency audit (2026-11-19T18:48Z)

Pinned source `use-terminal-session.ts` adds trimmed selected terminal text to the chat draft via its selection callback and clears the selection without submitting a prompt. Hermes Native currently renders the Terminal panel as an offline placeholder, so PAR-0066 cannot be implemented until the terminal surface exists; it remains blocked and must not be reported as complete. The native composer also has no slash-completion implementation, while pinned source uses Gateway-backed `commands.catalog` and `complete.slash`; PAR-0067 is the next independent chat slice.

Source comparison used the exact local Hermes checkout at `8783054ef6cbafd86f10892241436862c1171a66`.


### Revision 244 — Gateway-backed slash completion (2026-11-19T19:10Z)

Hermes Native now recognizes a leading, single-line slash query in the composer and debounces it for 60 ms. A bare `/` requests the pinned Desktop command catalog; a typed slash query calls `complete.slash`. Requests carry the active session when present, otherwise the active profile. Results are fenced by request, query, session, profile and Gateway connection identity, filtered through the pinned Desktop slash registry and current interface mode, and rendered as accessible insertion buttons. Choosing a result updates and persists the draft without sending it. Offline and unavailable Gateway states are visible. PAR-0067 is partial: arrow-key navigation, directive chips, mid-message triggers, owner-scoped cache invalidation, special local `/skin` and session commands, live Gateway behavior, installed Windows interaction and source-paired acceptance remain open.

Focused evidence: 7 slash tests pass, including exact catalog/query RPC selection and owner parameters, catalog grouping/deduplication, argument replacement, registry filtering and no-send draft insertion. Full Hermes Native suite passes (404 library + 15 automation protocol + 3 launcher tests). Workspace check and package/evidence updates remain in progress.

Validation addendum (2026-11-19T19:08Z): PASS workspace all-target check (existing dead-code warnings); PASS Doofus task protocol 18/18; PASS UCM package validator (565 behaviors, 14 source and 16 implementation receipts; PyYAML unavailable so YAML parser skipped); PASS progress generators (47 reviewed: 6 implemented, 41 partial, 452 unknown; 173 chat/tool: 1 implemented, 14 partial, 158 unknown); PASS rustfmt, Python compilation and diff check. Live Gateway, installed Windows UI and fixed-source paired acceptance remain unverified.

UCM evidence: EV-0031 is bound to implementation commit `de719b6f8f6bf9c3cba4ba04e6202df11d5d6e20`. The capability and crosswalk are marked partial; source acceptance remains pending.


### Revision 245 — Verify the fenced-code copy payload (2026-11-19T19:20Z)

The existing Markdown code-copy action is now tested end to end through the headless native UI: activating the accessible Copy button must emit the entire fenced-code body as an egui clipboard command. The behavior is partial because pinned Hermes additionally unwraps valid `@url:` references when copying code; the current native renderer preserves that reference syntax. PAR-0068's pinned source audit found a rich contenteditable chip-hover interaction with a 500 ms pointer grace period and explicit selection-preservation behavior, while native composer remains plain `TextEdit` and has no directive preview router. Defer PAR-0068 until the composer has a safe directive-token interaction model.

Validation addendum (2026-11-19T19:20Z): PASS focused Markdown clipboard UI test; PASS full feature suite (404 library + 15 automation protocol + 3 launcher); PASS scoped progress generators (48 reviewed: 6 implemented, 42 partial, 451 unknown; 173 chat/tool: 1 implemented, 15 partial, 157 unknown). An initial full-suite run caught a slash UI fixture triggering the disconnected-state path; the fixture was corrected to avoid scheduling an RPC when injecting a static suggestion, and the rerun passed. UCM evidence and task-protocol revalidation are pending.

UCM evidence: EV-0032 is bound to implementation commit `bc3555f62308ced1c87924ffe0f53ac830441cc7`. PAR-0040 is marked partial in the capability map and crosswalk; the package validator passes with 17 implementation receipts. Optional YAML parsing is unavailable because PyYAML is not installed.


### Revision 246 — Map transcript find behavior and scope (2026-11-19T19:25Z)

The pinned view.findInPage contract and existing native headless test now have explicit partial evidence. Native search opens with the platform find shortcut, matches case-insensitively across loaded message content and speaker labels, reports counts, cycles matches, closes on Escape and scrolls/highlights the matching message card. This is not full source parity: upstream walks the currently rendered chat view and wraps each matching substring, while native searches loaded transcript rows and highlights the whole card. Other panes/views, physical Windows and source-paired acceptance remain open.

Validation addendum (2026-11-19T19:25Z): PASS scoped progress generators (49 reviewed: 6 implemented, 43 partial, 450 unknown; 173 chat/tool: 1 implemented, 16 partial, 156 unknown); PASS UCM package validator (565 behaviors, 14 source and 18 implementation receipts; optional YAML parse skipped because PyYAML is unavailable); PASS Doofus task state validation. The referenced native behavior test passed in the latest full suite (404 library + 15 automation protocol + 3 launcher). Live and source-paired acceptance remain pending.

UCM evidence: EV-0033 is bound to implementation/test commit `bc3555f62308ced1c87924ffe0f53ac830441cc7`. The capability and crosswalk are marked partial; fixed-source acceptance is still pending.


### Revision 247 — Older transcript pagination evidence (2026-11-19T19:39Z)

PAR-0057 is now mapped partial from the current native implementation. Hermes Native exposes an accessible “Show earlier messages” action, requests older offset pages under the active profile, validates the returned profile/order/offset receipt, fences owner/request identity, and prepends pages with boundary-overlap deduplication. Focused pagination tests pass (5). The pinned Desktop implementation instead reveals an older prompt using an around-row history window, predecessor lookup, cancellation/latest-request fencing, and a contiguity check that replaces the displayed window when a long turn separates pages. Native does not yet implement that anchored flow. Live Gateway, physical Windows interaction, and source-paired acceptance remain open.


### Revision 248 — Inline tool invocation evidence (2026-11-19T19:46Z)

PAR-0041 is mapped partial. Hermes Native reduces `tool.start`/`tool.complete` into generation-scoped tool transcript rows; the focused headless UI test verifies reused tool IDs produce two accessible completed cards. The pinned Desktop groups consecutive calls under a summarized `ToolRun` disclosure, keeps a live ticker while running, persists run disclosure state, and has specialized tool fallback renderers. Native still renders individual cards, so run grouping/ticker/disclosure and specialized rendering are open. Live Gateway, Windows, and source-paired acceptance remain pending.


### Revision 249 — Installed Skills listing evidence (2026-11-19T19:51Z)

PAR-0251 is partial. The pinned Desktop Capabilities page loads skills by profile and renders usage-sorted installed-skill rows; its shared search matches name, description, and category. Native renders Gateway `SkillInfo` rows and now has a focused regression proving case-insensitive name/category/description filtering, plus blank-query visibility of the full list. The skill list still lacks dedicated headless rendering coverage and does not establish pinned usage ordering or hub/toggle/detail/update lifecycle parity. Live Gateway, Windows, and source-paired acceptance remain open.


### Revision 250 — Installed Skills search evidence (2026-11-19T19:56Z)

PAR-0252 is partial. The pinned `filteredSkills` query and native shared filter both match installed skills across name, category, and description; the focused native test confirms those three fields plus blank-query behavior. Pinned results sort by usage descending and then name; native currently preserves the Gateway-provided order. Rendered search interaction, profile switch, live Gateway, physical Windows, and source-paired acceptance remain open.


### Revision 251 — Skills ordering follow-up (2026-11-19T19:59Z)

The PAR-0252 filter now orders matches by usage descending and then lowercase skill name, matching the pinned `filteredSkills` order for ordinary English identifiers. The focused regression asserts both search fields and ordering. Locale-sensitive tie-breaking, rendered search interaction, profile switching, live Gateway, Windows and source-paired acceptance remain open, so the row stays partial.


### Revision 252 — Profile-scoped Skills toggle (2026-11-19T20:07Z)

PAR-0254 is partial. The Skills list now has an accessible per-skill checkbox that issues the pinned `PUT /api/skills/toggle` `{name, enabled}` request through the current Gateway endpoint. The row updates optimistically, shows a pending state, fences receipts by request/profile/instance/authority epoch, and restores the previous state on denial. Focused HTTP and app tests pass, including a denied update followed by successful retry. Bulk enable/disable, disable-unused, skill edit/lock/details and hub lifecycle are separate features; rendered Windows, live Gateway and source-paired acceptance remain open.


### Revision 253 — Profile-scoped MCP server inventory (2026-11-19T20:28Z)

PAR-0262 is partial. The Connectors view now reads the pinned `GET /api/mcp/servers` inventory through the profile-bound HTTP worker. Local requests require the verified loopback origin and a native one-use ticket; remote profiles use the existing authenticated request path. Server rows expose transport, command or URL, enabled state, and the known tool count, and share the Connectors search field. Focused Gateway fixture and headless AccessKit tests pass. Adding, editing, testing, toggling, removing, catalog installation, live Gateway behavior, authenticated remote behavior, packaged Windows and source-paired acceptance remain open.


### Revision 254 — Profile-scoped MCP server toggle (2026-11-19T20:40Z)

PAR-0265 is partial. MCP server rows now expose an accessible enable/disable checkbox using the pinned `PUT /api/mcp/servers/{name}/enabled` route and `{enabled}` payload. The action is shared with the native agent UI catalog, updates optimistically, validates the `{ok}` receipt under request/profile/connection-instance/authority-epoch fencing, and restores the old value on denial. Focused Gateway HTTP and app tests pass, including denied-then-retried mutation. Live/remote Gateway state, disconnect during mutation, installed rendering, Windows packaging and source-paired acceptance remain open.


### Revision 255 — Profile-scoped MCP connection test (2026-11-19T20:53Z)

PAR-0264 is partial. The Connectors MCP directory now exposes a manual connection test for each loaded server. Native Rust issues the pinned `POST /api/mcp/servers/{name}/test` request through a bounded 60-second worker, using a one-use ticket for local profiles and authenticated headers for remote profiles. Results are size-validated and fenced by request, profile, connection instance and authority epoch; the UI reports connection errors or discovered tools/prompts/resources. Focused HTTP and app tests pass, including stale-profile rejection. Automatic probe/cache behavior, live Gateway execution, installed Windows interaction and source-paired acceptance remain open.


### Revision 256 — Add profile-scoped MCP servers (2026-11-19T21:15Z)

PAR-0263 is partial. The Connectors form now creates MCP servers over the pinned `mcp.servers.add` RPC for stdio and HTTP transports. It accepts command, arguments, environment variables, working directory, URL, headers, OAuth, and bearer authentication. Bearer credentials are passed in the RPC's dedicated secret field for Hermes profile storage; they are not serialized into the displayed server configuration or result. The shared registered UI action allows the automation agent to add the same configuration that a person can. Headless tests cover exact profile-scoped RPC payload/receipt, stale-result rejection, secret separation, transport payloads, duplicate-key validation, and accessible fields. Paste/import parsing, passthrough environment rows, live secret storage/OAuth/runtime behavior, installed Windows interaction and source-paired acceptance remain open.


### Revision 257 — Confirmed MCP server removal (2026-11-19T21:20Z)

PAR-0266 is partial. MCP rows now expose an accessible Remove action with an explicit confirmation dialog. The confirmation captures profile, connection instance and authority epoch; a profile switch cancels the stale confirmation. Confirmed removal uses the pinned `mcp.servers.remove` RPC, requires both `ok` and `removed` in the receipt, and updates the local inventory only for the matching owner. Registered actions expose request, confirm and cancel so automation can follow the same confirmation flow. Focused Gateway, app fencing and headless dialog tests pass. Live Gateway configuration/credential cleanup, MCP process shutdown behavior, installed Windows interaction and source-paired acceptance remain open.


### Revision 258 — Profile-scoped MCP catalog browsing (2026-11-19T21:50Z)

PAR-0267 is partial. The Connectors view now reads the pinned `mcp.catalog` RPC for the active Gateway profile and renders catalog rows with name, description, transport, required environment-key names, connector slug when present, and installed/enabled status. The shared connector search filters catalog names, descriptions, transports and slugs. Responses are fenced by request ID, profile, Gateway instance and authority epoch; the in-memory per-profile view cache expires after the pinned five-minute interval. Headless tests cover the exact RPC profile contract, optional fields, malformed entries, stale authority rejection, cache expiry, loading/error/empty states, search and installed/available rendering. Catalog installation is a separate capability; live Gateway, remote profile, packaged Windows and source-paired acceptance remain open.

### Revision 259 — Profile-scoped MCP catalog install lifecycle (2026-11-19T22:27Z)

Correct the catalog browse transport to the pinned Desktop `GET /api/mcp/catalog` response, retaining its prompts, required flags, install source/bootstrap, default tools, post-install guidance, and catalog diagnostics. Add the Connectors install form with masked environment inputs, required-field validation, command/URL/source review, and shared agent actions for open, confirm, and cancel. Install uses pinned `POST /api/mcp/catalog/install` with `{name, env, enable:true}` through local one-use tickets or remote profile authentication. Credential buffers are zeroized at native handoff/drop and are excluded from status/error text. Synchronous installs refresh catalog/server inventory; background installs poll the returned profile-bound action every 1.5 seconds up to the ten-minute source deadline, then refresh both inventories. Requests and receipts are fenced by request, profile, connection instance, and authority epoch.

PAR-0267 remains partial because live Gateway, packaged Windows behavior, and source-paired acceptance are open. PAR-0268 is partial: focused tests cover the REST payload, background action receipt, credential non-echo on rejection, required-field gating, masked accessible input, synchronous completion, and background status completion. Live secret persistence in a Hermes profile, remote authentication against a real Gateway, Windows input/packaging behavior, failure/reconnect reconciliation, and source-paired acceptance remain open.

Validation: PASS full `cargo test -p hermes-native --features agent-automation --locked` (424 library, 15 automation protocol, 3 launcher tests, and doc tests); `cargo check`, rustfmt, package/task/progress validators, and `git diff --check` follow after evidence updates. No live Gateway or physical Windows interaction was performed.

### Revision 260 — MCP install disconnect safety and regenerated progress (2026-11-19T22:38Z)

PAR-0268 now clears secret-bearing install drafts when the Gateway disconnects, reports an in-flight synchronous install as outcome-unknown before the operator can retry, and permits a background action to resume status polling only against the same profile/instance/authority owner. Polling stops after the pinned ten-minute action window. The PAR-0267 progress generator now points to the pinned Desktop REST catalog contract and current test locator instead of the obsolete `mcp.catalog` RPC. The implementation progress map regenerates successfully at 60/499 reviewed (6 implemented, 54 partial, 439 unknown); the chat/tool ledger reports 29/173 with mapped evidence (1 implemented, 28 partial). These are evidence counts, not a completion percentage.

Validation: PASS seven focused MCP catalog tests; full locked feature suite (425 library, 15 automation protocol, 3 launcher tests, and doc tests); locked workspace/all-target check (existing dead-code warnings only); `cargo fmt --check`; UCM package validator (565 target behaviors and 30 implementation receipts); Doofus task validator; both progress generators; and `git diff --check`. A generator attempt first exposed the obsolete PAR-0267 test locator; the reference was corrected, PAR-0268 evidence was added to the generator, and regeneration passed. The maps now show 61/499 reviewed (6 implemented, 55 partial, 438 unknown) and 29/173 chat/tool requirements with mapped evidence (1 implemented, 28 partial). No live Gateway, remote credential persistence, or physical Windows behavior was tested. Source acceptance remains 0/499.

### Revision 261 — MCP catalog evidence receipts (2026-11-19T22:44Z)

Committed behavior revision `4e52f5cdec82f4312affbf18f1958cc9ec208a1b` is bound to EV-0046 (catalog installation) and EV-0047 (corrected Desktop REST browsing). The install capability is now recorded as partial across the UCM capability map, crosswalk, UI inventory, and machine-readable full map. EV-0047 supersedes the obsolete bot-oriented browse receipt EV-0045 without deleting history. Package validation passes with 32 implementation receipts; both JSON receipts and the machine-readable map parse. The progress projection remains 61/499 reviewed (6 implemented, 55 partial, 438 unknown), and 29/173 chat/tool rows have mapped evidence (1 implemented, 28 partial). The optional PyYAML parse is skipped because PyYAML is not installed; the package's own schema/receipt validator passes. Live Gateway, remote secret persistence, Windows, and pinned-source pair validation remain open.

### Revision 262 — Live tool progress transcript projection (2026-11-19T23:03Z)

PAR-0043 now handles `tool.progress` on the matching running transcript row, with bounded progress text, percentage display, profile/session isolation, batched MCP row fanout, and cleanup on completion, turn end, and error. Progress is included in the accessible tool label. Headless coverage includes active rendering and cleanup, batch fanout and text bounds, late events after stop, and profile isolation when runtime/tool IDs are reused. The implementation report now has 62/499 reviewed (6 implemented, 56 partial, 437 unknown); the scoped chat/tool report has 30/173 mapped (1 implemented, 29 partial, 143 unknown). These are review/evidence coverage counts, not a completion percentage.

Validation: PASS full locked feature suite (428 library, 15 automation protocol, 3 launcher tests, and doc tests); PASS locked workspace/all-target check, `cargo fmt --check`, task validator, both progress generators, and `git diff --check`. Workspace check has only existing dead-code warnings. The initial implementation-progress generation exposed a reference to this not-yet-appended plan revision; the record was appended before regeneration. PAR-0043 remains partial: live Gateway/MCP notification behavior, interrupted-turn source parity, installed Windows rendering, and source-paired acceptance are unverified.

### Revision 263 — Expand tool arguments and output (2026-11-19T23:20Z)

PAR-0042 now exposes the full raw Arguments and Result payload in an accessible, collapsed-by-default “Tool payload” disclosure in Advanced interface mode. JSON objects and persisted JSON strings are pretty-printed; plain scalar text is preserved; rendered payload is capped at 20,000 characters. Simple mode keeps the raw technical payload hidden while retaining the normal tool row. The native UI automation test opens the disclosure through an AccessKit action and confirms both sections become available; formatter tests cover JSON, plain text, missing payload, and truncation. Implementation coverage is now 63/499 (6 implemented, 57 partial, 436 unknown); scoped chat/tool evidence is 31/173 (1 implemented, 30 partial, 142 unknown). These are evidence coverage counts, not a completion percentage.

Validation: PASS focused payload tests; full locked feature suite, workspace/all-target check, `cargo fmt --check`, task validator, both progress generators, UCM package validator, and diff check recorded after this revision's implementation. The pinned source retains an independent persisted product/technical tool-view preference, while native currently maps visibility to its Simple/Advanced interface mode; that preference difference remains open. Live Gateway, installed Windows interaction, and source-paired acceptance remain unverified.

### Revision 264 — Tool image preview and enlarge action (2026-11-19)

PAR-0044 now recognizes image candidates on tool transcript rows, renders local image previews through the bounded asynchronous file preview store, and renders remote previews through the existing authenticated Gateway reader scoped to the originating profile and session. An accessible “Open tool image” action opens a resizable image window. Focused headless tests cover result/argument candidate precedence, image filtering, and opening the accessible enlarge action. The capability remains partial: remote images use the existing 512×384 preview, data URLs and zoom/pan are not supported, retry behavior is absent, and live Gateway, installed Windows, and source-paired acceptance remain open.

Validation: PASS focused PAR-0044 tests and `cargo check -p hermes-native --locked --features agent-automation`; full-suite and package/task/progress validation are recorded in the execution log. Evidence review counts are generated from the fixed source overlay and are not a completion percentage.

### Revision 265 — Skill detail content and source path (2026-11-20)

PAR-0255 now adds a profile-scoped native detail view for the selected installed skill. The Gateway reader follows the pinned `GET /api/skills/content?name=...` contract, validates the returned name/path/content bounds, and fences pending results by request, profile, connection instance, and authority epoch. The Skills view shows the source path and skill instructions, with an explicit reload when the active profile changes. Headless coverage verifies the loaded content and source path remain associated with the active owner.

PAR-0255 remains partial: live/local/remote Gateway responses, installed Windows interaction, and source-paired acceptance remain unverified; edit, lock, archive, and hub installation/update are separate workflows. The broad evidence overlay now records this behavior; its counts are evidence coverage only and must not be described as completion.

Validation: focused `skill_detail_load_is_profile_fenced_and_keeps_source_path` passes. Full feature suite, workspace check, progress generation, UCM package validation, task ledger, and publication remain in progress.

### Revision 266 — Public Skills hub browse slice (2026-11-20)

PAR-0256 now fetches the pinned public skills.json catalog on a background worker, parses bounded rows and metadata, caches successful results for 30 minutes, and renders a native search/list/detail view with retry/error states and 60-result paging. A regression test verifies that selecting a result keeps its detail pane selected across successive egui frames. The installed Skills view remains profile-scoped and separate.

This is partial implementation evidence: the pinned CatalogBrowser also merges installed rows, displays discovery shelves and featured picks, supports category/source/tag facets, sort options and a card/list preference. Live feed and Gateway behavior, Windows interaction, and source-paired acceptance remain unverified.

Validation: full locked feature suite passed (442 library, 15 automation protocol, 3 launcher tests); locked workspace/all-target check, rustfmt, both progress generators, task schema validation and pinned package validation passed. The UCM validator skipped YAML parsing because PyYAML is unavailable; its other checks passed.

### Revision 267 — Profile-scoped Skills hub install and live log (2026-11-20)

PAR-0257 now resolves the pinned skill install identifier rules (explicit install ID, optional/built-in fallback, and ClawHub namespace), posts a profile-scoped install request through the Hermes Gateway, validates its bounded action receipt, and polls the returned action status. The selected catalog detail shows live action lines, spinner, completion, and bounded failure text. Results are fenced by profile, gateway instance, authority epoch, action name, and request ID; a completed successful install refreshes the installed Skills inventory.

This remains partial. Hermes live logs are polled and rendered, but the pinned security-scan View scan action, exact retry behavior after scan refusal, live Gateway/Windows checks, and source-paired acceptance remain open. PAR-0256 Browse still lacks installed/catalog merging, discovery shelves, facets, sorting, and the card/list preference.

Validation: full locked feature suite passed (445 library, 15 automation protocol, 3 launcher tests); locked workspace/all-target check, rustfmt, both progress generators, task schema and pinned package validation pass. Strict live/source-paired acceptance remains pending.

### Revision 268 — Skill Hub security scan review (2026-11-20)

PAR-0257 now recognizes the pinned Desktop's current and legacy install-block messages and exposes a “View security scan” action only after a security-gated failure. The read-only GET uses the active Hermes profile, validates the returned identifier, policy and bounded finding fields, and is fenced by request, profile, Gateway instance and authority epoch. The selected skill detail displays the scan verdict, policy, summary, reason and findings. A user can retry with the ordinary Install skill action; the client never sends a force override and Hermes remains authoritative.

This remains partial: exact live Gateway behavior, Windows interaction, process cancellation and source-paired acceptance are open. PAR-0256 installed/catalog merging, discovery shelves, facets, sort modes and card/list preference also remain open.

Validation: PASS full locked feature suite (449 library, 15 automation protocol, 3 launcher tests); PASS locked workspace/all-target check, rustfmt, both progress generators, task schema validation, UCM package validation (565 behaviors/items, 14 source receipts, 38 implementation receipts; YAML parse skipped because PyYAML is unavailable), and diff check. Live Gateway, Windows and source-paired validation remain open.

### Revision 269 — Installed Skills update action (2026-11-20)

PAR-0258 now exposes the pinned “Update installed” action on the installed Skills page. The native Gateway adapter sends one profile-scoped POST to `/api/skills/hub/update`, validates the `skills-update` receipt, polls the corresponding bounded action-status endpoint, and shows live log output and success/failure state. Request and status results are fenced by profile, Gateway instance, authority epoch, request/action identity, and receipt PID. On successful completion the Skills inventory reloads. The start request is never automatically replayed; if its receipt cannot be confirmed, the UI tells the user to check the action log before retrying.

This remains partial: the pinned catalog has separate update-check and per-skill update workflows; they are not implemented by the batch “Update installed” action. Live Gateway update, packaged Windows interaction, cancellation, uncertain-start reconciliation, and source-paired/formal acceptance remain open.

Validation: PASS full locked feature suite (453 library, 15 automation-protocol, 3 launcher tests); PASS locked workspace/all-target check, rustfmt, both progress generators (68/499 overall reviewed; 36/173 chat/tool evidence-mapped), task schema validator, pinned package validator (565 behaviors/items, 14 source receipts, 39 implementation receipts; YAML parse skipped because PyYAML is unavailable), and diff check. Live Gateway, Windows and source-paired validation remain open.

### Revision 270 — Skill Hub category facet (2026-11-20)

PAR-0253 adds category filtering to the native Skill Hub catalog. Category options are derived from the loaded catalog, sorted alphabetically with Other last, and support multi-select OR semantics; the All control clears the selection. Category filtering composes with the existing text search, resets the current detail selection and paging limit when changed, and uses accessible category names. A headless egui regression verifies Research excludes the Productivity result and All restores it.

This remains partial because live Gateway, packaged Windows interaction, and source-paired/formal acceptance have not been performed. The installed Skills list remains text-search based. The broader Hub still lacks installed/catalog merging, discovery shelves, source/tag facets, sort modes, and the card/list preference.

Validation: PASS full locked feature suite (453 library, 15 automation-protocol, 3 launcher tests); PASS locked workspace/all-target check, rustfmt and diff checks. Focused headless category/search composition regression passes. Evidence review coverage and chat/tool mapped counts are regenerated in the progress overlay; live/source-paired acceptance remains open.

### Revision 271 — Toolsets inventory source visibility (2026-11-20)

PAR-0259 confirms the native Toolsets page already loads the profile-scoped inventory and renders each visible toolset's name, description, configuration/enabled state, and included tool names. The pinned Desktop excludes five platform/internal entries from this user-facing list; the native page now applies the same hidden set (`discord`, `discord_admin`, `yuanbao`, `context_engine`, `moa`). A headless egui test verifies all five predicate cases, the visible Web Search row and its included tools, and absence of the Discord row/tool.

This remains partial: live Gateway, packaged Windows, and source-paired/formal acceptance remain open. Toolset themes/featured ranking, usage counts, and detailed configuration panels remain separate work.

Validation: PASS full locked feature suite (454 library, 15 automation-protocol, 3 launcher tests); PASS locked workspace/all-target check, rustfmt, progress generation, task validator, UCM package validator, and diff check. No live profile was used.

### Revision 272 — Toolsets master toggle and serialized updates (2026-11-20)

PAR-0260 adds the accessible All switch over the full Desktop-visible Toolsets inventory, regardless of search. Changes run one at a time to avoid overlapping config read-modify-write mutations. A denied mutation rolls back the current row and stops the remaining batch. A Gateway disconnect clears pending UI state, restores the last confirmed local value, and flags the backend outcome as unknown until the inventory is refreshed.

This remains partial: live Gateway behavior, packaged Windows interaction, and source-paired/formal acceptance are open. Toolset theme/featured ranking, usage counts, and detailed configuration views remain separate gaps.

Validation: PASS focused headless egui/UI-worker regression for search-independent scope, hidden rows, serialized requests, denial rollback/stop, and disconnect uncertainty; PASS full locked suite (455 library, 15 automation-protocol, 3 launcher tests); PASS locked workspace/all-target check, rustfmt, progress generation, task validation, pinned package checks, and diff check.

### Revision 273 — Toolsets prerequisite readiness state (2026-11-20)

PAR-0261 confirms that native Toolsets already displays whether each visible item is “Configured” or “Needs setup”. The headless inventory regression now exercises both states, while the pinned Desktop detail view's warning pill and `ToolsetInfo.configured` field are recorded in the evidence map.

This remains partial: the current Gateway schema provides only a configured boolean, so the native screen cannot name individual missing keys/providers. Live Gateway, packaged Windows interaction, and source-paired/formal acceptance remain open.

Validation: PASS focused `toolsets_catalog_renders_included_tools_and_hides_desktop_internal_rows`; progress generators, task validation, and UCM package validation pass. The full locked suite and workspace check passed immediately before this test-only addition.

### Revision 274 — Linked Desktop plugin permission boundary (2026-11-20)

PAR-0269 is explicitly recorded as not implemented in Hermes Native. The pinned Desktop's `preview.executeJavaScript` per-origin grants live in Electron app-local storage and are shown/revoked only for Desktop renderer plugins declaring that capability. The native app currently hosts Hermes Agent Plugins through Gateway APIs; this is a separate plugin model with no Desktop renderer-plugin inventory or origin-grant store. EV-0060 records the source audit. A faithful native port depends on a dedicated Desktop-plugin host and app-local permission persistence; the app must not fabricate preview-script grants for AgentPluginInfo rows.

This is an architectural integration gap, not a missing Gateway request. Plugin permissions remain in the approved user scope. Chat/tool work can proceed independently while a native host design remains open.

Validation: PASS pinned-source/native-model audit and UCM package validator. No implementation or live behavior is claimed for PAR-0269.

### Revision 275 — New Chat create-and-send evidence (2026-11-20)

PAR-0033 is now evidence-mapped as partial. A full-app headless egui regression clicks Send in New Chat, observes the profile-scoped `session.create`, delivers the receipt with separate runtime and stored IDs, and verifies that the original draft is submitted with the runtime ID while navigation uses the stored ID. The Gateway test fixture now filters unrelated commands so it waits for the specific create and submit operations.

This does not establish complete PAR-0033 parity: live authenticated Gateway behavior, create/submit failure handling, and source-paired acceptance remain open. Visual matching is outside the current feature-parity goal.

Validation: PASS focused regression `new_chat_send_creates_session_then_submits_draft_on_runtime_id`; PASS rustfmt, progress generators, task validator, package validator (565 target behaviors/items, 15 source receipts, 45 implementation receipts; YAML parsing skipped because PyYAML is not installed), and diff check. Generated progress is 74/499 broadly reviewed and 42/173 chat/tool requirements mapped; neither count is a completion percentage.

### Revision 276 — Incremental assistant rendering evidence (2026-11-20)

PAR-0034 is now evidence-mapped as partial. A staged headless egui test follows the pinned Desktop streaming test: the first assistant chunk is visible before completion, a later delta extends the same bubble, and the active Stop control disappears after final text settles without a duplicate assistant row.

The native stream reducer already handled these events; this slice closes the missing user-visible regression. Authenticated live stream behavior, the pinned loading-status semantics, and source-paired acceptance remain open.

Validation: PASS focused regression `incremental_assistant_delta_is_visible_before_terminal_message_complete`; PASS rustfmt and diff check. The package and progress validators are run after evidence-map updates.

### Revision 277 — Final assistant text merge evidence (2026-11-20)

PAR-0035 is evidence-mapped as partial. The existing `message_stream_events_project_into_the_active_runtime_transcript` regression proves that multiple deltas are settled into one final assistant row without duplication. The pinned `mergeFinalAssistantText` contract also preserves tool-delimited text/reasoning parts and ignores empty terminal text; Hermes Native's string-based transcript does not fully reproduce those part semantics.

Validation: PASS task evidence update and progress generators; UCM package validation and documentation checks are run before publication. Live Gateway and source-paired acceptance remain open.

### Revision 278 — Interim and tool-delimited assistant stream boundaries (2026-11-20)

PAR-0035 now seals streamed assistant bubbles on `message.interim` and tool-call boundaries, opens a separate response bubble after tool work, removes an exact cumulative interim prefix from terminal text, and preserves streamed text when a successful terminal frame is empty or whitespace-only. Partial-error terminal text also removes an already displayed interim prefix. Headless reducer regressions exercise each case.

This remains partial: native transcript rows still use a string body instead of Hermes' structured text, reasoning, and tool parts. Reasoning disclosure, live Gateway behavior, and source-paired acceptance remain open.

Validation: PASS six focused Rust tests covering interim/tool boundaries, cumulative success/error terminal text, empty terminal text, standard stream settlement, and error settlement; PASS `cargo fmt --check`, task schema validation, both progress generators, root and pinned UCM package validation, and `git diff --check`. No live Gateway or paired Windows UI run was used.

### Revision 279 — Chat model and reasoning controls (2026-11-20)

The active chat composer now reads profile/session-scoped `model.options`, displays the configured model picker and reasoning-effort choices for model capabilities, and applies choices through `session.mutate`. Mutations first fetch a fresh `session.resume` revision and execution generation, then validate the returned session/operation/status/revision. Guarded model switches require the Gateway's confirmation token; deferred receipts are surfaced as queued changes. Stale session/profile/connection replies are fenced. PAR-0214 and PAR-0215 are mapped as partial. The headless UI test confirms controls render; separate Gateway fixtures cover scoped options, fresh revision/generation fencing, receipt correlation, guarded confirmation and fail-closed statuses.

PAR-0214/0215 remain partial: the isolated app harness does not click a menu selection, and live Gateway, packaged Windows, source-paired acceptance remain open. Custom model/provider management is out of this slice (PAR-0216/0217).

Validation: PASS `cargo check -p hermes-native --lib`; five focused model Gateway tests and one rendered-controls test; `cargo fmt --package hermes-native --check`; task schema validation; implementation/chat progress generation and both package validators are run after evidence mapping. `git diff --check` passes. No live Gateway behavior is claimed.

### Revision 280 — Custom chat model IDs and provider slugs (2026-11-20)

The model menu now has an explicit custom model entry. It trims model IDs, rejects empty/whitespace-containing/control-character values, suppresses IDs already present in any catalog provider, and offers the candidate under configured providers with the active provider first. A custom ID is remembered only after a successful session model mutation receipt, then appears as a normal row on subsequent catalog reads. The provider identifier is the exact Gateway slug, including `custom:<key>` providers; provider configuration/editing remains a broader Settings workflow. Custom IDs are stored globally by provider slug in UI preferences, matching the pinned Desktop custom-model visibility store.

PAR-0216/0217 are mapped partial. Headless interaction opens the custom-model editor and renders a provider candidate; helper tests validate ID rules and catalog duplicates; preference tests validate provider-scoped persistence; loopback Gateway tests verify fresh revision/generation mutation and exact `custom:local-ollama` slugs. The UI fixture does not activate the candidate row or run through a successful UI-to-Gateway receipt; live Gateway, packaged Windows, and source-paired acceptance remain open.

Validation: PASS `cargo check -p hermes-native --lib`; custom-model validation and persistence tests; fresh profile-scoped model mutation and model-options Gateway tests; rendered model/reasoning/custom-entry UI test; rustfmt and diff checks. Progress and both package validators are run after evidence mapping.


### Revision 281 — Recover an unavailable chat model catalog (2026-11-20)

The chat composer now presents an error-only **Retry model list** action beside the model control, so recovery does not require opening a nested menu. Retrying invalidates only the scoped model-catalog owner and reissues the read on the next composer frame; it does not alter the prompt draft, attachment list, active session, profile, or any model mutation. A rendered headless regression clicks the retry action with the Gateway unavailable and checks those retained values.

PAR-0218 is mapped partial. The pinned Hermes Desktop picker presents a catalog error but has no manual retry button; this native recovery control is an intentional recovery enhancement requested by the acceptance row. The failure regression covers an unavailable Gateway; live catalog error recovery, packaged Windows interaction, and source-paired acceptance remain open.

Validation: PASS focused rendered retry regression, `cargo check -p hermes-native --lib`, `cargo fmt --package hermes-native --check`, and `git diff --check`.


### Revision 282 — Explain structured model/provider errors (2026-11-20)

The transcript now recognizes structured `error_surface` entries for `model_not_found`, `provider_policy_blocked`, and provider-layer failures. It presents cause-specific accessible explanations using the captured provider/model identity, keeps the provider's raw message behind a collapsed Details disclosure, and continues to show partial assistant output. Legacy errors keep their existing raw-text behavior.

PAR-0219 is mapped partial. The pinned Desktop error card also offers code-specific Choose model and provider-settings actions and localized copy; those actions and localization are not yet implemented natively. Live error-surface Gateway events, packaged Windows behavior, and source-paired acceptance remain open.

Validation: PASS focused rendered egui error-card regression, focused catalog-retry regression, `cargo check -p hermes-native --lib`, rustfmt check, and `git diff --check`.


### Revision 283 — Profile-scoped fallback route settings (2026-11-20)

PAR-0220 is in the chat/tool feature scope because this Model > Fallbacks setting controls which model Hermes tries after the active model fails. Native Settings now exposes ordered provider/model route rows for one selected Hermes profile. Gateway config reads use the profile-scoped `/api/config` path and the verified local ticket or remote session-token transport; saves send a sparse `fallback_providers` patch so unrelated config is untouched. Route objects remain JSON through edits and preserve custom fields such as `base_url`, `api_key_ref`, and `api_mode`; legacy `provider/model` strings are normalized on read. Blank add-row drafts stay local and are omitted from the saved list.

Validation: PASS focused `agent-automation` fallback tests (10), PASS `cargo check -p hermes-native --lib`, PASS rustfmt. The full library suite had 477 passing and one independently reproduced unrelated failure in `retry_failed_turn_reuses_submission_id_and_keeps_one_user_row`; the remaining 477 tests pass when that test is skipped. The native editor currently accepts provider/model IDs as text and lacks the pinned catalog selectors and a full UI save/readback fixture. Hermes-owned fallback execution after a default-model failure, live Gateway, packaged Windows and source-paired acceptance remain open.


### Revision 284 — PAR-0220 partial evidence and scope refresh (2026-11-20)

Added EV-0069 bound to implementation commit `24470c4f8ddbd3403cece9fe65fceca3cb2a2a93`, updated the active capability map to partial, and expanded the focused feature scope to 176 rows. The generated chat/tool ledger now maps 51 rows: 1 implemented, 49 partial, 1 not implemented and 125 unknown; all 176 remain pending live-runtime and source-paired verification. The full 499-row inventory has 83 reviewed (6 implemented, 76 partial, 1 not implemented and 416 unknown). These are evidence-coverage counts, not an overall completion percentage.

Validation: PASS root UCM package validator (565 targets, 53 implementation receipts; optional YAML parse skipped because PyYAML is unavailable), PASS archival validator (491 pending rows), PASS task-ledger schema validation, PASS progress generators and `git diff --check`. Publication to origin/main is tracked separately from this local validation result.


### Revision 285 — Fallback catalog selectors and Agent Plugin settings (2026-11-20)

PAR-0220's fallback route editor now loads model options for the selected profile and displays configured provider/model selectors, while retaining custom editable IDs for missing or user-defined routes. Model-option responses are fenced by request and profile. Existing JSON route fields continue to survive edits and writes. The editor remains partial because a rendered UI save/readback regression and live proof of Hermes fallback execution remain open.

Installed Agent Plugins with a manifest settings schema now expose typed boolean, enum, JSON, number, string and secret controls. Only changed nonsecret settings are sent through `plugins.manage action=settings`; secret values are sent sequentially to the selected profile's `/api/env` endpoint, never included in the plugin settings RPC, and never read back. Empty secret input preserves the stored value. If a later secret write fails, the UI reports that earlier secrets may already have been persisted and stops before remaining writes or the settings RPC. This is a supplemental Agent Plugin feature, not the separate Electron Desktop renderer-plugin host requirement PAR-0269.

Validation: PASS 488 locked `agent-automation` library tests, including fallback selector/request-profile fencing, typed plugin settings rendering, secret masking, changed-only payloads, blank-secret behavior, stale-profile fencing, partial secret-save failure, and local/remote secure environment writes; PASS `cargo check -p hermes-native --lib`, rustfmt check, and `git diff --check`. No live Gateway or packaged Windows execution was used. Commit `8a057d15b39b44d07204885a373b435c368c801e` contains the behavior; EV-0069 records the fallback route evidence.


### Revision 286 — Reasoning stream separation (2026-11-20)

The native transcript now strips pinned Hermes reasoning tags from answer text across incremental frames, holds incomplete tag prefixes, routes `reasoning.delta` into a separate reasoning field for active and background sessions, and offers an accessible Thinking disclosure. Simple mode starts the disclosure collapsed. The raw accumulated stream is discarded when the assistant segment is sealed. PAR-0046 and PAR-0047 are recorded as partial because the profile-level `display.show_reasoning` setting and live Gateway/source-paired acceptance remain open.

Validation: PASS full `agent-automation` native library suite (498/498), focused scrubber and transcript reducer tests, Simple-mode accessible disclosure test, `cargo check -p hermes-native --lib`, rustfmt, `git diff --check`, and task state validation. Commit `259fbf21f25bd89b1968fea30a5bf989f9ef6814` contains the implementation. No live Gateway or packaged Windows run was performed.


### Revision 287 — Profile reasoning preference (2026-11-20)

Native startup now loads the active profile's `display.show_reasoning`, applying `display.platforms.cli.show_reasoning` before the global value and defaulting off when unset. Both local ticket-authenticated and remote-authenticated configuration readers retain the selected profile; stale profile responses are discarded. A native control for changing the setting is still open.

Validation: PASS focused profile HTTP and precedence fixtures, disabled-preference accessible UI regression, full 501-test `agent-automation` library suite, `cargo check -p hermes-native --lib`, rustfmt and `git diff --check`. Live Gateway and packaged Windows behavior remain unverified.


### Revision 288 — Owner-scoped backend metadata for attachment routing (2026-11-20)

PAR-0062 now captures `session.info` `cwd` and `terminal_backend` per connection/profile/runtime session. Raw Gateway events receive their stable connection ID when polled; the app rejects stale-connection updates and only mutates a uniquely matching stored-session view. Active chat state is saved before its metadata is updated, so a later session switch retains the values.

Validation: PASS focused owner-fencing regression and full locked `agent-automation` package suite (503 library + 15 protocol + 3 launcher), `cargo check -p hermes-native --lib`, rustfmt and `git diff --check`. EV-0075 records partial prerequisite evidence. The metadata is not yet consumed by path-versus-bytes routing, so byte uploads remain the default; live Gateway and packaged Windows behavior remain unverified.


### Revision 289 — Owner-aware path-versus-bytes attachment policy (2026-11-20)

PAR-0062 now uses the cached owner-scoped backend metadata when staging non-image composer paths. Hermes gets an inline `@file:` reference only when the active session view uniquely matches the runtime/profile/stored-session owner, the endpoint is an unauthenticated loopback gateway, the terminal backend is `local`, and the host path and backend cwd are both absolute with the same path style. Images, remote/authenticated endpoints, containers, unknown backend state, missing cwd, and Windows/POSIX path mismatches keep the existing byte-upload RPC. The existing upload limit, request fencing, and failure behavior are unchanged. EV-0076 records partial evidence.

Validation: PASS focused policy and rendered flow tests; full locked `agent-automation` package suite (505 library + 15 protocol + 3 launcher), `cargo check -p hermes-native --lib`, rustfmt and `git diff --check`. Live Gateway outcomes, direct file-reference execution and packaged Windows behavior remain unverified.


### Revision 290 — Continue a cut-off assistant response (2026-11-20)

When a structured assistant error identifies Hermes' `truncated` condition, the transcript now offers an accessible Continue action. It sends `continue` through the existing chat session when the composer can submit safely; otherwise it preserves the user's draft and inserts the continuation prompt into the input. Other error codes do not show this action.

Validation: PASS rendered action and full-app headless tests for active-session submission and draft fallback; full locked `agent-automation` package suite (507 library + 15 protocol + 3 launcher), `cargo check -p hermes-native --lib`, rustfmt and `git diff --check`. EV-0077 records partial PAR-0050 evidence. Live Gateway, packaged Windows interaction and source-paired acceptance remain open.


### Revision 291 — Recover Stop after a stale runtime session (2026-11-20)

PAR-0049 now makes Stop recover from Hermes returning `session not found` for an interrupted runtime session. The Gateway resumes the matching stored session without replaying its messages, verifies the stored-session identity, requires a fresh execution generation, and retries `session.interrupt` once. The UI rebinds only the matching profile/connection/stored-session view and preserves the partial assistant transcript. Resume failures retain the original interrupt error; retry count is bounded.

Validation: PASS full locked `agent-automation` package suite (510 library + 15 protocol + 3 launcher), focused stale-runtime recovery and resume-failure tests, owner-scoped UI rebind test, `cargo check -p hermes-native --lib`, rustfmt and `git diff --check`. Live Gateway, packaged Windows behavior and source-paired acceptance remain open.


### Revision 292 — Safe Markdown links and renderer evidence (2026-11-21)

PAR-0039 now captures CommonMark link destinations before render and routes user clicks through a validated host URL command. HTTP(S) links with a host and no embedded credentials open in the system browser; recognized bare domains normalize to HTTPS; `mailto:` remains user initiated; heading fragments stay within the transcript. `javascript:`, `data:`, `file:`, relative paths and other custom schemes cannot emit host navigation. Headless full-app tests prove allowed and rejected click behavior. PAR-0036 through PAR-0038 are now evidence-mapped as partial: the app already rendered Markdown, lists, GFM tables, fenced code and code-copy; the fixture regression checks their visible content. Backend-aware filesystem/media preview, rich pinned Streamdown features, syntax-theme specifics, resizable table behavior, packaged Windows behavior and source-paired acceptance remain open.

Validation: PASS focused locked `agent-automation` Markdown tests (4/4); full locked package suite (513 library + 15 protocol + 3 launcher), `cargo check -p hermes-native --lib --locked`, rustfmt and `git diff --check`. UCM package validators are pending commit-bound evidence receipts. Live Gateway, packaged Windows and source-paired acceptance remain open.


### Revision 293 — Local Markdown file preview within the active session project (2026-11-21)

PAR-0039 now routes a clicked project-contained local Markdown/file link into the existing DoofusDock preview tab. Preview is allowed only when the current route, stored/runtime/profile view, unauthenticated loopback Gateway, and Hermes-reported `local` terminal backend match; the target must exist and canonicalize inside the backend-reported project directory. Local `file:` URLs and relative paths resolve through URL decoding. Links that resemble previewable file names are excluded from bare-domain normalization, fixing the observed `report.md` → `https://report.md/` misroute. The existing safe external-link behavior is preserved. Remote endpoints, containers, mismatched/stale sessions, traversal, missing files, and out-of-project targets fail closed.

Validation: PASS focused Markdown tests (6/6), full locked `agent-automation` package suite (515 library + 15 protocol + 3 launcher), `cargo check -p hermes-native --lib --locked`, rustfmt and diff checks. No live Gateway or packaged UI run was performed. PAR-0039 remains partial: remote filesystem reading, media players and complete pinned Markdown media/directive behavior are open, along with packaged Windows and source-paired acceptance.

### Revision 293 — Keyboard navigation for slash suggestions (2026-11-21)

PAR-0067 now supports ArrowUp/ArrowDown selection in the focused composer, including wraparound across the visible 24-row list. Enter and Tab insert the highlighted suggestion into the draft and share the existing no-send path with mouse selection. The selected row is visibly highlighted, the composer retains focus for the keyboard flow, and the draft is persisted using the existing chat-view/prepared-image lifecycle. Existing gateway query scoping, filtering, and mouse insertion are preserved.

Validation: PASS rendered headless keyboard test for both arrow keys, wraparound, Enter and Tab; suggestion choice emits no prompt submission. PASS full locked `agent-automation` suite (516 library + 15 protocol + 3 launcher), rustfmt and diff checks. This remains partial: directive chips, mid-message triggers, suggestion cache invalidation, special local commands, live Gateway, packaged Windows and source-paired acceptance remain open.

### Revision 294 — Preserve review dates in generated progress (2026-11-21)

The implementation progress generator now retains each requirement's existing `reviewed_on` date when its state, evidence level, evidence references, and known gaps are unchanged. A changed evidence record receives the current review date; newly unknown rows remain blank. This prevents a routine regeneration from implying that every mapped requirement was re-reviewed.

Validation: PASS both progress generators; repeated generation produces byte-identical broad and scoped CSVs. Existing review counts and all pending live/source-pair states are retained.


### Revision 295 — Fail closed for missing saved remote credentials (2026-11-21)

Startup now reports an actionable error when the selected saved remote Gateway has no endpoint-matched token or OAuth session, instead of starting the local Gateway while retaining the remote connection identity. The saved connection selection and any other stored descriptors remain unchanged. This is a connection-safety prerequisite; a connection picker, full operation/result fencing, live Gateway reattach, and packaged Windows acceptance remain open.

Validation: PASS focused locked `agent-automation` test `saved_remote_connection_without_credentials_does_not_fall_back_to_local`. The full package suite and remote live-runtime acceptance remain to be run.
### Revision 298 — Prior user message editing first native slice (2026-11-22)

PAR-0051 now exposes Edit message for unique persisted user rows with a positive numeric `row_id`. A separate dialog leaves the active composer draft and attachment list intact. It identifies later visible user turns and requires explicit confirmation before a deep cut. Before submit, the app revalidates the same Gateway connection, profile and runtime session, unique target row and original text, pending-message state, and later-turn count. The native Gateway sends `prompt.submit` with `confirm_truncate` and `truncate_before_row_id`, adding `confirm_deep_truncate` only after consent. Local transcript history remains intact until Gateway admission; only the matching target and later local rows are replaced after an admission receipt.

Validation: PASS focused Gateway payload, rendered edit eligibility/deep-confirmation/draft-preservation, edit submission/owner-fence, and stale later-turn count tests; full locked `agent-automation` suite (523 library + 15 protocol + 3 launcher); all-target check, rustfmt and diff checks. Still open: authoritative live Gateway behavior, in-flight response interruption, historical attachment semantics, packaged Windows behavior, and fixed-source acceptance. This is partial implementation evidence, not feature acceptance.

### Revision 299 — Interrupt before editing a running turn (2026-11-22)

PAR-0051 now keeps the Edit message action available for an admitted active response. Confirmed edits queue the existing owner-scoped `session.interrupt` first and wait for its matching receipt; only then does the app revalidate active connection/profile/runtime, stable target text and the later-user-turn count before queuing truncating `prompt.submit`. A disconnect restores the edit draft. An interrupt error preserves the original transcript and never submits the edit automatically. Edit prompt admission uncertainty is not routed through the ordinary “Retry same message” path, which would lose truncation parameters; definitive Gateway refusal restores the edit text without replacing the current composer draft or attachments. Transcript changes still wait for prompt admission.

Validation: PASS rendered active-turn edit availability, interrupt-before-edit order, uncertain-interrupt no-send, refusal draft/attachment preservation, stale turn count, stable-row payload and admission-gated transcript tests; full locked suite (526 library + 15 protocol + 3 launcher); all-target check, rustfmt and diff checks; progress generators; task validator; root and archival package validators. Remaining: busy 4009/running-stop cooldown parity, historical attachment semantics, live Gateway response/refusal/recovery, packaged Windows behavior, and pinned-source acceptance. This remains partial evidence.

### Revision 300 — Recover a prior-message edit from Gateway busy cooldown (2026-11-22)

The Gateway transport preserves JSON-RPC code 4009 in the refusal text while retaining its existing refusal prefix. If a prior-message edit receives this definitive busy refusal, the app queues one owner-scoped `session.interrupt`, waits for its matching receipt, revalidates the edit through the existing path, and retries once. The retry flag travels with the edit, so a second busy refusal restores the edit dialog and does not loop. Unknown interrupt outcomes never submit the truncating edit; local history changes only after admission.

Validation: PASS Gateway 4009 parsing and rendered/app lifecycle regression for refusal → interrupt → one edit retry → second refusal; full locked suite (528 library + 15 protocol + 3 launcher); all-target check, rustfmt and diff checks. Live Gateway, historical attachment semantics, packaged Windows behavior, and pinned-source acceptance remain open. This is partial implementation evidence.

### Revision 301 — Confirm edit attachment semantics from pinned source (2026-11-22)

The pinned `planEdit` replaces the edited message's parts with one new text part, and `runRewindSubmit` sends only edited text plus truncation identity/confirmation. Therefore, prior image/file parts are intentionally absent from the replacement turn; native text-only edit behavior already matches. The source edit composer separately accepts newly dropped files, uploads them through the existing attachment routes, and inserts the returned refs into the edited text. Native's edit dialog does not yet support adding new files. Preserve all existing main-composer attachment behavior; track edit-dialog upload as a separate agent-workflow gap.

Validation: Read-only source inspection of `rewind.ts#planEdit`, `rewind.ts#runRewindSubmit`, `user-edit-composer.tsx#handleDrop`, and `methods_prompt.py#_truncate_history_for_submit`. No code changed and no tests were run for this audit. Local process inspection found no Hermes Gateway process, so live Gateway behavior remains unavailable in this environment. PAR-0051 remains partial.

### Revision 302 — Add files to prior-message edits (2026-11-22)

The native edit dialog can now attach new images and files through the existing session-scoped Gateway upload method, for either a Windows picker or a drop on the edit text area. References returned by Hermes are included in the replacement text as the pinned edit composer does. Uploads are tracked only in the separate edit draft; the current composer text and attachments are untouched. The edit cannot submit while an upload is pending or failed, and its receipt is bound to the same Gateway connection, profile and session. Existing attachments on the old turn remain dropped as the source specifies.

Validation: PASS headless UI access to the new attachment control, edit-image upload/receipt/prompt composition while preserving the current composer, pending-upload no-submit, busy 4009 retry, and full locked suite (530 library + 15 protocol + 3 launcher); all-target check, rustfmt and diff checks. Live Gateway, physical Windows picker/drop behavior, and formal pinned-source acceptance remain open.

### Revision 303 — Regenerate a prior assistant answer (2026-11-22)

PAR-0052 adds an accessible Regenerate answer action to assistant messages only when the nearest preceding user prompt has a unique positive durable `row_id`. The dialog displays that prompt read-only, preserves the current composer draft and attachments, and requires explicit consent when the truncation would remove later user turns. Submission uses the same owner-fenced Gateway truncation path as message edits, sends the stable row ID and rebind IDs for surviving transcript rows, and changes the local transcript only after admission. Returned survivor mappings update durable IDs; missing/null mappings drop stale IDs rather than guessing. A missing/ambiguous durable target remains unavailable, and live Gateway behavior is not yet verified.

Validation: PASS focused regeneration/target/rebinding and edit no-stale-row regressions; full locked suite (537 library + 15 protocol + 3 launcher); all-target locked check, rustfmt check, diff check, both progress generators, task validator and pinned-package validator (74 implementation receipts). PyYAML is unavailable, so the package validator skipped its optional YAML parse. PAR-0052 remains partial; live Gateway, packaged Windows interaction and formal pinned-source acceptance remain open.

### Revision 304 — Resume stale Gateway runtime before a prior-message edit (2026-11-22)

PAR-0051 now follows the pinned rewind submit recovery when the edit's initial `prompt.submit` is explicitly refused with `session not found`: it resumes the exact stored session under the captured profile, requires the response to identify that stored owner and a nonempty runtime ID, emits a connection-scoped runtime-rebind event before retrying, and retries the unchanged edit payload once. The retry retains the same submission ID, replacement text and attachment references, stable truncation row, deep-cut consent, and survivor-row rebind list. The app updates only the matching stored-session/profile/Gateway connection owner and retargets the pending edit before the retry receipt or later stream events are handled. Resume errors, owner mismatch, unknown submit outcomes, or a closed UI event channel do not trigger another submit; history still changes only after a successful admission receipt.

Validation: PASS local WebSocket actor fixtures for exact single-retry payload fidelity and wrong-owner fail-closed behavior; PASS app owner-rebind and admission reconciliation regression; full locked suite (540 library + 15 protocol + 3 launcher); all-target locked check, rustfmt, diff check, progress generators and task/package validators. No installed/live Gateway was contacted. PAR-0051 remains partial: live Gateway behavior, packaged Windows interaction and pinned-source acceptance remain open.


### Revision 305 — Edit failed prompts without durable row IDs (2026-11-22)

PAR-0051 now exposes an Edit failed message action for a local user turn followed immediately by an assistant error, even when Hermes has not assigned a durable row ID. The action is keyed by the stable local submission ID and revalidates that ID, exact text, user role, and failed-turn adjacency before sending. It uses plain `prompt.submit` with no truncation parameters; new image attachments follow the normal attachment payload. The original transcript remains visible until admission. On admission, only the failed local user/error pair is removed and the newly admitted prompt is appended; later turns, the active composer draft, and its attachments remain intact. A definitive refusal restores the edit draft and preserves the original failure, while an unknown outcome is not replayed automatically.

Validation: PASS rendered failed-turn edit affordance/dialog, plain-submit routing, admission replacement, refusal preservation, and focused full-app regressions. The full locked suite, all-target check, evidence generators, task/package validators, and commit-bound evidence remain to be run. Live Gateway, packaged Windows interaction, and formal pinned-source acceptance remain open.


### Revision 306 — Validate failed-turn editing (2026-11-22)

Validation update for Revision 305: PASS the full locked `agent-automation` suite (543 library + 15 protocol + 3 launcher), all-target locked check, `cargo fmt --all --check`, `git diff --check`, both progress generators, 19/19 task-continuity tests, Doofus task-state schema validation, and both pinned capability-package validators (76 implementation receipts; optional PyYAML parse skipped). Focused rendering, plain-submit routing, admission replacement and refusal-preservation tests all pass. The runtime and formal pinned-source acceptance gaps remain.


### Revision 307 — Resolve missing durable row IDs for prior-message edits (2026-11-22)

For a prior user message whose local transcript row has no durable Gateway row ID, native now performs a bounded, authenticated, profile-scoped read of the pinned session messages endpoint. It pages oldest-first in batches of 500, caps history at 50,000 rows / 16 MB / 100 pages, validates session/profile/pagination ownership, and matches exact trimmed user content against durable positive row IDs while excluding typed display-only rows. A unique match follows the existing confirmed truncating edit flow; duplicate text resolves only when both the local target is the latest visible user turn and the durable match is the last persisted user row. Any missing, ambiguous, malformed, over-limit, or failed lookup safely falls back to plain prompt submission with no truncation. Lookup receipts are fenced by request, stored/runtime session, profile, Gateway connection, original text and local owner; stale receipts do not submit.

Validation: PASS 25 edit-filtered regressions and full locked agent-automation package suite (550 library + 15 protocol + 3 launcher); all-target check, rustfmt and diff checks, continuity/state validators, and pinned/archival package validators are pending this record update. Live Gateway, packaged Windows behavior, pagination under concurrent mutation, and formal pinned-source acceptance remain open. PAR-0051 stays partial.


### Revision 308 — Final validation for durable edit-row resolution (2026-11-22)

Revision 307 validation is complete: PASS 25 edit-filtered tests; PASS full locked suite (550 library + 15 protocol + 3 launcher); PASS all-target locked check, rustfmt and diff check; PASS both progress generators, 19/19 task-continuity tests, task-state schema validation, root capability-package validation (77 receipts; optional YAML parsing skipped because PyYAML is not installed), and the archival package validator (491 pending rows). The broad review remains 97/499 (6 implemented, 90 partial, 1 not implemented, 402 unknown); chat/tool remains 63/176 (1 implemented, 61 partial, 1 not implemented, 113 unknown). Those are evidence-coverage counts, not product completion. PAR-0051 remains partial; Gateway, packaged Windows, concurrent pagination and formal source acceptance remain open.


### Revision 309 — Persist independent session drafts (implementation plan) — 2026-11-22

PAR-0060 has a concrete native state-loss gap: drafts survive ordinary in-process session switches, but the 32-entry session-view LRU may evict a nonempty draft, and text drafts are not restored after restart. The pinned source persists up to 50 text drafts per session key; attachments remain renderer-memory-only.

Implementation slice: add an atomic bounded user-data text-draft store keyed by the native connection/profile/stored-session identity; cap at 50 entries and bound each text record; restore it when a session view is first opened; remove the persisted text when the composer clears or is admitted; and keep nonempty text/attachment views out of session-view LRU eviction. Do not persist attachment bytes/references in this slice. Preserve drafts across profile/session switches and process restarts. Storage failure must leave the in-memory draft usable and surface an explicit status.

Validation: store round-trip, clear, cap, corruption and identity-isolation tests; app restore across app instances and profile isolation; regression exceeding 32 cached sessions; no prompt is submitted as a side effect of restore. Run full locked package, all-target check, progress/task validators and pinned/archival package validators. No live Gateway is needed. Remaining source-paired, multi-window race and packaged Windows acceptance stay separate.


### Revision 310 — Persist independent session drafts (implementation validation) — 2026-11-22

Implemented a bounded atomic JSON draft store keyed by the existing Gateway connection/profile/session identity. It stores plain text only, rejects malformed and oversized records, caps the store at 50 records, and clears on empty composer state. New Chat and session drafts restore across app instances. Nonempty drafts and attachment views are excluded from 32-entry LRU eviction. A first-render initialization guard preserves already-populated in-memory drafts. Attachments remain memory-only.

Validation: PASS 556 library + 15 protocol + 3 launcher tests; PASS six focused draft tests; PASS all-target locked check; PASS rustfmt and diff checks. The first full run exposed a first-render overwrite and a cleanup assumption in the new tests; both were corrected, and the entire suite then passed. Live Gateway is not required for this local persistence behavior. PAR-0060 remains partial pending source-paired and packaged Windows review.


### Revision 311 — Preserve composer state during model changes (implementation plan) — 2026-11-22

PAR-0061 is P0 for the agent workflow. The pinned Desktop keeps the composer draft in its own composer state while the model pill and session model mutation are separate. Native already renders its session model control independently of `self.draft`; verify that the model-selection UI and its asynchronous receipts never clear or replace unsent text or attachment chips.

Implementation slice: add full-app headless interaction coverage that chooses a different configured model through the rendered model picker and verifies draft plus attachment state after a successful `ChatPolicyMutated` receipt. Cover definitive Gateway refusal and `confirmation_required` as well; in each case the draft and attachments remain unchanged while model/policy status is handled as designed. Make a functional code change only if these tests expose a defect.

Acceptance: model selection originates from the accessible rendered composer control; matching session/profile/connection receipt is used; successful model update changes the displayed model while preserving draft and attachments; refusal and confirmation-required outcomes preserve composer state; stale/wrong-owner result cannot affect the current composer; no prompt is submitted by a model change. Record pinned source pointers and headless evidence. Do not claim live Gateway, packaged Windows, or source-paired acceptance from a fixture.

Validation: focused egui/Gateway regressions, full locked suite, all-target check, formatting/diff, progress generators, task continuity/state and pinned/archival package validators. PAR-0061 remains partial until runtime and source-paired acceptance are established.


### Revision 312 — Preserve unsent composer state through model changes (validated) — 2026-11-22

PAR-0061 now has a rendered model-picker test and owner-scoped receipt coverage. The test preserves text and attachment state through an accepted custom model selection, ignores a stale profile receipt without discarding the current pending mutation, preserves state after provider refusal, and preserves state while awaiting guarded confirmation. The stale receipt path was corrected to validate ownership before taking the pending mutation.

Validation: PASS focused PAR-0061 regression; PASS 557 library + 15 protocol + 3 launcher tests; PASS all-target locked check, rustfmt/diff, both progress generators, 19 task continuity tests, task-state validation, pinned package (79 implementation receipts) and archival package (491 pending rows). PAR-0061 remains partial; live Gateway, packaged Windows and source-paired acceptance remain open.

### Revision 313 — Render inline tool diffs and completion status (implementation plan) — 2026-11-22

PAR-0045 is the next dependency-ready P0 chat/tool gap. The pinned source contract is `tui_gateway/contracts/events.py::ToolCompletePayload` (`result`, `summary`, `result_text`, optional `inline_diff`) and the Desktop tool view (`fallback.tsx` + `fallback-model/index.ts`): completion payloads retain diffs, file-edit diffs are reviewed inline, and explicit error results remain visibly distinct. Native currently preserves `inline_diff` in the transcript row, but `transcript_message` selects only one generic body field and can let `result_text`/`summary` mask the diff; transcript Markdown does not render diff rows, and completion status is always `complete` regardless of an explicit error envelope.

Implementation slice: retain summary/result as the ordinary tool body while separately rendering non-empty `inline_diff` (or compatible `diff`) in a bounded, accessible “Changes” disclosure, open by default. Render unified-diff file/hunk headers neutrally, added lines green, removed lines red, and context lines as monospace text; cap rendered input and row count. Add the diff to the Advanced tool payload trace. Derive an error status only from explicit structured failure fields (`success:false`, `ok:false`, known failure `status`, or a non-empty explicit error field); preserve explicit success precedence and never infer a diff or success from turn completion. Keep unknown completion as `complete`/unavailable, not a fabricated success.

Acceptance: rendered headless transcript tests prove a diff remains visible alongside a summary, added/removed lines receive accessible labels, diff-only rows render, explicit failure is shown as error, explicit success overrides stale error, and plain results still render normally. Reducer tests prove completion preserves diff/result/status fields by tool-call owner. Validate with focused tests, full locked suite, all-target check, rustfmt, diff check, both progress generators, continuity/state validators, and root plus archival package validators. Update PAR-0045 progress and evidence but leave live Gateway, packaged Windows, and formal source-paired acceptance pending.

### Revision 314 — Preserve background agent completion in its originating chat (implementation plan) — 2026-11-22

PAR-0059 is the next P0 agent-workflow slice. The pinned Gateway contract is `tui_gateway/contracts/events.py::SideAgentCompletePayload` (`task_id`, `text`) and event `background.complete`; pinned Desktop `gateway-event/status.ts` appends a persistent `role: system` transcript row to the originating session as `[bg <task_id>]\n<text>`, suppresses empty text, and falls back to plain text when the task ID is absent. Native currently does not dispatch this event, so users can lose the result of `/background` work. The source has no `cron.complete` event (`cron.changed` only asks clients to refresh), and its `subagent.complete` is a temporary live composer status row, not a persistent chat message.

Implementation slice: handle `background.complete` through the existing owner-routed event path for active and cached sessions; append a stable system row with task ID, completion text, and timestamp; reject empty text; make repeated task IDs idempotent; preserve session/profile routing and multi-window transcript invalidation; accept a completion that arrives after the foreground response was stopped. Match the pinned Desktop behavior when upstream omits task_id: render the result text without a synthetic task label; use the Gateway event identity when available for a stable local row ID. Do not infer completion from `cron.changed`, `message.complete`, or `subagent.complete`.

Acceptance: reducer tests cover the exact `[bg task_id]\ntext` row, empty suppression, duplicate task ID suppression, and no-ID fallback; transcript presentation test exposes the notice; event-handler tests prove wrong session/profile cannot mutate the active chat and a background cached owner is updated; late completion after Stop still lands. Validate focused tests, full locked suite, all-target check, formatting/diff, progress generators, task continuity/schema, and root plus archival package validators. Record PAR-0059 as partial: cron run history/toasts and persistent cron or subagent completion notices remain out of this source-backed slice; Gateway live, packaged Windows and formal source-paired acceptance remain open.


### Revision 315 — Validate background completion notices — 2026-11-22

PAR-0059 implementation completed for the pinned `background.complete` contract. The event now produces a persistent system transcript row for the originating active session or a uniquely matched cached owner. Session ID is required; explicit profile ownership routes cross-profile session ID collisions safely; absent profile is rejected when the runtime ID collides across cached profiles. Replayed task IDs are idempotent, whitespace-only text is ignored, text and IDs are bounded, no-task-ID output follows the pinned Desktop plain-text behavior, and a result is still appended after a Stop request. Other cached sessions receive local transcript invalidation.

Validation: PASS focused background-completion tests; PASS full locked suite (562 library + 15 protocol + 3 launcher); PASS all-target locked check, rustfmt/diff, both progress generators, 19 continuity tests, task state/schema validation, root package validator (81 pre-existing implementation receipts before EV-0098), and archival validator (491 pending). Progress is 101/499 broad and 67/176 chat/tool requirements with mapped evidence. PAR-0059 remains partial pending live Gateway, packaged Windows and formal source-paired acceptance. Cron completion history and persistent `subagent.complete` rows are not implemented because neither maps to the pinned Desktop persistent transcript behavior.

### Revision 317 — Verify destructive transcript rewind consent — 2026-11-22

PAR-0053 previously had implementation in the PAR-0051 edit workflow but lacked mapped evidence. The deep-cut dialog now has an interaction regression proving its Send action is disabled before consent, the accessible consent checkbox records the explicit decision, and the action becomes enabled only after the edited text changes. Existing tests continue to prove the confirmed `prompt.submit` carries deep-truncation consent, local history is retained until admission, the user's current composer draft/attachments remain intact, and a moved target is refused. This adds evidence for existing behavior and does not replace the implementation. PAR-0053 remains partial pending live Gateway, packaged Windows and formal source-paired acceptance.

PAR-0066 remains planned: pinned terminal selection-to-composer requires a real terminal surface; native currently renders a placeholder and the standalone terminal is deferred from the first-version scope. Do not emulate selection without an actual selected terminal source.

Validation: focused PAR-0053 headless interaction and stale-target regressions pass; full locked suite, all-target check, format/diff, progress/state validators, and root plus archival packages are to be recorded after completion.

### Revision 316 — Bind PAR-0059 evidence checkpoint — 2026-11-22T05:41:50Z

EV-0098 now binds the tested PAR-0059 implementation to code commit `812292c212627e7f4fabd3b857785de1715f704f`. The task is tested at state revision 668 / ledger revision 113. Progress remains partial: 101/499 broad and 67/176 chat/tool requirements have mapped evidence; the root validator passes with 82 implementation receipts and the archival validator reports 491 pending requirements. No live Gateway, packaged Windows, or formal pinned-source acceptance was claimed.

### Revision 318 — Validate explicit rewind consent — 2026-11-22T05:57:26Z

PAR-0053 now has a headless UI regression proving that a deep-rewind submit stays disabled before explicit confirmation and turns available only after the accessible consent checkbox is selected and the replacement prompt differs from the original. The capability map now records overall `partial`, UI `partial`, tests `verified`, and backend `unknown`; local test evidence does not claim the complete Gateway behavior. The focused test passed, as did full locked suite (562 library + 15 protocol + 3 launcher), all-target locked check, rustfmt/diff, 19 task-continuity tests, task state/schema validation, both progress generators and root plus archival package validators. PAR-0053 remains partial pending live Gateway, packaged Windows and formal source-paired acceptance. Progress is 102/499 broad and 68/176 chat/tool requirements with mapped evidence.

### Revision 319 — Follow live transcript growth without stealing history position — 2026-11-22

Pinned Desktop `useStickToBottom` starts at the newest transcript content, follows resizes while the reader remains at the bottom, releases follow when the reader scrolls up, and resumes after the reader returns to the bottom. Native transcript panes now use a stable profile/session-keyed egui scroll area with `stick_to_bottom(true)`, which provides those follow, preserve, and re-lock transitions. A headless egui regression exercises initial bottom positioning, streaming growth, a history reading offset, growth without a jump, and return-to-bottom re-locking. PAR-0054 remains partial pending physical Windows input, live Gateway streaming, and formal pinned-source acceptance.

Validation: focused PAR-0054 test passed; full locked suite passed (563 library + 15 protocol + 3 launcher); all-target locked check, rustfmt/diff, 19 continuity tests, task schema validation, both progress generators, root capability package (84 implementation receipts), and archival package validator (491 pending) passed. The canonical UCM checker has no PAR-0054 errors but exits 1 on 159 legacy package-wide errors and 11 reconciliation items; it warns that headless evidence is test-level while state remains partial for unverified runtime acceptance. PAR-0054 remains partial pending physical Windows input, live Gateway streaming, packaged app and formal pinned-source acceptance.

### Revision 320 — Preserve historical transcript read position per session — 2026-11-22

Pinned Desktop `thread-scroll.ts` stores transcript position as either bottom intent or a distance from the end, scoped to session/profile/connection. Native `SessionChatViewState` now stores the same bottom-or-offset shape under the existing owner key, updates it from egui scroll metrics, and reapplies the captured position when that session is rendered. Positions within eight points of the end retain bottom-follow behavior; historical positions remain distinct between same-ID sessions owned by different profiles. A focused headless regression covers session-key isolation, bottom tolerance, offset restore, and offset transformation when transcript extent changes.

This is a bounded in-process slice, not full Desktop scroll parity. Native does not yet persist this state across app restarts or explicitly reanchor a reader during history-page prepend, and this regression does not synthesize physical Windows input. Live Gateway streaming, packaged Windows behavior and formal pinned-source acceptance remain open.

### Revision 321 — Navigate loaded prompts from a chat timeline — 2026-11-22

Pinned Desktop derives real user-prompt timeline entries, skips empty prompts and background-process notices, keeps the rail local to its session viewport, and asks the transcript list to reveal the chosen message. Native now shows a collapsible, keyboard-accessible Prompt timeline over the active loaded transcript. The list is virtualized with egui `show_rows`, session/profile/connection-keyed, and each item exposes a prompt preview and accessible “Jump to prompt” name. Choosing an item marks the target and scrolls its transcript response into view. Navigation is local and does not submit a prompt. A rendered full-app regression covers selecting the prompt and the no-submit invariant.

PAR-0056 remains partial. Unlike the pinned Desktop history index, native does not yet list or fetch unloaded historical prompts around a selected row; the timeline contains only prompts in the loaded transcript. Active-marker tracking during manual scrolling, physical Windows and packaged behavior, live Gateway, and formal pinned-source acceptance remain open.

### Revision 322 — Index and navigate unloaded prompt history — 2026-11-22

Pinned Desktop reads a metadata-only prompt index in pages of 500 and uses an around-row display window for direct jumps. Native now reads the same profile-scoped `/api/sessions/{id}/timeline` metadata route, validates the returned session/profile/cursor and page bounds, keeps the index under the profile/connection/session owner key, and exposes accessible paginated markers in chat. Selecting a marker already in memory scrolls directly; selecting an older unloaded marker automatically loads transcript pages until its durable row appears, then scrolls without submitting. Automatic scans are limited to 64 pages and report when the selected row is deeper than that bound. A remote HTTP fixture verifies the exact encoded route and token header; decoder and rendered marker tests cover ownership, pagination and row selection.

PAR-0056 remains partial. Native uses a bounded older-page scan instead of the pinned `/messages/around` route, does not refresh or expire the metadata index yet, and does not track the active marker during manual scrolling. Authenticated live Gateway, packaged Windows, physical input and formal pinned-source acceptance remain unverified.

### Revision 323 — Jump to unloaded prompts with an owner-fenced history window — 2026-11-22

PAR-0056 now requests the pinned `/api/sessions/{id}/messages/around` endpoint with a bounded 120-message page when the selected prompt is not in the loaded transcript. Native validates session, profile, anchor row, ordering, returned count and pagination bounds. The response updates only the matching profile/connection/session cache; it replaces the displayed transcript only while that same owner remains active, then scrolls to the selected durable row. The prompt index has an accessible explicit refresh action. Existing transcript paging and loaded-prompt navigation remain available. Gateway route/decoder tests and app event tests pass; the app tests cover both matching active ownership and a late result from a stale connection. Automatic cache invalidation, active-marker tracking, authenticated live Gateway, packaged Windows, physical input and formal pinned-source acceptance remain open.

Validation: focused `prompt_history_window` Gateway tests (2) and app ownership tests (2) pass. Full locked suite and package validation are pending.


### Revision 324 — Refresh prompt history and track the active prompt — 2026-11-22

Successful prompt admission now invalidates cached prompt metadata for the matching session/profile, including its stored-session alias. The active index automatically requests a fresh first page and retains the existing marker rows until that response succeeds; the new first page replaces the prior entries so edits and transcript truncation do not leave obsolete markers. Refresh failures preserve the stale entries and expose the existing retry path.

The transcript captures user-message frame positions and applies the pinned Desktop viewport rule: choose the last prompt at or above viewport top plus eight points, fall back to the first prompt when no prompt is above, and choose the last prompt while following bottom. The active entry is marked Current in the loaded timeline and indexed history when it has a durable row ID. Existing search-selection and jump actions remain distinct.

Three headless regressions cover viewport selection, session/profile invalidation and refresh preservation/replacement. This detects admitted mutations through this client; time-based expiry and changes from another client remain open. Live authenticated Gateway, packaged Windows, physical scroll input and formal pinned-source acceptance remain unverified.


### Revision 325 — Reveal older prompt history through the shared timeline index — 2026-11-22

When the visible transcript is an around-row history window, “Show earlier messages” now resolves the previous durable user prompt from the same profile/connection/session-scoped metadata index used by the prompt timeline. If the loaded index has not reached the current window anchor, the app pages the index forward until it can name the predecessor or proves there is none, then requests the bounded `/messages/around` window for that predecessor. The existing latest request, session, profile and connection tuple still fences the response.

An older around-window is merged with the visible page only when the returned offset and message count touch the current window offset. When a long turn leaves a gap, the view switches to the separate older window and scrolls to its anchor rather than presenting a discontinuous transcript as continuous. The existing offset-based pagination remains available for tail transcripts. Headless regressions cover predecessor choice, index paging, gap replacement and boundary continuity.

PAR-0057 remains partial. Backend cancellation is not available through this REST bridge, the UI does not yet provide explicit cancellation/latest-request replacement for an in-flight reveal, and scroll-position preservation during a contiguous prepend has not been proven with physical input. Authenticated live Gateway, packaged Windows behavior and formal source-paired acceptance remain open.


### Revision 326 — Clear withdrawn approval and clarification requests — 2026-11-22

The pinned Gateway event handler consumes `request.cancel` by request ID and removes only the matching approval, clarification, or sensitive-prompt card. Native now performs the same ID-correlated removal for the approval and batch-clarification server requests it currently presents. If a cancellation includes a profile, native requires that it match the prompt owner; missing IDs, unknown IDs, and mismatched profiles leave prompts unchanged. The operation is idempotent, including when a response completion arrives after the card has been withdrawn.

One headless regression covers missing and unrelated IDs, removal of only the matching approval, profile mismatch protection, and clarification removal. PAR-0521 remains partial because native sensitive prompt handlers are not implemented, and live Gateway, packaged Windows, and formal source-paired acceptance remain unverified.


### Revision 327 — Preserve unknown Gateway response outcomes — 2026-11-22

Gateway approval, clarification, and clarification-lock RPC responses now classify transport loss, timeout, malformed/missing receipts, and invalid response payloads as unknown, while explicit JSON-RPC refusals remain definite failures. Unknown outcomes stay attached to the exact prompt, remain visible with an accessible “do not resend” status, and keep response actions disabled. A Gateway disconnect preserves pending response state as unknown instead of resetting it to an idle/retryable state. JSON-RPC server-response write failures are also retained as unknown until Hermes cancels or otherwise resolves the request. Existing queued prompt admission resolution remains unchanged.

Headless coverage verifies transport-uncertain versus definitive refusal classification, visible disabled controls for approval and batch clarification, and disconnect state preservation. PAR-0522 remains partial because uncertainty tracking is not yet consistent across every mutating Gateway operation; live Gateway, packaged Windows, and formal source-paired acceptance remain open.

### Revision 328 — Bind Gateway prompts to connection and profile owners — 2026-11-22

The pinned Desktop tags server→client requests with the source Gateway connection and canonical owner profile. Native now carries that identity through Gateway discovery events, approval/clarification prompt state, rendered controls, outgoing responses, completion receipts, and request cancellation. Prompt map keys include connection and profile so two Gateways can reuse the same request and prompt IDs without overwriting each other's cards. Responses from the wrong connection/profile are ignored, inactive-owner prompts are hidden and cannot be answered through the newly active Gateway, and session ownership checks only inspect views from the matching Gateway/profile.

Headless regressions prove connection IDs are stamped onto server request/response and approval-result events; duplicate request IDs can coexist across Gateways; a stale owner cannot create a prompt or answer through the new Gateway; and response/cancel events affect only the exact owner's prompt. PAR-0523 remains partial: this covers the approval, clarification, and cancellation prompt paths, while other mutating Gateway operations still need a full connection/profile audit. Live Gateway, packaged Windows, and formal pinned-source acceptance remain open.

### Revision 329 — Fence server-request answer receipts by profile — 2026-11-22

The pinned request owner is the exact (connectionId, profile) pair. Native RespondServerRequest commands and their answer receipts now carry the originating profile alongside the Gateway connection ID. The app clears or marks unknown only the approval/clarification prompt whose request ID, connection, and profile all match. When a receipt is tagged with a connection but lacks a profile, it cannot match profile-owned prompt state. Untagged legacy test events preserve their compatibility path.

Headless regressions cover exact profile matching, rejection of a tagged but unscoped receipt, and profile propagation through approval and clarification Gateway actor receipts. PAR-0524 remains partial: other mutating Gateway operations, authenticated live behavior, packaged Windows behavior and formal pinned-source acceptance are unverified.
### Revision 330 — Expose profile secret redaction — 2026-11-22

The native Settings Security tab reads and saves security.redact_secrets for one selected Hermes profile through /api/config. Missing values map to the pinned secure default (true); explicit false remains a valid user choice. Load and save receipts are request/profile checked, and local Gateway requests use the verified loopback ticket while remote requests use the saved auth. The UI does not override Hermes' log formatter with an unconditional client-side scrubber.

Headless tests cover config parsing/default, sparse profile patch payload, authenticated remote GET/PUT profile scoping, and navigation to the Security tab. The pinned pytest fixture could not start because  ruamel.yaml is not installed in the available Python environment. PAR-0525 remains partial pending live Gateway, packaged Windows, and formal pinned-source acceptance.

### Revision 331 — Bind PAR-0525 profile-redaction evidence — 2026-11-22

PAR-0525 implementation commit `9d7ffe786e35126c2f2335ce9720fada0d11a0a9` is now linked to EV-0111 for the `profile-redaction-preference` scenario. The UCM capability remains partial: native config and Settings tests pass, but pinned formatter execution, authenticated live Gateway, and packaged Windows acceptance are open. The package validator and task-state validator pass. The global UCM report retains 162 legacy errors and 11 unrelated reconciliation items; no EV-0111-specific finding was reported.

### Revision 332 — Distinguish policy refusal from network failure — 2026-11-22

The native transcript now reads the pinned structured error layer/code and renders distinct copy for provider policy refusal, content safety refusal, rejected sign-in, provider timeout, custom endpoint reachability, and dropped response streams. The rendered headless regression confirms refusal, timeout and auth messages are distinct and preserves the existing model-not-found/Continue behavior. PAR-0526 remains partial pending authenticated live Gateway events, packaged Windows interaction, and formal source-paired acceptance.

### Revision 333 — Bind PAR-0526 error distinction evidence — 2026-11-22

EV-0112 binds the rendered policy/auth/timeout regression to implementation commit `58aa11c445c8624b9128cdf148be7d2e9a8bf180`. The scoped UCM report shows the declared scenario passing with no EV-0112-specific schema or reconciliation findings. The capability remains partial because authenticated live Gateway events, endpoint/stream-specific interaction, packaged Windows behavior, and formal source-paired acceptance remain open. The map-wide checker still reports 162 legacy errors and 11 unrelated reconciliation items.

### Revision 334 — Reject malformed successful sidebar refreshes — 2026-11-22

Pinned Hermes guarantees `recents.sessions` for successful sidebar responses, including authoritative empty lists; a total failure omits `sessions` only while marking `failed` and supplying profile failure details. Native now rejects an empty/missing slice rather than interpreting `{}` or `{"recents":{}}` as an authoritative empty result. The error path retains cached sessions and surfaces the refresh error. Explicit empty results and explicit profile failures remain supported. Gateway decoder and app refresh headless regressions pass. Authenticated live Gateway and packaged Windows acceptance remain open.

### Revision 335 — Choose model and reasoning before the first prompt — 2026-11-22

New Chat now loads model options for its selected profile and exposes manual model/provider plus reasoning-effort choices before `session.create`. Manual selections are included only when their saved connection/profile owner matches the active new chat; “Use Hermes default” omits the model/provider override. The request uses the pinned `model`, `provider`, and `reasoning_effort` create fields and never writes the profile default. Headless egui selection, payload, default-preservation, and wrong-profile omission tests pass. Profile-global main-model settings, authenticated live Gateway and packaged Windows acceptance remain open.

### Revision 336 — Detect shifted prior-message history pages — 2026-11-22

The pinned `/api/sessions/{id}/messages` route exposes oldest-first offset pages without a transcript snapshot cursor. Native now overlaps each adjacent full edit-history page by one persisted row and verifies that the shared boundary is identical before it joins the pages. A changed or missing boundary returns an error; the existing app receipt handler treats that as unresolved and submits the edited text as an ordinary prompt without truncating session history. The 50,000 unique-row and 16 MB response bounds, profile/session checks, exact durable-user matching, and every existing edit/recovery/attachment path remain in place.

Validation: PASS stable two-page overlap and shifted-boundary fail-closed HTTP fixtures; full locked suite (598 library + 15 protocol + 3 launcher); all-target locked check, rustfmt, diff check, and 19/19 task-continuity tests. EV-0116 is bound to implementation commit `eb41edfa7a6af9439afb7d9143b61fedee6d5f13`. This is partial evidence only: the API cannot provide a point-in-time snapshot, so a mutation within the final page or after lookup remains possible; authenticated live Gateway, packaged Windows behavior, and formal pinned-source acceptance remain open.

### Revision 337 — Verify approval-card choices reach their Gateway request — 2026-11-22

The existing active-session approval card now has a headless regression at the app/Gateway-command boundary. The test proves the UI exposes only backend-permitted choices, an unsupported choice emits no response command, and permitted `once`/`deny` choices send the exact originating JSON-RPC request ID, profile, and choice. Existing actor and generation-scoped receipt tests cover same-socket response delivery and reject mismatched receipts. EV-0117 binds this partial evidence to implementation commit `54264d37983773fe080664f8d1ce2d6896944355`.

Validation: PASS focused approval interaction regression; full locked suite (599 library + 15 protocol + 3 launcher); all-target locked check, rustfmt, diff check, and 19/19 task-continuity tests. Authenticated live Gateway behavior, packaged Windows interaction, and formal pinned-source acceptance remain open.

### Revision 338 — Verify batch clarify answers reach the owning Gateway request — 2026-11-22

The pinned Gateway accepts a `clarify` server request containing one to five questions. Native renders an accessible profile-owned card; Confirm serializes every qid, preserves single/multi-select answers, and submits `clarify.lock` calls in question order after each prior receipt. The last successful lock settles the upstream request with its answers; Skip responds to that exact request with an empty result. Added app-to-Gateway-command regressions for ordered locks and Skip, complementing the existing actor socket and `clarify.lock` wire/receipt fixtures. EV-0118 is bound to implementation/test commit `bc8afd447f0972f5b83e25e92634808445447ca2`.

Validation: PASS both focused clarify regressions; full locked suite (601 library + 15 protocol + 3 launcher); all-target locked check, rustfmt, diff check, and 19/19 task-continuity tests. Capability remains partial pending authenticated live Gateway behavior, packaged Windows interaction, and formal pinned-source acceptance.


### Revision 339 — Route and answer secure Gateway sudo requests — 2026-11-22

The idle Gateway actor now forwards `sudo` server requests to the active session UI instead of declining them as unsupported. The app renders a masked password field, displays the requested command, binds the prompt to its originating connection/profile/request, sends `{value: password}` or `{value: ""}` for refusal, and blocks retries after an unknown write outcome. egui undo snapshots are cleared each frame; the UI does not persist or log the secret, though the response value is transiently present in memory during JSON-RPC serialization and delivery. Cancellation requires the exact owner tuple, including when IDs are reused.

Validation: PASS focused sudo app/actor regressions; full locked suite (606 library + 15 protocol + 3 launcher); all-target cargo check, rustfmt and diff checks. EV-0119 binds partial headless evidence to implementation commit `d0d6942b033ebea0fc301d91522bdecddf5ae42d`. Authenticated live Gateway behavior, packaged Windows interaction and formal pinned-source acceptance remain open.

### Revision 340 — Secure vault unlock and server-request capability

The native Gateway now advertises `server_requests: true` for local and remote attachments while preserving the `desktop_local` boundary. The idle actor forwards pinned `vault.unlock_prompt` requests to a profile-, connection-, and session-owned card. Its master-password field is masked, uses `Zeroizing<String>`, clears egui undo state, and answers the original request with `{value: password}` or `{value: ""}` to keep the vault locked. Cancellation and receipts require the exact owner; disconnect clears the local value, uncertain sends prohibit retry, and a fresh same-ID open-request replay restores a blank prompt. Unsupported request methods continue to receive method-not-found. EV-0120 and EV-0121 record partial headless evidence.

Validation: PASS full locked headless suite (613 library + 15 protocol + 3 launcher), all-target cargo check, rustfmt/diff, and 19 task-continuity tests. Live authenticated Gateway behavior, packaged Windows interaction, and formal pinned-source acceptance remain open; a normal JSON-RPC value is transiently allocated while the secret is sent.


### Revision 341 — Restore Gateway transport and replay missed session events — 2026-11-22

`GatewayDiscovery` now reattaches after transient initial or established-socket failures. Retry timing follows the pinned 300 ms exponential full-jitter schedule with a 15 second cap; a retry streak resets only after five seconds of stable open. HTTP 401/403 and saved-credential mode failures stop retry and surface an actionable connection error. Shutdown closes the command channel and interrupts backoff. A reconnect must preserve the established profile and instance owner; identity changes stop and require a user-selected reconnect.

Before resuming the actor, native requests `session.events.since` for bounded in-memory per-profile/session/replay-epoch cursors, validates the returned owner, epoch and sequence, and delivers missed read-side events through the same connection event path. It never replays `prompt.submit`; queued commands from the failed socket are discarded and their pending mutations remain unknown. The UI then refreshes the session list and resumes open transcripts. Replay is limited to 512 cursors, a 10 second total budget and 2 seconds per RPC; a missing/expired replay window falls back to authoritative transcript resume. EV-0122 and EV-0123 are partial headless evidence.

Validation: full locked suite passes 617 library + 15 protocol + 3 launcher tests; all-target check, rustfmt/diff and task continuity 19/19 pass. Live authenticated Gateway, endpoint migration for the auxiliary HTTP workers, packaged Windows, and formal pinned-source acceptance remain open.


### Revision 342 — Resume saved sessions with their exact profile — 2026-11-22

Native `session.resume` includes the requested stored session ID and profile, rejects a response naming a different runtime/stored session, preserves the profile in the restored transcript, and fences the result to the active Gateway/profile/request owner. Headless coverage includes normal profile routing, refusal recovery during an in-flight turn, stale owner rejection, and opening a saved sidebar session without submitting a prompt. EV-0124 records this partial evidence.

Validation: the full locked suite on source commit `1412ed8` passed 617 library + 15 protocol + 3 launcher tests; all-target check, rustfmt and 19 continuity tests passed. Authenticated live Gateway, packaged Windows cold-start resume, and formal pinned-source acceptance remain open.


### Revision 343 — Recover stale runtime during attachment upload — 2026-11-22

PAR-0062 now carries the stored session ID through each composer file/image upload. A definitive `session not found` refusal triggers one `session.resume` for that exact stored ID and profile; native validates the returned stored owner and runtime ID, publishes the runtime rebind before retrying, and reuses the bytes read before the first attempt. Missing/mismatched identity fails closed, resume failure preserves the original upload refusal, and timeouts or unrelated refusals do not retry. The actor emits the receipt under the recovered runtime ID so the owning composer accepts the chip.

EV-0125 is bound to source commit `3b50cc35a63eac09f08d768b8dcd8f4afc276f76`. Validation passes: 622 library + 15 protocol + 3 launcher tests, all-target locked check, rustfmt/diff, and 19/19 task continuity checks. PAR-0062 remains partial; clipboard image paste, pathless drops, thumbnails, authenticated live Gateway outcomes, packaged Windows behavior and formal pinned-source acceptance remain open.


### Revision 344 — Paste clipboard images into the focused composer — 2026-11-22

The native eframe clipboard integration emits `PasteImage` only when there is no usable clipboard text. Hermes Native now consumes that event only when the message composer owns focus, stages a verified PNG under app data, enforces 16-megapixel and 16-MiB limits, and passes the staged file into the existing owner-scoped upload and stale-runtime recovery path. Successful upload and user removal clean only app-owned staging files. Pinned DoofusDock layout state is unchanged.

Source commit `53e8c62bb729b8a33ddbb9f35ef13a855c9a8547` is on `main`; EV-0126 records partial headless evidence. Full locked validation passes: 626 library + 15 automation protocol + 3 launcher tests; all-target check, rustfmt, diff check, package validator (565 behaviors and 110 implementation receipts) and task continuity (19/19) pass. A first full-suite run exposed an existing Gateway test's race with its expected WebSocket-close event; the assertion was narrowed to reject only a runtime rebind or duplicate prompt retry, and the serial full suite passed. Actual Windows clipboard, live Gateway, pathless drops, thumbnails and source-paired acceptance remain open.

### Revision 345 — Stage pathless dropped files in the composer — 2026-11-23

PAR-0062 now accepts eframe dropped-file payloads that have no absolute local path when the drop lands on the message composer. Files are bounded at Hermes' 16 MiB upload limit, assigned a sanitized basename, optionally given an inferred recognized image extension, written to a per-operation app-owned staging directory through a create-new temporary file, verified by byte-for-byte readback, and atomically renamed. The staged path then uses the existing session/profile-owned attachment flow; successful upload or explicit removal cleans only that owned file/directory. Absolute-path drops retain the existing path policy.

Source commit `4392b6ff0267065718ee5006eb76f4f3cfaef4f9`; EV-0127 records partial headless evidence. Full locked suite passes 629 library + 15 automation protocol + 3 launcher tests; all-target check, format/diff, task continuity 19/19, pinned package validator (565 behaviors and 111 implementation receipts), and debug build pass. Actual Windows drop delivery, authenticated live Gateway outcomes, packaged behavior and formal source-paired acceptance remain open.

### Revision 346 — Expose the profile reasoning visibility setting — 2026-11-23

PAR-0046 now exposes the pinned Hermes `display.show_reasoning` preference under Settings → Chat · Behavior. The control reads the active profile with the CLI-specific key taking precedence over the global value, defaults off when unset, and saves both keys through the selected profile's authenticated Gateway API. A local edit stays a draft until a matching request, profile, connection, and saved-value receipt returns; connection changes clear the previous confirmation. The transcript renderer continues to keep reasoning separate from answer text and honors the loaded setting.

Source commit `aef5dbd9a07456ca8361f886356d63c31d150619`. Validation passes: 635 library + 15 automation protocol + 3 launcher tests, including 21 reasoning-focused regressions; all-target locked check, formatting, and diff check pass. EV-0128 records headless implementation evidence. PAR-0046 remains partial pending authenticated live Gateway reasoning/config persistence, packaged Windows interaction, and pinned-source acceptance.

### Revision 348 — Open model picker from failed-turn recovery — 2026-11-23

PAR-0064 now routes `model_not_found`, `provider_policy_blocked`, and `free_tier_at_capacity` failures to the existing accessible chat model picker. The recovery card opens the same session-scoped catalog used by the composer, preserving the current draft and attachments; it does not create a second picker or retry the failed prompt. Headless regressions verify the action selection, accessible recovery control, and actual catalog opening.

Validation: full locked automation-feature suite passes 638 library + 15 automation protocol + 3 launcher tests; all-target locked check, rustfmt, and diff check pass. Live Gateway, complete error taxonomy, account/provider setup navigation, context compression, scheduled retry, and packaged Windows acceptance remain open.

### Revision 347 — Add code-specific failed-turn recovery — 2026-11-23

PAR-0064 now presents pinned-code-specific recovery for content-policy refusals and read-only/ownership, context-overflow, oversized-payload, workspace, and launch-credential failures. A policy refusal opens the unique failed prompt in the non-truncating edit path; read-only or capacity failures can start a blank Hermes session. `SESSION_OWNER_UNCONFIRMED` warns that a prompt may already be queued and disables retry regardless of the backend's retryable flag. Existing same-submission-ID retry behavior is retained for retryable failures. Model/account/provider navigation, session compression, scheduled retry, the full source error taxonomy, live Gateway failure variants, and packaged Windows acceptance remain open. EV-0131 through EV-0133 record partial headless evidence for all three declared PAR-0064 scenarios.

Validation: full locked automation-feature suite passes 637 library + 15 automation protocol + 3 launcher tests; all-target locked check, rustfmt, and diff check pass. PAR-0064 remains partial while remaining recovery actions and runtime acceptance are outstanding.
### Revision 349 — Add provider settings recovery — 2026-11-23

PAR-0064 now matches the pinned provider-policy action order. When the failed turn identifies a supported provider, its card opens only the known provider settings URL (OpenRouter privacy settings or Nous portal), then offers model choice as the fallback. Unknown or arbitrary provider strings never become URLs; they receive model choice only. A headless UI regression verifies the exact OpenRouter navigation command and the deny-by-default mapping.

Validation: full locked automation-feature suite passes 638 library + 15 automation protocol + 3 launcher tests; all-target locked check, rustfmt, and diff check pass. Package validation passes after EV-0134 was corrected to use the full implementation SHA. Provider setup navigation, compression, scheduled retry, remaining error codes, live Gateway, and packaged Windows acceptance remain open.

### Revision 350 — Add safe failed-turn context compression — 2026-11-23

PAR-0064 now offers `Compress context` for pinned `context_overflow` errors while retaining `Start new session` as a fallback. A separate authenticated Gateway worker resumes the exact session, obtains fresh revision/execution-generation ownership, and sends `session.mutate` with the pinned `compress` operation. Committed and no-op receipts refresh the current transcript; background-pending receipts wait for the `compacted` status event before refresh. The failed turn remains visible while authoritative history is merged. Preview results do not claim completion. Disconnect or timeout after mutation marks the outcome unknown and blocks unsafe retries.

Source implementation commit: `eb1af5f35bbfa498d9e055819d6a9bd74aeedbdf`. Validation: full locked automation-feature suite passes 644 library + 15 protocol + 3 launcher tests; all-target locked check, rustfmt/diff, task continuity 19/19, package validation (565 behaviors, 565 UI inventory, 15 source receipts, 120 implementation receipts), targeted UCM validation, and current Windows desktop build pass. Live Gateway behavior, durable unknown-outcome recovery across restart, and packaged Windows/source-paired acceptance remain open; PAR-0064 stays partial.

### Revision 351 — Record capability-map validator limits — 2026-11-23

The targeted UCM report recognizes all four PAR-0064 scenarios, including `context-overflow-compress-and-unknown-write-guard`, and reports no EV-0136-specific errors. The global validator still exits nonzero with 160 pre-existing map errors across legacy evidence kinds/outcomes, scenario references, and unreferenced receipts; therefore the map is not reported as globally valid. Package validation separately passes, including EV-0136 and its full source SHA.

### Revision 352 — Add owner-fenced scheduled rate-limit retry — 2026-11-23

PAR-0064 now supports a user-armed one-shot retry for known `rate_limit` and `upstream_rate_limit` failures with a valid future reset time. The UI shows a countdown and Cancel, reuses the original submission identity/payload, and fences dispatch to the exact active session/profile/Gateway connection and unchanged tail failure/draft state. Connection or route changes cancel the timer; the schedule is ephemeral across restarts. EV-0137 records four UI regressions.

Source implementation commit: `2a6fb5341fad5d035f0622bd26a8a520bed3bcce`. Validation: full locked suite passes 648 library + 15 automation protocol + 3 launcher tests; all-target locked check, `cargo build -p hermes-native --locked`, rustfmt, and diff check pass. Live Gateway, packaged Windows, and formal pinned-source acceptance remain open. Account/billing setup, usage-window retry actions, and the complete pinned error taxonomy remain gaps; PAR-0064 stays partial.

### Revision 353 — Validate scheduled retry evidence — 2026-11-23

The locked suite passes 648 library, 15 automation-protocol, and 3 launcher tests; all-target `cargo check`, desktop `cargo build`, rustfmt, diff check, 19 task-continuity tests, progress generators, package validation (121 implementation receipts), and persisted task-state validation pass. The targeted UCM report shows all five declared PAR-0064 scenarios, including scheduled rate-limit retry, covered and no EV-0137-specific errors. The UCM checker still exits 1 on 160 pre-existing legacy evidence/scenario errors outside EV-0137; the map is not globally valid. Live Gateway, packaged Windows and formal source-paired acceptance remain open.

### Revision 354 — Add receipt-gated usage-window model recovery — 2026-11-23

PAR-0064 now parses the pinned usage-window suggestion, offers the first suggested model, and retries the original failed turn only after Hermes confirms the exact session model/provider was applied. Confirmation-required model changes retain the retry intent until the user confirms. Deferred/refused/mismatched receipts do not retry; generic retry remains disabled for usage-window errors. Valid future resets may use the existing bounded scheduled retry, and a recognized Nous usage-window card can open the Nous portal. When Hermes explicitly returns `usage_limit.credits.action=use_credits`, an accessible opt-in action calls profile-scoped `billing.keep_going_on_credits` with `{ enabled: true }`; only `{ ok: true }` retries the exact failed prompt. Refusal, stale-owner results, or disconnect never retry. The broader billing settings surface, remaining error codes, live Gateway behavior, packaged Windows and source-paired acceptance remain open.

Implementation commit: `f6ceadd2f6f9a8e650893b951682206677b17efa`; EV-0138 records the headless behavior. Validation: 649 library + 15 automation-protocol + 3 launcher tests pass; all-target locked check, Windows debug build, rustfmt and diff check pass. Live Gateway, packaged Windows and formal source-paired acceptance remain open; PAR-0064 stays partial.


### PAR-0064 credits recovery addendum (2026-11-23T17:05:02Z)

The pinned use_credits choice now has an accessible opt-in. It sends billing.keep_going_on_credits { enabled: true } with the selected profile. The native app accepts only a matching request/session/profile/Gateway-connection receipt with { ok: true }, then retries the exact previous submission once. Refusals, stale receipts, disconnects, occupied composers, and non-eligible error payloads do not retry. Focused and full-suite tests pass. PAR-0064 remains partial while remaining error-code actions, billing settings, live Gateway, packaged Windows, and source-paired acceptance are open.

### PAR-0064 structured billing error fallback (2026-11-23)

The pinned `billing` code now routes to the Nous billing portal only when the provider is explicitly Nous or absent (the Hermes default). An arbitrary provider never becomes a navigation URL and falls back to model choice. Focused tests and the full locked suite pass. The native app still lacks the pinned provider/session billing-block descriptor, same-provider validation, in-app Billing settings, and its retry action; this is a safe fallback, not full billing parity. EV-0140 records the partial implementation. Live Gateway, packaged Windows and source-paired acceptance remain open.

### Revision 355 — Recover agent initialization failures through the chat model picker — 2026-11-23

Pinned `agent_init_failed` now receives a visible, user-oriented failure card and a secondary action that opens the model picker for the current chat. This matches the pinned `open_model_settings` behavior when a chat surface exists. The normal Retry action remains controlled by the server's `retryable` flag, including nonretryable failures. Rendered egui coverage verifies the current-chat picker action and the mapping regression verifies the nonretryable boundary. Provider API-key replacement and OAuth reauthentication remain unavailable because Hermes Native has no provider-credential editor/secret mutation contract; they are not simulated through Gateway-token settings. EV-0141 records partial evidence. The full locked suite (654 library + 15 protocol + 3 launcher), all-target check, Windows debug build, formatting/diff, fixed-source package validation (125 receipts), task-continuity tests (19/19), and persisted task validation pass. PAR-0064 remains partial; live Gateway, packaged Windows and formal source-paired acceptance remain open.

### Revision 356 — Recover oversized prompts and TLS certificate failures — 2026-11-23

Pinned `payload_too_large` now offers context compression followed by Start new session, matching Hermes' error-action table and using the existing session/profile-fenced compression mutation. The explanation now identifies the request and attachment size limit. Pinned `ssl_cert_verification` now exposes a TLS setup-guide action that opens only the source-defined constant URL; no error text is used to construct the destination. Headless rendered UI regressions verify the compression command's exact runtime/stored session and profile owner, the fallback action, and the exact TLS navigation URL. PAR-0064 remains partial; live Gateway and physical TLS setup behavior, packaged Windows and formal source-paired acceptance remain open.

### Revision 357 — Route format and upstream blocks to chat model selection — 2026-11-23

Pinned `format_error` now explains the unsupported response format and offers the active chat model picker plus Start new session. Pinned `upstream_blocked` now routes to that same chat picker, matching the source `switch_provider` handler when the chat surface exists. The UI does not mutate the profile default. Rendered headless coverage verifies format-error actions and picker routing; the recovery matrix verifies both source code mappings. PAR-0064 remains partial; native free-tier sign-in, provider credential repair, live Gateway, packaged Windows and formal source-paired acceptance remain open.

### Revision 358 — Recover Hermes Free-tier errors — 2026-11-23

The pinned free_tier_* error family now renders code-specific recovery copy, preferring Hermes' structured message, and opens the current chat's model picker as the native fallback. A same-submission Retry remains visible only when the server marks that exact failure retryable; the native UI does not imitate Hermes Free sign-in. Rendered headless UI coverage checks the model picker and non-retryable boundary, and the mapping test covers all seven pinned free-tier codes.

Validation: full locked suite passes 658 library + 15 automation protocol + 3 launcher tests; all-target locked check, Windows debug build, rustfmt and diff check pass. EV-0145 records partial headless evidence; publication to origin/main remains pending. PAR-0064 remains partial; free-tier OAuth, live Gateway, packaged Windows and formal source-paired acceptance remain open.

### Revision 359 — Review session listing and saved-session workflows — 2026-11-23

PAR-0069 and PAR-0070 were marked not implemented in the pinned capability map even though Hermes Native already lists recent and archived sessions, creates new chats, and resumes saved sessions. The gap was stale review metadata rather than missing source behavior. These are now mapped as partial with evidence from profile-scoped Gateway and headless app tests. Archived paging and resume owner/request fencing are covered. Live Gateway, packaged Windows and formal source-paired acceptance remain pending, so neither requirement is marked done.

### Checkpoint — 2026-11-23 session lifecycle evidence

Existing native support for live/archive distinction, title and stable-ID search, pin/unpin, rename, archive/restore, confirmed delete, and paged export is now mapped as partial. Overall scope ledger reports 96/176 chat/tool requirements with evidence (1 implemented, 94 partial, 1 not implemented, 80 unknown); 0/176 are live-runtime verified or source-paired. Import and session fork/branch remain gaps. Next bounded work: validate owner-scoped `vault.code` and `vault.save_login` prompts against an authenticated Hermes Gateway and packaged Windows app, then address session import/fork. Do not count these prompt methods under PAR-0517, whose pinned capability is specifically vault unlock.

### Revision 360 — Add secure vault code and saved-login prompts — 2026-11-23

The native Gateway actor now routes `vault.code` and `vault.save_login` on the originating socket. Prompt cards are fenced to the exact session, profile, connection and request. Verification codes normalize whitespace/hyphens; saved-login identifiers are trimmed and the password is masked. Both methods send the pinned `ValueResult` string shape, support empty-value refusal, and clear ephemeral fields plus egui undo history on route/owner changes or uncertain writes. Unknown outcomes and same-ID replays cannot resend secret values. Headless tests cover request payloads, accessibility secrecy, ownership, cancellation, route clearing, and unknown outcomes. Validation: 664 library tests pass, all-target locked `cargo check` passes, rustfmt and diff checks pass. Authenticated live Gateway, packaged Windows and formal source-paired acceptance remain open; the vault code/login methods are not counted as the distinct PAR-0517 vault-unlock requirement.

### Revision 361 — Close vault prompt lifecycle review findings — 2026-11-23

The final delegated review caught and fixed two lifecycle issues: requests arriving for a stopping or interrupted session are declined with the pinned `session interrupted` error, and a duplicate active JSON-RPC ID is ignored so it cannot settle the original request early. Added focused coverage for both methods on stopped turns, a new turn after an interruption, duplicate IDs, and Save Login unknown-write secret clearing/no-retry. The scheduled-retry test now waits for the asynchronous Gateway command and derives its expected reset time through the production parser, eliminating a parallel-suite race. Full validation passes: 667 library, 15 protocol and 3 launcher tests; all-target locked `cargo check`; rustfmt, diff check, persisted task validation and the PyYAML-enabled source-package validator (565 target/UI/test rows, 15 source receipts, 141 implementation receipts). The scoped 96/176 agent requirements and local-only evidence remain unchanged; authenticated Gateway and packaged Windows checks are pending.


### Revision 362 — Handle Hermes secret server prompts — 2026-11-23

The pinned `secret` Gateway request now reaches the same-socket native prompt flow as `vault.code` and `vault.save_login`. It displays only `env_var` and `prompt`, ignores metadata, masks the ephemeral value, answers with the pinned `{value: string}` result shape, and offers an empty-value decline. The prompt is bound to its session/profile/connection/request, refuses stopped-session and duplicate-ID hazards, clears its draft and egui undo state on route or owner changes, and does not resend after an unknown write outcome. Headless UI, cancellation, no-replay, route-clearing, and same-socket actor tests cover the behavior. Full locked suite passes 670 library + 15 protocol + 3 launcher tests; all-target locked `cargo check`, rustfmt and diff checks pass. The broad and scoped capability counts are unchanged because this is additional local behavior outside the current 176-row ledger. Authenticated live Gateway, packaged Windows and formal source-paired acceptance remain open; JSON-RPC serialization still creates a transient ordinary JSON value copy.


### Revision 363 — Branch a stored session without changing its parent — 2026-11-23

The Sessions row menu now offers **Branch session** for a saved conversation. The native Gateway flow resumes only enough parent metadata to read its revision and execution generation, then sends the pinned `session.mutate` operation `branch` with an empty payload and a stable request ID. A confirmed receipt opens the new child while the original parent row and transcript remain unchanged. If the write reply is lost, **Retry branch** reuses the exact request ID, revision, and generation, including after reconnect, so the request cannot create a second child. Headless coverage checks the exact WebSocket request and receipt, cross-connection ownership, unknown-outcome retry, child opening, parent preservation, and accessible row action. The full locked suite passes 675 library + 15 protocol + 3 launcher tests; all-target locked check, rustfmt and diff checks pass. PAR-0081 remains partial: branching from a selected transcript position, authenticated live Gateway, packaged Windows, and formal source-paired acceptance remain open.

### Revision 364 — Record stored-session branch evidence — 2026-11-23

Committed branch implementation `0c39e1f0d8b437dcb69728cddea7591a3e3e160e` is now bound to EV-0158. PAR-0081 is mapped partial across the capability definition, crosswalk, UI inventory, full capability map, and generated implementation/chat-tool ledgers. Scoped mapping advances from 96/176 to 97/176 (1 implemented, 95 partial, 1 not implemented, 79 unknown); broad review advances to 131/499 (6 implemented, 124 partial, 1 not implemented, 368 unknown). No live Gateway or source-paired acceptance is claimed. Next feature: foreign session import under PAR-0082.

### PAR-0082 — Foreign session import — 2026-11-23

Implemented the pinned foreign list, preview and import RPC flow. The Sessions sidebar and command palette expose `/session-import`; browsing and previewing do not import, and the user explicitly selects Continue/Open. Paged results and previews are bounded and validated, opaque backend IDs stay opaque, and all async results are fenced by request, profile, connection and selection. Only the validated `session_id` from an import receipt opens in Hermes. Already-imported sessions use the idempotent import contract, failures can be retried, and disconnect clears pending state while explaining the unknown outcome and safe retry. Closing the route suppresses late navigation.

Validation: focused foreign-session suite passes 7/7; full locked suite passes 682 library + 15 automation protocol + 3 launcher tests; locked all-target check, rustfmt check and diff check pass. PAR-0082 remains partial pending authenticated live Gateway, packaged Windows and formal source-paired validation. The capability evidence map and generated ledgers are maintained separately; the feature work does not claim live verification.

At this checkpoint, the scoped ledger reports 103/176 requirements mapped (1 implemented, 101 partial, 1 not implemented, 73 unknown); the broad ledger reports 137/499 (6 implemented, 130 partial, 1 not implemented, 362 unknown). These are mapping counts rather than completion percentages, and 0/176 have live-runtime or source-paired verification. PAR-0082 remains included as partial in these counts; EV-0165 adds commit-bound import evidence without changing the mapped-row denominator.


### Revision 368 — Bind foreign session import evidence — 2026-11-23

Source commit `d2dc104585723b44632d1095590630b333f821e9` is now bound to EV-0165. PAR-0082 stays partial across the capability definition and generated ledgers; Claude Code/Codex list, bounded Markdown preview, explicit receipt-gated import, idempotent reopen, stale-response fencing, safe retry, and paged export have local headless evidence. Package validation reports 565 target/UI/test rows, 15 source receipts, and 149 implementation receipts. The UCM check confirms the new scenario and has no PAR-0082 errors; repository-wide findings remain 178 historical errors, 9 reconciliation items, and 236 warnings. Current coverage remains 103/176 scoped and 137/499 broad; 0/176 live-runtime and source-paired acceptance. Next: authenticated Gateway and packaged Windows verification.

### Revision 369 — Add session-scoped MCP setup operations — 2026-11-23

PAR-0518 is now mapped partial. The pinned `connection.request` event is parsed into bounded typed metadata and attached to its existing tool row by tool-call ID. Newer full `connection.update` snapshots are session/operation/sequence fenced. The accessible transcript card exposes target status, authorization links, pending approve/skip, masked setup inputs, and Continue; `connection.respond` sends through the matching session/profile/Gateway actor. Environment drafts use zeroizing strings and clear on send or settlement; unknown outcomes remain locked until a newer authoritative snapshot. Focused parser/reducer, RPC actor, transcript lifecycle, and rendered UI action tests pass. Pending connection-operation resume hydration, failed/expired target reissue, authenticated live Gateway and packaged Windows acceptance remain open, so PAR-0518 stays partial.

Validation: full locked automation-feature suite passes 695 library + 15 protocol + 3 launcher tests; locked workspace all-target check, rustfmt, diff check and persisted task validation pass. Generated ledgers now map 104/176 scoped requirements (1 implemented, 102 partial, 1 not implemented, 72 unknown) and 138/499 broad rows (6 implemented, 131 partial, 1 not implemented, 361 unknown). All 176 scoped rows still lack live-runtime and source-paired acceptance. No live Hermes Gateway or installed Hermes app was used.

Source commit `b12436a06fba22f1e2550d1bf27f6b3ab9c490bd` is bound to EV-0166. PAR-0518 remains partial: its declared scenario passes with no EV-0166-specific findings, but pending-operation resume hydration, failed/expired target reissue, authenticated live Gateway, packaged Windows and source-paired acceptance remain open. The package validator passes 565 target/UI/test rows, 15 source receipts, and 150 implementation receipts. The UCM checker still reports 178 repository-wide historical schema errors and 9 unrelated reconciliation items; these were already present before EV-0166.


### Revision 370 — Refresh DoofusDock dependency snapshot — 2026-11-24

Pinned Hermes and preserved rev1 dependency declarations and lockfiles to `robertheadley/doofusdock@f23ed02a99c7f8c57f83164d98feadb17cc4ed87`. Refreshed the three vendored crates from fetched source, retaining the Hermes-specific GroupRail restore projection in presentation. The pin remains fixed until explicitly requested. Historical runtime captures keep their original hashes.

Validation: locked workspace suite passes (696 library + 15 protocol + 3 launcher tests); `cargo check --locked --workspace --all-targets`, `cargo build --locked -p hermes-native`, and rev1 locked check pass. Package validator, rustfmt and diff checks pass. No live Gateway or installed app validation claimed.


### Revision 371 — Resume and retry session-scoped connection setup — 2026-11-24

PAR-0518 now reads `pending_connection` from `session.resume`, merges the pending operation into the matching existing tool row by tool-call ID, preserves a newer live sequence, and settles only the same operation that was open when resume began if the authoritative snapshot omits it. A retry sends one failed or expired connector/MCP target through `connectors.connect` with `reconnect: true`, scoped to the existing runtime session and profile. The receipt must identify the same still-open operation and show the target as initiated. Unknown outcomes remain locked until a newer authoritative event or resume snapshot. The UI does not route catalog plugin/skill rows through the connector retry RPC.

Validation: the full locked suite passes 699 library + 15 automation protocol + 3 launcher tests; workspace all-target check, rustfmt, package validation, and task-continuity tests pass. PAR-0518 remains partial pending connector-directory actions, authenticated live Gateway behavior, and packaged Windows/source-paired acceptance.


### Revision 372 — Align persistent progress reporting with agent-workflow scope — 2026-11-24

The `doofus_task.py progress` report now reads the explicit 176-row chat/tool feature ledger. It reports implemented, partial, absent, and unknown states, mapped evidence, live-runtime state, source-pair acceptance, task lifecycle, and ETA availability separately. Tested task counts are labeled as lifecycle counts and cannot be mistaken for feature completion. The historical task tree and task-state validation remain preserved.

Validation: continuity suite passes 19/19; JSON and plain-text progress outputs show the 176-row scope and partial states; persisted task state validates at revision 948. ETA remains unavailable because the plan has too few size-normalized throughput samples.


### Revision 373 — Validate exact saved-connection ownership on reattach — 2026-11-24

PAR-0510's active-sidebar reselect fixture now supplies the row's exact selected saved-connection ID as well as its profile. It asserts the resume cache is connection/profile/session scoped, preserves the active transcript and unsent draft, queues exactly one `session.resume` and no `prompt.submit`, and ignores a stale failure. The test is evidence for the selected connection path; it does not implement automatic switching to an inactive saved connection. EV-0173 records this partial headless result.

Validation: focused locked agent-automation test passes (1 library test; 712 filtered); `cargo fmt --all -- --check` and `git diff --check` pass. Live in-flight Gateway, production reconnect, packaged Windows and source-paired acceptance remain open.


### Revision 374 — Preview attached images in the native composer — 2026-11-24

PAR-0062 image attachments now render a 32×32 thumbnail in the composer through the existing bounded `FilePreviewStore` decode/cache path. The image node exposes an accessible name derived from the attachment filename. File attachments remain labeled filename chips. EV-0174 records the rendered composer UI and cached texture checks; this does not prove live upload behavior or packaged OS picker/drop behavior.

Validation: focused `cargo test --locked --workspace --features agent-automation thumbnail` passes 3 library tests (2 new, 712 filtered); `cargo check --locked --workspace --all-targets --features agent-automation`, rustfmt and diff checks pass. Live Gateway and installed Windows behavior remain open.


### Revision 375 — Add session working-directory changes — 2026-11-24

PAR-0084 now has an accessible active-chat working-directory dialog and profile/session/connection-fenced `session.cwd.set` transport. Known busy states block dispatch; Hermes remains authoritative, and a refusal preserves the draft. Local folder browsing is available only for loopback Hermes; remote sessions accept the remote host path as text. The view updates cwd and branch only from a bounded successful receipt for the original owner. Added actor wire-contract, malformed-result, busy-session and stale-owner regressions plus an offline chat capture fixture.

Validation: full locked suite passes 721 library + 15 automation protocol + 3 launcher tests; all-target locked check, rustfmt, diff and capability/progress validation pass. Screenshot `artifacts/agent-ui/session-working-directory-20261124.png` displays a synthetic offline chat and the opened directory dialog; no live Gateway request is sent. Authenticated live Gateway, packaged Windows folder selection, denied/offline behavior and formal pinned-source acceptance remain open.


### Revision 376 — Display owning session profile and Gateway — 2026-11-24

PAR-0085 adds a read-only row beneath the main toolbar for the active session profile, the exact active Gateway connection label, and connection identity state. The presentation is derived only from current session/Gateway state. It does not issue RPCs, change connection selection, or treat a retained discovery handle as proof of an in-progress connection. The profile is reported from the active session; Gateway/runtime profile disagreements render `Identity mismatch`; an attached Gateway before runtime negotiation renders `Negotiating`; a disconnected Gateway renders `Offline`.

The headless UI test checks the rendered row, the temporary synthetic fixture has no Gateway discovery/requests, and focused state tests cover connected, offline, negotiating and identity-mismatch projections. Full validation passes with 725 library, 15 automation protocol and 3 launcher tests, plus all-target `cargo check`, formatting and diff checks. Screenshot and AccessKit output are bound to the built executable and source commit. Authenticated Gateway, packaged Windows and formal source-paired acceptance remain open; EV-0177 therefore records partial evidence only.
### Revision 377 — Isolate concurrent profile session composers — 2026-11-24

PAR-0086 now has a side-by-side interaction test for two profiles using the same stored session ID. The test exposed a shared egui composer ID; widget identity now includes Gateway connection, stored session ID and profile. Typing into either composer updates only that owner's draft. A foreign-Gateway pane fails closed before loading its transcript and preserves the active chat. Headless evidence is partial: live prompt submission routing and packaged Windows acceptance remain open.

Validation: full locked suite passes 727 library + 15 automation protocol + 3 launcher tests; all-target locked check, rustfmt and diff checks pass. Source implementation is commit `c26f052`.

### Revision 378 — Recover unresolved-owner sessions as read-only history — 2026-11-24

PAR-0088 now attempts a stored transcript when live ownership is unresolved. The request is session-ID-only and owner/endpoint fenced; returned profile metadata is not treated as routing authority. The transcript is explicitly read-only: prompt submission and session mutation controls stay blocked until the user selects a matching live profile and an owner-fenced resume succeeds. Ordinary live-resume failures do not silently switch into historical fallback. Headless regressions cover fallback, mutation blocking, and the ordinary-error boundary; Gateway tests cover profile-roster and transcript transport, bounds, authentication and identity fences. EV-0179 binds this evidence to source commit `3c47928e9ddbf50d1dc1f2760749a3d9dc7d096c`. Limitation: transcript is first 120 messages only; no older-page UI. Authenticated live Gateway, packaged Windows behavior and formal pinned-source acceptance remain open; PAR-0088 stays partial.

### Revision 379 — Add cursor history pages and source chat typography — 2026-11-24

PAR-0090 adds pinned `session.transcript` reads with opaque cursor forwarding for unresolved-owner read-only history. The UI fences pages by request, session, endpoint and cursor, merges older rows by stable row ID, replaces on reset, hides paging on exhaustion, and offers explicit retry after an initial failure. Reads use a separate bounded worker lane so a pending transcript read does not block prompt dispatch. Known-owner pagination remains offset-based; EV-0180 and the progress overlay therefore keep PAR-0090 partial. Authenticated live Gateway, packaged Windows behavior and formal pinned-source acceptance remain open.

Transcript display now applies Hermes Desktop's default 110% chat text scale independently of app/window zoom. Base font choices remain source-aligned and preserve JetBrains Mono followed by Fira Code for monospace. The source's fixed 12px message gutter remains fixed while the 1.625em Markdown list inset scales with chat text; default turn, scaffold, tool-row and paragraph spacing follow the pinned CSS. Source-specific compact HUD spacing is not mapped to a native mode that does not exist.

Validation: `cargo test --workspace --locked --features agent-automation -- --test-threads=1` passes 752 library + 15 automation protocol + 3 launcher tests; `cargo fmt --all -- --check` and `git diff --check` pass. Headless transcript capture: `artifacts/agent-ui/typography-chat-scale-110-20261124.png`. Source code is commit `a1cb7841cf704dd86330c5c485271accfffe4588`. Live Gateway and packaged Windows behavior remain unverified.

### Revision 381 — Connect replay-gap detection to authoritative resume — 2026-11-24

PAR-0513 now converts only an explicit pinned `snapshot_required: true` replay response into `session.replay_gap`, scoped to the cursor's exact profile and runtime session. It removes that stale cursor, includes returned replay epoch/latest sequence metadata, and does not dispatch rows from the unusable replay window. The app's existing owner-fenced recovery requests one authoritative resume while preserving transcript and draft; no prompt is resubmitted. A loopback WebSocket regression proves transport behavior. EV-0181 records partial evidence; authenticated live Gateway, packaged Windows and formal source-paired acceptance remain open.

### Revision 382 — Match composer typeface to pinned Hermes — 2026-11-24

The main and message-edit composers now use the scaled proportional UI font, matching the pinned source. JetBrains Mono and Fira Code remain registered for monospace content. The chat body/tool/caption sizes, default 110% scale and transcript/list indents remain at their source-derived values.

Validation: focused `chat_scale_and_transcript_rhythm_match_pinned_desktop_defaults` passes; `cargo fmt --all -- --check` and `git diff --check` pass. A gateway-isolated 1440×900 session-pane screenshot was captured and visually reviewed at `artifacts/agent-ui/typography-source-fonts-20261124.png`.

### Revision 383 — Add panel-scoped inline skill suggestions — 2026-11-25

PAR-0067 now recognizes a slash token after whitespace at the caret, limits inline results to skills, replaces only the token, and preserves surrounding prose. Click and keyboard selection update the draft without submitting. The request and response are fenced by the stable panel-scoped composer ID in addition to existing request/session/profile/connection identity; an unfocused pane cannot overwrite the active completion query. Stale caret indices are clamped to the shortened draft.

Validation: focused slash suite passes 12 tests; full locked workspace suite passes 761 library + 15 automation protocol + 3 launcher tests; all-target locked check, `cargo fmt --all -- --check`, and `git diff --check` pass. EV-0182 records this implementation-level evidence and PAR-0067 remains partial. Limits: no authenticated live Gateway, full rendered two-pane focus-switch scenario, packaged Windows or formal pinned-source acceptance; directive chips, result caching and local session/skin commands remain open.

### Revision 385 — Verify inline skill focus handoff across rendered session panes

Extended the real two-pane egui_kittest scenario so focus can move from one session composer to another while inline suggestions are visible. The test proves panel-scoped owner transfer, clearing of the previous pane's suggestion, query ownership in the newly focused pane, and no prompt submission. EV-0183 records this pass. PAR-0067 remains partial: late Gateway responses after blur still lack a direct event test, and authenticated live Gateway, packaged Windows and pinned-source paired acceptance remain outstanding.

Validation: focused slash suite passes 12 tests; full locked workspace suite passes 761 library + 15 automation protocol + 3 launcher tests; all-target locked check, rustfmt and diff checks pass. Source commit: 5f0a07e4796593fb8b569d750281532018edc936.


### Revision 386 — workflow-first immediate release objective — 2026-11-25

The operator changed the immediate milestone from feature-ledger completeness to a usable primary AI coding agent, while explicitly preserving all existing work and the broader parity/architecture objectives. Acceptance is centered on one complete live coding workflow, with model/provider, session, streaming, tool, approval/clarification, file/result, restart, and packaged-app capabilities exercised as dependencies. The 24–72 hour window is an aggressive target only; measured ETA remains unavailable.

Baseline: native headless UI build passes; isolated Gateway attach passes; session creation and prompt admission pass after omitting the active endpoint identity from the wire-level `profile` field. The configured DeepSeek provider then returned a payment/credit error before tools ran. No live coding assignment has passed. See `DELIVERY_OBJECTIVE.md` and `COMPLETION_OVERVIEW.md`.


### Revision 387 — Wire the local PTY into the Terminal Dock pane — 2026-11-25

The Terminal Dock pane now provides an explicit local-shell start, editable working folder, command input, bounded VT output, resize, Ctrl+C, and Stop. Its label states that the process runs on this computer independently of the Hermes Gateway. Rendering the panel does not start a process. The Windows PTY reader handles ConPTY device-status and cursor-position queries, including escape sequences split across reads; the shell test now verifies output, resize, and clean exit.

Validation: full locked workspace suite passes 766 library + 15 automation-protocol + 3 launcher tests; all-target locked `cargo check`, `cargo fmt --all -- --check`, and `git diff --check` pass. Headless panel test proves no shell starts without an explicit action.

Limits: terminal commands are currently line-oriented; raw key-by-key input and full-screen interactive TUI behavior are not implemented. Live Hermes coding acceptance remains blocked by the configured provider credit error; packaged Windows and source-paired acceptance remain open.

### Revision 388 — Agent terminal streaming and DoofusDock ownership boundary (2026-11-25)

PAR-0066 now uses the real native terminal surface: terminal text is selectable and can be appended to the active chat draft without submitting. The Terminal Dock also shows a collapsed-by-default Hermes Agent output section, fed by `agent.terminal.output` and `terminal.close`; state is fenced by Gateway connection/profile/session and bounded across chunks, processes, and retained session owners. This is a read-only agent-process view beside the explicitly started local shell.

DoofusDock is the reusable Rust UI framework, analogous to using egui: canonical workspace layout and docking/windowing live in DoofusDock, while Hermes owns agent-specific panes and workflow semantics. The pinned core, presentation, and egui renderer crates are already consumed by Hermes. Process-list snapshot hydration, live Gateway acceptance, packaged Windows behavior, and formal source-paired acceptance remain open.

Validation: `cargo test --workspace --locked --features agent-automation -- --test-threads=1` passes 797 library, 15 automation-protocol, and 3 launcher tests; the focused terminal suite passes 13/13. Earlier checks without `agent-automation` fail because existing test modules use the optional `egui_kittest` dependency; the focused and full test commands were rerun with the required feature.

### Revision 389 — Review-before-save MCP setup import — 2026-11-26

Connectors can parse bounded MCP server JSON, Claude/Hermes setup commands, HTTP(S) URLs, and Cursor install links into a masked review list. Loading an entry fills the existing editable form; saving remains explicit. Bearer authorization is routed to the dedicated secret field. Transport-incompatible and unknown fields are rejected instead of being silently dropped. Parser JSON and UI transfer buffers use zeroizing ownership where supported.

Validation: 12 focused MCP importer tests pass; full locked agent-automation suite passes (817 library + 16 automation protocol + 3 launcher tests); all-target cargo check, rustfmt check, and git diff check pass. EV-0185 records the headless evidence. PAR-0263 remains partial: live secret persistence, OAuth, server startup, environment passthrough editing, packaged Windows interaction, live Gateway, and source-paired acceptance remain open.

## Working revision 391 — expose session/Gateway identity diagnostics (2026-11-27)

PAR-0215 automation snapshots now report the active session profile, Gateway endpoint profile, negotiated runtime profile, connection ID, connected state, and the existing identity-match verdict. The snapshot omits endpoint URLs, authentication tokens, and credential material. This makes profile-identity mismatches distinguishable in headless runs and screenshot sidecars instead of leaving the agent with only a generic Identity mismatch banner. A focused test verifies each operand, mismatch status, exact allowed field set, and absence of endpoint data. This adds diagnosis only: the prior selected-model captures still lack a confirmed mutation receipt and close/reopen readback, so existing-session model switching remains unverified.

Validation: focused identity snapshot test passes; full locked Hermes Native suite passes 820 library + 17 automation + 3 app tests; cargo fmt and git diff --check pass. Live Gateway retest awaits confirmation of the new credential's secure source.


### Revision 392 — Profile-scoped MCP server credentials and uncertain-write recovery (2026-11-27T21:34Z)

PAR-0263 remains partial. The Connectors server row now opens an accessible, masked credential editor and saves through the pinned `mcp.servers.set_api_key` RPC. The Gateway scopes the write to the active profile and returns only the server summary plus the environment-variable name. API key errors are redacted. The app fences receipts by request, server, profile, connection, instance, and authority epoch. A missing, invalid, or transport-unknown receipt is marked unknown; the cached inventory is invalidated, and the credential action stays unavailable until a successful refresh restores the row. The ephemeral UI draft and queued Gateway command are zeroizing, and the draft is no longer cloneable.

Validation: rendered UI test enters a synthetic key through the accessible controls and verifies the profile-scoped request and redacted success receipt; an app regression verifies cache invalidation, accessible inventory refresh, and credential-row restoration only after the successful inventory response; Gateway WebSocket tests cover pinned RPC shape and secret/error redaction. The full locked agent-automation suite passes 824 library, 17 automation-protocol, and 3 launcher tests; `cargo build --locked -p hermes-native --features agent-automation`, rustfmt, diff checks, and the Doofus task validator pass. The dedicated OpenRouter key was checked with a read-only `/api/v1/models` request (HTTP 200; 477 catalog rows including DeepSeek Flash models); no prompt/completion call was made. This validates key/provider reachability, not the native app's provider setup.

Remaining: add-form environment passthrough editing, authenticated live Hermes profile secret persistence, actual MCP process startup/restart behavior, packaged Windows acceptance, and source-paired acceptance. The API secret is transiently serialized for the JSON-RPC WebSocket request; the Rust transport/library buffers are not proven to be memory-zeroized.


## Working revision 393 — live MCP stdio credential and tool discovery (2026-11-27)

PAR-0263 now has a successful live backend check against a newly created disposable Gateway profile. Through an authenticated Gateway connection, the test added a local stdio MCP server, stored a synthetic credential with `mcp.servers.set_api_key`, read it back from that profile's `.env`, confirmed `config.yaml` contains only the `${ENV}` reference, probed `probe_ping`, reloaded MCP, and observed the connected server and `mcp__codex_par0263_live__probe_ping` in the live tool inventory. A profile-scoped stop ended the test Gateway and its fixture process; the installed Hermes process/profile was not targeted. The isolated test profile and sanitized receipt are preserved under the system temp directory and `apps/hermes-native/artifacts/agent-ui/mcp-live-profile-acceptance-20261127.json`.

The MCP SDK `mcp==2.3.0` was installed only into the disposable profile's Python dependency directory. The real OpenRouter/DeepSeek key was removed from the test Gateway environment; this MCP check used only a synthetic local secret and made no model call. The first read-back attempt used the caller shell's profile; a subsequent explicit `HERMES_HOME` read confirmed persistence. The gateway identity was profile-fenced, although its observed loopback sockets were 62882/62883 while the profile requested `API_SERVER_PORT=18642`; the port-selection discrepancy is recorded for follow-up.

PAR-0263 remains partial: the add form still lacks environment passthrough rows. Live OAuth, UI-driven credential entry, prompt-driven MCP tool invocation, packaged Windows behavior, cold restart/recovery and source-paired acceptance remain open. Next: implement safe environment rows, then verify the native UI flow end to end and invoke a harmless MCP tool through a real agent turn using the dedicated OpenRouter key.


## Working revision 394 — MCP environment passthrough editing (2026-11-27)

PAR-0263's stdio Add form now exposes editable name-only environment passthrough rows alongside explicit `KEY=VALUE` environment assignments. Each nonempty row must use a valid environment variable name; duplicate passthrough names fail validation. The payload maps `NAME` to `${NAME}` after explicit values, preserving the pinned source's precedence. MCP imports recognize only the exact self-reference `${NAME}` as passthrough; other references such as `${SHARED_TOKEN}` remain explicit values. The passthrough rows are visible regardless of the secret-value reveal toggle because they contain names only. The Add/Remove controls and inputs have stable accessible names; the pre-existing explicit environment values remain in a zeroizing masked draft.

Validation: full locked Hermes Native suite passed 825 library + 17 automation + 3 launcher tests; focused MCP Add tests passed 4/4 and import round-trip passed 1/1; `cargo fmt --check` and all-target `cargo check` passed. One pre-existing dead-code warning remains in `gateway_runtime.rs`. The live disposable Gateway profile already verified synthetic credential persistence, stdio probing, `reload.mcp`, connected status and `tools.list` exposure. PAR-0263 remains partial: native UI-driven live save, model-driven MCP invocation, OAuth, cold restart/recovery, packaged Windows behavior and source-paired acceptance are open.

Next: use the dedicated OpenRouter key in a disposable profile to invoke the harmless local MCP tool through a Hermes agent turn, then verify the native UI save path and continue recovery/package acceptance.


## Working revision 395 — native agent invokes a live MCP tool (2026-11-27)

A fresh headless Hermes Native chat selected `deepseek/deepseek-v4.1-flash-1017` through OpenRouter, submitted a prompt through the native composer, invoked `mcp__codex_par0263_live__probe_ping` exactly once, displayed the real `MCP_PROBE_OK` tool result, and completed without approval or clarification. Before the turn, an authenticated Gateway check showed the synthetic server connected and `tools.list` exposed the matching tool.

The first native prompt attempt correctly reported that the tool was absent. The isolated Gateway had been started without its temporary `python-deps` directory on `PYTHONPATH`, so MCP SDK support was unavailable and the server remained configured but disconnected. Restarting only the disposable profile with that directory in `PYTHONPATH`, then running the profile-bound MCP reload, made the server connected and the tool available. The successful native turn then confirmed the full model-to-tool-to-result loop. No installed Hermes profile or installed Gateway was touched.

PAR-0263 remains partial. The one-turn proof does not establish general provider reliability, native UI credential entry, OAuth, cold restart/recovery, packaged Windows behavior, or source-paired acceptance. The dedicated OpenRouter key came from the existing local Hermes `.env`, was passed to the temporary process environment, and its value was not recorded in repository evidence.

Next: stop and remove the disposable test profile after recording this evidence; then verify credential entry from the native Connectors UI and continue OAuth, recovery, package, and source-paired checks.


## Working revision 396 — MCP live test profile cleanup (2026-11-27)

The isolated MCP agent-turn validation completed and its temporary test state has been removed. The profile-scoped Gateway process (PID 868) was stopped and verified absent; installed Hermes Gateway PID 2864 remained running. The exact disposable directory `C:\Users\orphe\AppData\Local\Temp\HermesNative-Delivery-Test-20261127-160416` was resolved and verified as a direct child of system TEMP before deletion, then confirmed absent. The synthetic MCP server fixture was not running at cleanup. The sanitized receipt `apps/hermes-native/artifacts/agent-ui/mcp-agent-turn-20261127.json` records the model-to-tool-to-result proof and cleanup state without provider or fixture secret values.

PAR-0263 remains partial. Open acceptance includes native UI credential entry, OAuth, cold restart/recovery, packaged Windows behavior, source-paired review, and proving credential buffer zeroization. The one-turn test used OpenRouter DeepSeek Flash and a harmless synthetic tool; it is not general provider or connector acceptance.

## Working revision 397 — Verify native UI MCP credential entry (2026-11-28)

The native UI credential-entry gap for PAR-0263 is now verified against the isolated live Hermes Gateway. The headless runner navigated to the MCP server management view, opened the per-server masked PasswordInput, focused and filled it with a synthetic test value, then completed the profile-scoped save. Hermes confirmed only the environment-variable name; the value was not echoed or written to repository evidence. Evidence: apps/hermes-native/artifacts/agent-ui/mcp-native-ui-credential-20261128.json.

PAR-0263 remains partial. This run did not exercise adding a new server through the UI, start/reload the MCP process, use the dedicated OpenRouter key, or send a DeepSeek Flash request. OAuth, cold restart/recovery, native Windows window, packaged behavior, credential-buffer zeroization, and source-paired acceptance remain open. The test used the pinned Hermes CLI by explicitly putting its test venv on PATH; the installed Hermes profile was not touched.

Next: configure the dedicated OpenRouter key through the isolated profile's credential flow, verify a model-to-tool round-trip, then continue the remaining recovery, packaging, and source-pair acceptance.


## Working revision 398 — repeat live coding assignment with DeepSeek Flash (2026-11-28)

A second isolated provider-backed coding assignment passed through the headless Hermes Native UI using OpenRouter `deepseek/deepseek-v4.1-flash-1017`. The app attached to a disposable Gateway profile, created a project session, streamed a nine-message turn with Hermes file and terminal tools, changed only `calc.py` through the instructed patch operation, left `test_calc.py` unchanged, and showed a final summary. The fixture's `python -m unittest -q` run passed all four positive, negative, mixed-sign, and zero cases. The transcript ended with no pending submission, uncertainty, approval, or clarification. The paired before/after UI captures and sanitized result are preserved under `apps/hermes-native/artifacts/agent-ui/` and `artifacts/agent-ui/`.

The run used an isolated temporary profile and project; the installed Hermes profile and app were not the target. The credential value is not included in the result artifact or documentation. This is one additional successful run, not proof of broad provider reliability, cold restart/resume, Skills/plugins coverage, packaged Windows behavior, or full feature completion.

Validation: `cargo build --locked -p hermes-native --bins --features agent-automation` passed; the live acceptance reported `coding_assignment_passed`; the fixture unit suite passed 4/4; transcript and changed-file readback showed only `calc.py`; screenshots were visually inspected.

Next: diagnose the duplicate same-ID sidebar rows observed after resume; then verify a cold Gateway restart, continue live Skill/plugin/MCP workflows, and package/cold-launch acceptance.


## Working revision 399 — app-process session resume and duplicate-row follow-up (2026-11-28)

A fresh Hermes Native automation process reconnected to the same isolated Gateway, opened the stored coding session, and restored its complete nine-message transcript without replaying a prompt. The selected runtime session ID matched the prior run, with submission pending/uncertain false and no approval or clarification pending. The Gateway process remained running, so this is an app-process restart check, not a cold Gateway restart.

Immediately after the resume, the active app reported two session rows with the same title and session ID; one accessible name included `profile default` while the other omitted the profile. The duplicate was visible in the after-resume capture. On a subsequent fresh app process, the list returned to one row before resuming. The precise cause and whether the duplicate can affect other profiles remain unresolved, so recovery acceptance is partial. Sanitized readback: `artifacts/agent-ui/live-coding-resume-result-2026-11-28T01-42Z.json`; screenshot: `apps/hermes-native/artifacts/agent-ui/live-coding-resume-after-2026-11-28T01-42Z.png`.

Validation: restarted the Hermes Native child process three times without submitting a prompt; each reconnect reached the isolated Gateway; the resume returned the same runtime session and nine-message transcript. A read-only fresh-process check showed one sidebar row before resume; the resume capture recorded duplicate row labels.

Next: trace the session-list merge/update path to explain the same-ID duplicate and add a focused regression if the behavior is incorrect. Then restart the isolated Gateway and verify resume again without prompt replay.


## Working revision 400 — live Skills inventory loading gap (2026-11-28)

A headless Hermes Native process connected to the isolated Gateway and navigated through Capabilities → Skills. The Skills controls were accessible, but the content remained at “Loading capabilities…” after 20 seconds. The same isolated Hermes profile's CLI returned 38 enabled built-in skills, so data exists on the Hermes side; native UI inventory loading is not yet verified. No prompt or state-changing skill action was issued. The 01:55 UI capture shows the loading panel; a later screenshot call returned a black image and is explicitly excluded as visual evidence. Evidence: `apps/hermes-native/artifacts/agent-ui/live-skills-hub-2026-11-28T01-55Z.png` and sanitized `apps/hermes-native/artifacts/agent-ui/live-skills-hub-result-2026-11-28T01-58Z.json`.

This is a live integration gap, not a missing-data conclusion. The current evidence does not yet isolate whether the native ticketed HTTP request, Gateway response, or UI event ownership is responsible.

Validation: connected state confirmed before navigation; `hermes skills list` against the same disposable profile listed 38 built-ins; the app's loading label persisted through the bounded 20-second poll; no prompt was submitted.

Next: trace `load_capabilities_http`/native ticket issuance and the correlated `CapabilitiesLoaded` event for the current profile and connection, expose sanitized pending/error diagnostics if needed, then verify the installed list renders and one harmless skill can be selected and invoked.


## Working revision 401 — identify protected Skills API listener (2026-11-28)

A read-only unauthenticated `GET /api/skills` to the isolated Gateway's loopback listener returned HTTP 401, while the adjacent listener did not answer that HTTP route. This established the protected API socket but did not prove which port Hermes Native resolved or whether the app minted its one-use ticket.

Validation: isolated Gateway state and listening sockets were read; only loopback port numbers and HTTP status codes were recorded. No credential or request body was sent.

Next: expose redacted capability loading state, resolve the app's API origin, and verify the ticketed inventory read in the live UI.

## Working revision 402 — live Skills and Toolsets inventory read (2026-11-28)

The rebuilt Hermes Native binary connected to the isolated profile and rendered Capabilities → Skills. Its diagnostics reported a loopback API origin, no pending/error state, `installed_skills_loaded=true`, 38 installed Skills, and `toolsets_loaded=true`; an unauthenticated request to the resolved API port returned the expected 401. The screenshot shows the populated inventory at 1440×900 and was visually checked. Screenshot and protocol sidecar: `apps/hermes-native/artifacts/agent-ui/live-skills-loaded-2026-11-28T21-07-34-832Z.png` and `.json`.

The dedicated OpenRouter key was found in the local Hermes `.env` and passed only through the environment of the disposable Gateway process. No model request was made: the fresh-session model selection remained loading, and an exact accessible-name click did not resolve to its currently rendered button. Skill selection/invocation, the OpenRouter model turn, duplicate same-ID session rows, packaged behavior, and source-paired acceptance remain open.

Validation: `cargo test -p hermes-native --features agent-automation automation_state_exposes_capability_load_diagnostics_without_remote_origin_secrets` passed 1/1; `cargo build -p hermes-native --features agent-automation --bin hermes-automation` passed; connected live UI reported 38 Skills and loaded Toolsets; screenshot PNG/hash/sidecar were produced by the atomic artifact capture and visually reviewed.

Next: fix/verify fresh-session model-option loading with the isolated key, invoke one harmless Skill through chat, then diagnose the duplicate session rows and continue connector/plugin, cold restart, and package acceptance.


## Working revision 403 — dedicated OpenRouter key available, fresh model options unresolved (2026-11-28)

A nonempty `OPENROUTER_API_KEY` entry was detected in the local Hermes `.env` without reading its value into output or artifacts. The old isolated Gateway was stopped with the profile-scoped Hermes command; the replacement Gateway (PID 32380) inherited the key only through process environment. Hermes Native reconnected and the Skills inventory again loaded 38 Skills. No provider request was made.

A fresh new-session view remained in `new_chat_model_selection.status=loading` after a 12-second wait. Opening the picker showed only “Use Hermes default” and “Add custom model…”, without a selected provider/model. The existing session list also exposes the same stored session under `default` and `local` profile labels; later UI setup produced two default rows, so selecting a unique test session was not safe. No prompt was submitted.

Validation: isolated Gateway status was running with no active work; the headless app connected; the model picker remained unresolved. A launch attempt missing the pinned Hermes CLI path failed closed before a provider request; the corrected process launch succeeded. The user key value remains outside the repository.

Next: inspect the profile-scoped `/api/model/options` request/response and UI pending correlation; resolve the duplicate profile/session row merge and test session identity before submitting a minimal no-tool DeepSeek Flash prompt.

## Working revision 404 — live model and Skill calls verified; session identity issue remains (2026-11-28)

The dedicated OpenRouter key is available from the user-local Hermes environment and was passed only through the environment of the disposable Hermes Gateway process. The fresh-session model-options request loaded two providers; the UI selected `openrouter` / `deepseek/deepseek-v4.1-flash-1017`. A no-tool prompt returned exact `OPENROUTER_OK` through Hermes Native, with a settled transcript and no pending or uncertain submission.

A separate text-only chat explicitly requested the `humanizer` Skill. Hermes loaded the Skill output through the agent workflow (Gateway recorded two model API calls), and the assistant returned a rewrite. The first attempt failed before provider initialization because that Gateway had auto-started without inheriting the environment key; after verifying the terminal failure and zero active work, the disposable Gateway was restarted with the key in its process environment, then the Skill request succeeded. No credential value was read into output or written to artifacts. The successful model and Skill captures are `apps/hermes-native/artifacts/agent-ui/live-openrouter-key-verified-2026-11-28T22-47-48-489Z.png` and `apps/hermes-native/artifacts/agent-ui/live-humanizer-skill-result-2026-11-28T23-20-57-780Z.png`.

The same session is still rendered twice under `profile default` and an unscoped/local label. Opening the default-scoped row shows `Identity mismatch` because the session alias (`default`) is compared directly to the Gateway home path; determine whether the UI should map profile aliases to Gateway home identities or the session merge is duplicating distinct owners. The first wide UI-tree read also exceeded the protocol's 256 KiB cap; compact state reads and direct stable row locators succeeded without replaying a pending request.

Validation: focused diagnostics regression passed 1/1; `cargo build -p hermes-native --features agent-automation --bin hermes-automation` passed. The live headless model turn returned the exact expected text; the live Skill turn settled with four transcript messages, no pending or uncertain state, and a visible Skill result.

Next: trace duplicate session provenance and profile/home identity mapping; make agent-control state reads and UI-tree limits robust on larger session lists; then complete a real tool-backed coding assignment, approval/recovery, MCP/plugin workflows, cold Gateway restart, and packaged acceptance.

## Working revision 405 — canonicalize local default session ownership (2026-11-29)

The live/stored session merge now maps Hermes' logical `default` profile alias to the canonical endpoint home identity only when the endpoint identity is a local absolute home path. This makes same-session rows from both scopes deduplicate and keeps resume ownership checks aligned. The regression asserts that the live row wins, the duplicate local default row collapses, and a named sibling profile remains separate. Missing profile identities continue to inherit the attached endpoint identity; remote and non-home identities are unchanged.

Validation: `cargo test -p hermes-native --features agent-automation attached_` passed 7 tests; `git diff --check` passed. The existing `RuntimeDescription::supports` dead-code warning remains. Live UI confirmation and source-paired acceptance are still pending.

Next: reproduce the prior duplicate-row session against a disposable live local Gateway and confirm only one row opens without an identity mismatch; then continue tool-backed coding, approval/recovery, OAuth, connector/plugin, cold restart, packaged Windows, and pinned-source acceptance.

## Working revision 406 — canonicalize session sidebar refresh ownership (2026-11-29)

Live Gateway inspection of the updated headless binary still showed the same titles twice: once under logical profile `default` and once as an unscoped local-home row. The first fix covered the WebSocket live/stored merge but not the later REST sidebar refresh, which merges `default` rows against cached rows keyed by the absolute local home path. Canonicalize the `default` alias at both session HTTP loading and sidebar refresh replacement for local absolute-home endpoints. Preserve cached rows when the default profile explicitly failed, and keep named sibling profiles distinct.

Validation: `cargo test -p hermes-native --features agent-automation default_alias` passed 2/2, covering the attached WebSocket merge and the REST sidebar refresh replacement; `git diff --check` passed. A post-fix live UI run is still required; the workspace formatter check remains non-clean from unrelated pre-existing differences.

Next: rebuild the automation executable and reconnect to the same disposable local profile; compare the visible session rows for duplicate owner IDs and identity mismatches. Then continue the remaining live coding, approval/recovery, OAuth, plugins/MCP, cold restart, packaged Windows, and pinned-source acceptance.

## Working revision 407 — verify local session ownership in the live UI (2026-11-29)

The rebuilt headless automation executable reattached to the same disposable profile after the REST refresh fix. The UI exposed 9 session row labels for 9 distinct session IDs, with no duplicate groups and no identity-mismatch labels. Opening a prior no-tool session produced `Session open · 2 messages`; `gateway_identity.status` was `Connected`, the session and endpoint both resolved to local-home identities, `matches=true`, and pending/uncertain work remained clear. The isolated Gateway was then stopped using its scoped profile; its state reports stopped with zero active agents. The installed Hermes Gateway remained running and was not targeted.

Validation: `cargo test -p hermes-native --features agent-automation default_alias` passed 2/2; `cargo build --locked -p hermes-native --bins --features agent-automation` passed; the live headless UI connected, listed and opened the session successfully; `git diff --check` passed. Full feature parity, authenticated approval/recovery, and packaged/source-paired acceptance remain open.

Next: complete a live tool-backed coding assignment using the pinned source profile, then validate tool approval/clarification and recovery, provider OAuth, plugin/MCP lifecycle, cold restart, packaged Windows, and pinned-source acceptance.

### Working revision 411 — refresh to DoofusDock main 679778e (2026-11-29)

A fresh fetch showed DoofusDock main advanced from 4d9e215 to 679778e1e05b6f05786f91129bf8e05d5720db74. Refreshed Hermes root/app/rev1 pins and lockfiles; added upstream A2UI core and UCM catalog source/tests; kept Hermes GroupRail and group-minimize extensions. Mirrored the upstream theme and application-package test fixtures needed by repository-root-relative contract tests. Capture sidecar metadata now gets the DoofusDock SHA from the active Hermes Cargo pin rather than a hardcoded historical commit.

Validation: active and rev1 all-target cargo checks passed; Hermes workspace passed 849/849 serial tests; full DoofusDock core all-target suite passed; UCM passed 9/9; A2UI contract passed 5/5; core group-minimize passed 4/4; presentation GroupRail projection passed 1/1. The existing gateway_runtime.rs dead-code warning remains.

Next: publish only the intended refreshed source/docs to main, then build the portable package from that committed source and verify its manifest/notices/hashes plus headless UI. Live provider-backed workflows against 679778e, recovery/approval/OAuth/plugin/MCP breadth, cold visible launch and source-paired acceptance remain open.

### Working revision 412 — continuous DoofusDock integration audit and gate (2026-11-29)

Fetched upstream DoofusDock main and confirmed the available and consumed revision both equal `4fa1f747fa35a09a7a47718b227e41816161b9ef`. Root/native/rev1 Cargo pins, vendor source metadata, and all four vendored package trees are consistent. The only source overlays are Hermes GroupRail and group-minimize work; these are explicitly preserved and three-way merged by the sync preparer.

Added `tools/doofusdock_sync.py`, a deterministic status/capability report, and six unit tests. It compares source changes across interface, UCM/capability, URNE/Debug Bridge, persistence/migration, and presentation categories. The scheduled/manual GitHub workflow prepares updates only in an isolated checkout, fails closed on unclassified edits/conflicts, refreshes lockfiles, runs Clippy and Hermes/framework tests, then opens a PR only after passing checks. No candidate is activated in the running app. The generated crosswalk currently reports eight capabilities not yet wired into Hermes runtime and four partial; all twelve framework source mappings exist at the pin.

Validation: six sync audit/prepare tests passed; Hermes locked serial workspace suite passed 849/849; locked active and rev1 checks passed; Clippy exited 0 with existing warnings. `cargo fmt --all -- --check` still reports formatting changes in the current uncommitted `app.rs` and `gateway.rs`; no mass format was applied. GitHub workflow execution, scheduled artifact/PR creation, package acceptance, and A2UI conversation runtime remain unverified/open.

Next: execute the workflow through GitHub after publishing, fix any runner or permission issues, then build the first A2UI conversation vertical slice with streamed message ownership, validated surface state, session restoration, permissioned event dispatch, and dock detachment.

### Working revision 413 — lockfile audit and final validation (2026-11-29)

Extended the integration report to inspect the root, preserved rev1, and every standalone vendor Cargo.lock. Root and rev1 contain only the 4fa1f747 upstream revision; standalone path-only vendor locks are explicitly reported as having no DoofusDock Git source entry. Changed upstream Rust files now surface added/removed public declarations for review. Added a stale-lock regression test and made CI reject a manifest/lock mismatch.

The previously reported rustfmt issue was corrected in the active app/gateway files. `cargo fmt --all -- --check`, `git diff --check`, locked Clippy, and the integration workflow YAML parse now pass. The sync unit suite passes 7/7. Hermes workspace tests remain 849/849 from the current 4fa pin. The GitHub schedule/dispatch, runner permission and actual PR creation are still unverified; the A2UI conversation runtime remains deferred.

Next: publish the scoped pin refresh and integration tooling, observe the first GitHub workflow run, and proceed with the assistant-message A2UI vertical slice.

### Working revision 414 — reconcile private upstream workflow setup (2026-11-29)

The first manual GitHub Actions run (46250084654) failed before audit or tests because the DoofusDock upstream repository is private and the Hermes workflow token cannot read it. Updated the workflow to check for the dedicated read-only `DOOFUSDOCK_READ_KEY` secret before checkout and documented how to configure it. GitHub confirms the secret-scanning alerts pasted by the operator were already resolved as false positives; the flagged event rows contain evidence paths, not credentials.

The attempted repo-scoped deploy-key/Actions-secret setup was rejected by automatic approval review and produced no external changes. The workflow follow-up is locally validated; scheduled integration remains unavailable until the secret is configured.

Validation: Doofus task state validates at revision 1298; publish operation reconciled from `main`/`origin/main` at `c9d7607b2dec709da47261fc2072b46a3b08cc87`; YAML parse, sync tests, Hermes 849-test suite, locked checks, Clippy and formatting passed in revision 413. Current GitHub run failed at checkout, so its audit/test/PR stages are explicitly unverified.

Next: publish the explicit-secret workflow fix to main, then implement the assistant-message A2UI stream path with conversation-owned surface state. Keep event rendering data-only until connected to Hermes authorization.

### Working revision 415 — first conversational A2UI rendering slice (2026-11-29)

Added assistant transcript support for complete `a2ui` and `a2ui-jsonl` fenced JSONL blocks. Hermes bounds the stream to 256 KiB, validates it through the pinned DoofusDock A2UI catalog and surface adapter, preserves the source block in transcript history, hides the protocol lines from prose, and renders validated surfaces inline. Parsed adapters are cached by profile/session identity and transcript row, then rebuilt from persisted transcript content after reload. Incomplete blocks remain visible until complete. Rendered widgets are explicitly disabled; generated data and events do not execute Hermes capabilities.

Validation: `cargo test --locked -p hermes-native --lib --features agent-automation transcript_a2ui_tests` passed 4/4; `cargo fmt --all -- --check` passed. The initial test command omitted the required `agent-automation` feature and failed to compile the feature-gated harness; rerunning with the feature passed.

Current gap: incremental partial-block parsing, app-render headless screenshot coverage, interactive data patches, permissioned function routing, compiled theme inheritance, Dock detachment, URNE diagnostics, and application promotion remain open. Authenticated GitHub API now reports DoofusDock main at `dfc52feffb1648062cc5a5cbcdcfddc3a577374e`, ahead of consumed pin `4fa1f747`; refresh must run in an isolated integration checkout because the framework worktree is operator-owned and dirty.

Next: refresh from the verified upstream revision in an isolated checkout, run locked contracts and Hermes tests, then continue A2UI rendering/permission/restoration and native live acceptance.


### Working revision 416 — integrate captured DoofusDock 905f source (2026-11-29)

Refreshed the isolated Hermes candidate from the exact DoofusDock main commit `905f9a64b5c909753e9c4798a2fe6831bbe6fa84`. The source advanced while it was being cloned; the final API/checkout check confirmed 905f, and this work does not chase later commits. Updated root/native/rev1 Cargo pins and locks, vendored core/UCM/presentation/egui sources, generated the deterministic capability/source crosswalk, and kept Hermes GroupRail overlays declared. Copied the pinned presentation test assets into the app-root location expected by upstream `include_str!` contracts and recorded the Hermes Snapshot test-fixture extension. Added an LF rule for compiled application JSON so the manifest digests remain stable on Windows checkouts.

Validation: the four vendored package `--all-targets --locked` suites pass; `cargo test --workspace --all-targets --features agent-automation --locked` passes 853 tests (833 library, 17 automation, 3 launcher); locked all-target workspace check, preserved rev1 check, rustfmt, sync audit, and 7 sync helper tests pass. The sync report shows all 3 Cargo pins and all lockfiles match 905f, no undeclared vendor mismatches, and no newer revision in the captured source checkout. Fresh-checkout `core.autocrlf=true` validation remains required before promotion.

External integration limitation: the GitHub workflow has not been verified because the private DoofusDock checkout is blocked until repository secret `DOOFUSDOCK_READ_KEY` is configured through GitHub. No credential or access-policy change was made. The existing packaged Hermes app is untouched and has not been rebuilt for 905f.

Next: verify application JSON line endings and A2UI contracts in a clean Windows checkout with default autocrlf, promote the validated candidate to main, record its upstream receipt, then continue the A2UI interaction/permission and agent-workflow acceptance slices.


### Working revision 417 — verify clean Windows checkout and publish 905f (2026-11-29)

The isolated DoofusDock `905f9a64b5c909753e9c4798a2fe6831bbe6fa84` integration passed its final clean-checkout gate and was fast-forwarded to `main`. Published commits: `b72dcbc` (framework integration) and `e6fff05` (Hermes compatibility receipt). A fresh Windows checkout with `core.autocrlf=true` kept compiled application JSON at LF and passed the focused A2UI contract (6/6) plus ecosystem manifest/consumer contracts (2/2). The exact 905f framework manifest was generated from the pinned Rust exporter and contains 89 capabilities.

Validation at the tested implementation commit: all vendored DoofusDock package all-target suites passed; Hermes workspace passed 853 tests; active and preserved rev1 locked checks, rustfmt, strict sync audit, and sync helper tests 7/7 passed. The final receipt records consumer commit `b72dcbc`, framework 905f, and the lock refresh. Fast-forward push plus a fresh fetch verified `main` and `origin/main` at `e6fff05be651858cbcc380b44c44e098b674786f`.

External limitation: GitHub Actions could not check out the private upstream because `DOOFUSDOCK_READ_KEY` is still not configured; schedule/dispatch execution remains unverified. The installed Hermes package was not rebuilt.

Next: continue the A2UI vertical slice with incremental stream parsing and persisted interaction state, then permission-checked capability routing and live agent workflow acceptance. Keep A2UI controls disabled until the authorization path is implemented and verified.

### Working revision 418 — incremental A2UI transcript streaming (2026-11-29)

The assistant transcript now feeds validated complete A2UI JSONL events to the pinned DoofusDock adapter before the fenced block closes. Only newline-terminated lines are eligible while a response is streaming; an unterminated JSON fragment is held back, and the raw open block remains visible for inspection. The inline surface indicates streaming state and controls remain disabled. A bounded adapter rebuilds from the transcript stream on updates, while saved transcript content remains the restoration source.

Validation: `cargo test --locked -p hermes-native --lib --features agent-automation transcript_a2ui_tests` passes 7/7; `cargo test --workspace --all-targets --features agent-automation --locked` passes 856 tests (836 library, 17 automation, 3 launcher); rustfmt passes. The first compile found a nested-reference type mismatch after switching to `split('\n')`; the first assertion run also caught the existing canonicalization of open `a2ui-jsonl` fences to `a2ui`, and a follow-up caught trailing-newline preservation. These cases were corrected and the final focused and workspace suites passed.

Remaining A2UI gaps: durable post-interaction snapshots, catalog/theme compilation, authorized action dispatch, Dock detachment, URNE diagnostics, accessibility/reduced-motion acceptance and application promotion. Continue the primary Hermes workflow acceptance in parallel with these supplemental surfaces; do not enable generated controls before permission checks are wired.


### Working revision 419 — portable build and bounded live-gate failure (2026-11-29)

Built a new source-qualified Windows x64 portable folder from published Hermes commit `8a686365cb7c50d5a46aca6430773daeb1999e8b`; verified all four payload lengths and SHA-256 values. Headless packaged-helper evidence opens Settings and exits cleanly with Gateway disabled. The capture is distinct from the new-session screen and is recorded at `artifacts/agent-ui/portable-settings-8a686365cb7c.png`.

A package-backed live coding attempt failed before provider processing because the available value was rejected by OpenRouter with HTTP 401. No assistant transcript or file mutation occurred; the isolated Gateway was stopped. The acceptance runner now recognizes generic Hermes turn failures and stops at its bounded deadline when the backend reports no pending work. Focused tests for the runner pass; this does not replace package-backed live coding, cold launch, or session recovery acceptance.

DoofusDock audit and integration are complete for captured upstream `main` `197d1ffdcc18b8667aafbf64718fdc1b94276253`; live `git ls-remote` confirms it remains current. Hermes root/native/rev1 pins, lockfiles, and vendored core/presentation/render-egui/UCM sources match, and `doofusdock_sync.py --fail-on-update` passes. Candidate commits `ca9fbc6`, `73ff2c2`, and `a7f5339` contain the refresh, clean-worktree PDFium staging fix, and package UI evidence. A 197d1ff portable package built from candidate commit `73ff2c2`; its manifest hashes passed and headless interaction opened a distinct Settings view. Runner regression self-check passes 10 cases. Live package coding remains blocked by OpenRouter HTTP 401 before model processing; do not treat that attempt as a model success. Next: publish these commits to origin/main, then continue cold-launch/resume and the remaining provider/approval/Skills/plugins acceptance. The GitHub scheduled integration still needs the documented read-only `DOOFUSDOCK_READ_KEY` secret.


### Working revision 420 — accessible approval and clarification acceptance (2026-11-29)

Strengthened the approval and batch-clarification tests to click the real accessible egui controls instead of invoking registered UI actions directly. The approval test verifies that an unsupported `always` choice is rejected, then clicks the visible allow-once control and confirms only `{"choice":"once"}` reaches the owning `work` profile on the originating Gateway request. The clarification test clicks the accessible confirm-and-continue control and verifies ordered `clarify.lock` calls, profile ownership, and the final receipt. Updated release notes to remove a stale duplicate-session blocker: a disposable local-profile run recorded 9 labels for 9 distinct IDs and a matching local-home Gateway identity.

Validation: `cargo test --locked -p hermes-native --lib --features agent-automation approval_card_sends_only_supported_choices_to_its_gateway_request` passed; `cargo test --locked -p hermes-native --lib --features agent-automation batch_clarify_answer_action_locks_profile_owned_answers_in_question_order` passed. The first approval click timed out because the egui harness had not run a frame after pointer input; adding `run()` exposed a mutability compile error, which was corrected. Final focused tests pass. These are isolated fixture tests, not authenticated live Gateway acceptance.

Next: exercise approval and clarification through a disposable live Gateway without involving the already-running user Gateway; continue cold restart/resume and remaining agent workflow gates.

### Working revision 421 — cold Gateway restart and completed-session resume (2026-11-29)

Added a reusable semantic HermesPage acceptance runner constrained to the prepared disposable TEMP profile and this checkout's current hermes-automation.exe. It selects one known completed local coding session by stable test ID, restores its transcript after a fresh UI process, verifies profile ownership and unique session rows, and asserts that submission, uncertainty, approval, and clarification are clear. The runner never sends a prompt and writes a small JSON receipt without screenshot or transcript contents.

Cold-restart acceptance passed on both sides of a real isolated Hermes Gateway stop/start. The same session restored 9 messages before and after restart; the UI reported 13 session rows with 13 unique IDs, matching local Gateway identity, and no pending work. The exact test profile Gateway PIDs 17372 and 30304 were stopped after each check; installed Gateway PID 40516 and its MCP children were not touched. Evidence: apps/hermes-native/artifacts/agent-ui/cold-gateway-resume-before_gateway_restart-2026-11-29T20-12-01-643Z.json and apps/hermes-native/artifacts/agent-ui/cold-gateway-resume-after_gateway_restart-2026-11-29T20-19-32-472Z.json.

Validation: current automation binary built with cargo build --locked -p hermes-native --bins --features agent-automation; runner syntax check passed; the live isolated pre- and post-restart scenarios passed. The first temp-file syntax check used .tmp instead of .mjs and was corrected. The first runner launch exposed an incorrect venv-path predicate; it failed before UI launch, was corrected, and both live phases then passed. An attempted resume --as codex was refused because the existing same-provider lease had not expired; work continued under that valid lease.

This verifies completed-session recovery only. No model request was made. In-flight submission, approval/clarification restoration, concurrent-session restart isolation, packaged Windows behavior, and source-paired acceptance remain open. The current OpenRouter credential failure remains separate from this no-model recovery check.

Next: validate actual live approval/clarification server requests when an accepted OpenRouter credential is available; in parallel, continue concurrent-session isolation and the package-backed Windows workflow.
### Working revision 422 — sequential saved-session switching acceptance (2026-11-29)

Added a headless acceptance runner for switching between two saved sessions in one disposable Hermes profile. The runner now counts raw visible row nodes before asserting identity uniqueness; the earlier version deduplicated IDs before its uniqueness assertion and was recorded as a failed acceptance attempt.

The final live run passed: 13 visible row nodes and 13 unique identities; both sessions restored their own active runtime ID, route, and profile; A -> B -> A switching preserved each 2-message transcript count; no prompt/model call, pending submission, uncertainty, approval, or clarification occurred; Gateway session count was recorded as 13 before and after. The exact isolated Gateway was stopped afterward; its profile reports stopped with zero active agents. Evidence: `apps/hermes-native/artifacts/agent-ui/concurrent-session-isolation-2026-11-29T23-35-57-984Z.json`.

Validation: `node --check apps/hermes-native/agent/acceptance/concurrent-session-isolation.mjs`; live runner passed. The first run was marked failed because its row uniqueness assertion was tautological and was not used as proof.

This only verifies sequential session switching in one profile. Parallel model turns, overlapping profiles, transcript-content comparison, and in-flight approval/clarification recovery remain open. The earlier two-profile PAR-0086 evidence remains scoped separately.

Next: validate concurrent session ownership during overlapping work and pending approval/clarification recovery; repeat packaged live coding when a usable OpenRouter credential is available.
### Working revision 423 — reconnect, approval, and clarification regression evidence (2026-11-30)

Ran five focused existing Rust regressions with the locked Hermes Native library and `agent-automation` feature:

- Unknown prompt reconnect replay reads state without resubmitting the prompt.
- Gateway server-initiated approval request is answered on the originating socket.
- Gateway batch clarification request receives answers on the originating socket.
- Accessible approval UI sends only the supported choice to its owning Gateway request.
- Accessible batch clarification locks answers in question order for the owning profile.

All five passed. They use local fixtures and egui harnesses; no live Gateway, model provider, or prompt was used. This complements the completed-session cold restart and saved-session switching receipts, but does not verify a single live UI-to-mock-Gateway flow or restoration of a pending approval/clarification after reconnect.

Validation commands: `cargo test --locked -p hermes-native --lib --features agent-automation reconnect_replays_only_read_events_and_never_resubmits_an_unknown_prompt`; `cargo test --locked -p hermes-native --lib --features agent-automation idle_actor_routes_approval_server_request_and_returns_result_on_same_socket`; `cargo test --locked -p hermes-native --lib --features agent-automation idle_actor_routes_batch_clarify_server_request_and_returns_answers`; `cargo test --locked -p hermes-native --lib --features agent-automation approval_card_sends_only_supported_choices_to_its_gateway_request`; `cargo test --locked -p hermes-native --lib --features agent-automation batch_clarify_answer_action_locks_profile_owned_answers_in_question_order`.

Next: build a headless UI-to-mock-Gateway acceptance that exercises an incoming approval or clarification and verifies its response through reconnect; continue parallel-session ownership and package-backed live coding when a valid OpenRouter credential is available.
### Working revision 424 — two-client saved-session ownership (2026-11-30)

Added a second headless acceptance runner that keeps two Hermes Native automation clients open against one prepared disposable local Gateway. The first two attempts exposed a test setup issue: client B remained on the Settings route, so its session-row click did not select a session. Failed receipts are retained at `apps/hermes-native/artifacts/agent-ui/parallel-session-clients-2026-11-30T00-32-27-852Z.json` and `apps/hermes-native/artifacts/agent-ui/parallel-session-clients-2026-11-30T00-46-15-736Z.json`. The runner now settles each client's route before reading or selecting sessions and records the route diagnostics.

The final run passed with both clients showing 13 unique visible session rows. Client A kept one saved session active while client B selected a different saved session, switched to A, and returned to B. Runtime IDs, routes, profile ownership, and transcript counts remained consistent; the Gateway session count was recorded as 13 before and after; no prompt or model request was made; the test Gateway was stopped. Evidence: `apps/hermes-native/artifacts/agent-ui/parallel-session-clients-2026-11-30T00-57-29-046Z.json`.

Validation: runner syntax check and live two-client acceptance passed. The initial two attempts failed before prompt submission and were retained as failed receipts; route-aware startup fixed the harness path.

This verifies parallel UI-client ownership inside one profile, not parallel agent generation, overlapping profiles, or pending approval/clarification recovery.

Next: add a headless UI-to-mock-Gateway acceptance for an incoming approval or clarification across reconnect; test overlapping model turns only after a usable provider credential is available.

### Working revision 425 — app-to-mock-Gateway approval round trip (2026-11-30)

Added one integrated native UI and Gateway actor regression. A loopback mock Gateway sends a server-initiated approval with a string JSON-RPC ID; the real Gateway actor routes it into the active session UI, and egui_kittest clicks the accessible “Allow once” control. The mock server confirms the resulting {"choice":"once"} response reuses the original server request ID on the same WebSocket. The fixture also answers the startup model-options read. No provider credential or prompt is used.

Validation: cargo fmt --manifest-path apps/hermes-native/Cargo.toml -- --check and cargo test --locked -p hermes-native --lib --features agent-automation inbound_approval_ui_response_reaches_the_same_mock_gateway_socket pass (1/1). git diff --check passes.

The fixture initially exposed two incorrect assumptions in the test harness: app approval uses the server-request response path, and the app makes a model-options read during setup. The fixture now models both protocol behaviors. This is local integrated UI/Gateway evidence, not authenticated live-Gateway, provider, packaged Windows, or approval-restoration-across-reconnect proof.

Next: exercise pending approval/clarification restoration across reconnect, then return to live packaged agent workflow gates when the configured provider credential is usable.

### Working revision 426 — pending approval and clarification replay (2026-11-30)

Hermes Native now consumes the pinned Gateway's per-session open_requests returned by an accepted session.events.since replay. It checks the replay epoch/snapshot result first, scopes each request to the cursor's session, fills a missing profile with the captured owner, and marks the event as replayed. Ordinary live server requests remain explicitly non-replayed.

The app uses that replay marker to refresh a matching approval or batch-clarification card after reconnect. It binds the current server request ID, clears the prior outcome-unknown/pending state only after Hermes re-delivers the still-open request, preserves clarification selections/drafts, and sends no answer automatically. The user must take a fresh accessible UI action; approval uses the reissued server-request ID and clarification starts explicit ordered clarify.lock calls.

Validation: the existing Gateway reconnect integration now verifies both approval and clarification appear in open_requests after the test drops and re-establishes its mock WebSocket. App regressions verify unknown approval and clarification become actionable only after replay, no command is sent by replay itself, and a fresh user action targets the current request/profile. Focused tests pass 3/3; cargo test --workspace --all-targets --features agent-automation --locked passes 859 tests (839 library, 17 automation, 3 launcher); rustfmt, diff check and task-state validation pass.

This matches the pinned Desktop JSON-RPC replay contract and is still local mock-Gateway evidence. Authenticated live Gateway, packaged Windows approval recovery, in-flight model turn recovery, and broader provider acceptance remain open.

Next: run the pending-prompt replay acceptance against the disposable pinned Hermes Gateway if the environment exposes the required replay API; otherwise continue the package-backed live coding/recovery gate with a valid provider credential.

### Working revision 427 — session-start pin check and package approval acceptance (2026-11-30)

Added `doofusdock_sync.py --check-remote`, a no-clone, no-mutation check of the root/native/rev1 pins against DoofusDock `main`, plus lockfile and vendor source-revision metadata. Exit 2 indicates an upstream/pin mismatch that requires the full fetched source audit; it never refreshes a pin. Added tests for current and advanced local remote refs. The integration workflow now runs on every `main` push and every `v*` tag; release-tag runs execute locked formatting, Clippy, Hermes tests, and framework contracts without permission to promote to `main`. Session-start, safe-checkpoint, and release behavior is documented in the handoff, architecture, README and integration guide.

The exact consumed DoofusDock revision remains `7db517938841b55216a5f4fab669d21667cf7c48`. A fresh local source crosswalk against upstream `main` found no newer revision, zero vendor source mismatches, matching package metadata and matching root/rev1 lock pins. Hosted manual workflow run `46377848744` passed the current-pin audit; the main-push and tag triggers added here need their first hosted receipts. Scheduled run `46272127893` is retained as a historical failed run caused by the missing private upstream key, later fixed before the successful manual run.

The package-level native UI acceptance now passes against package commit `2dd10f3a0c7baca20b6541c69df63186435beede`: a disposable local mock Gateway grants the synthetic attach ticket, the UI resumes a session, sends the accessible approval choice, answers a batch clarification, receives the ordered `clarify.lock` acknowledgement, and clears the card. No model/provider call or installed Hermes profile is used. The harness now waits for the app's active session and prompt state instead of relying on arbitrary timing. Receipt: `apps/hermes-native/artifacts/agent-ui/package-approval-clarification-2026-11-30T14-48-44.449Z.json`.

Validation: remote pin check passes against current upstream; DoofusDock sync unit tests and acceptance harness syntax/compile checks pass; package approval/clarification round-trip passes; hosted manual sync workflow passes. Release-tag event execution, physical native window behavior, authenticated live Gateway and provider-backed model/tool turn remain open.

Next: publish to `main`, inspect the triggered push workflow receipt, then continue the package-backed agent workflow and keep new DoofusDock runtime capabilities gated behind Hermes-specific behavior and authorization work.

### Working revision 428 — hosted main-push checkpoint verified (2026-11-30)

Published revision `aaae187c8c69a4b808d3efeba757e8622925f172` directly to `main`. The push triggered hosted workflow run `46449991202`, which completed successfully in 2m2s. The private DoofusDock checkout, pin/vendor/lock audit, no-update status refresh, UCM/public-API comparison, URNE projection comparison, and DoofusDock sync tests all passed. The receipt reports `result=no_update` with both available and consumed DoofusDock revision `7db517938841b55216a5f4fab669d21667cf7c48`. Update-only formatting, Clippy, workspace/vendor contract suites, and promotion correctly skipped because no upstream update was available. The workflow trigger and hosted execution validate its YAML/action syntax and main-push path. The new `v*` release-tag path remains unobserved.

The package acceptance receipt remains `apps/hermes-native/artifacts/agent-ui/package-approval-clarification-2026-11-30T14-48-44.449Z.json`; it proves a disposable packaged UI session resume, approval choice and clarification lock round-trip through a mock Gateway, with no installed profile or provider call.

Next: retain main as current, observe a release-tag workflow only when a real version tag is created, and continue the active agent-feature acceptance work.

### Working revision 429 — MCP Add UI-to-Gateway socket round-trip (2026-11-30)

Added `mcp_server_add_ui_roundtrip_reaches_the_same_mock_gateway_socket`: the headless egui test opens the Connectors Add form, types into its accessible name/URL/bearer controls, clicks Save server, and checks that the real Gateway actor sends one `mcp.servers.add` request over the same loopback WebSocket. The request carries the selected profile and URL, keeps the bearer token in Hermes's dedicated secret field rather than the server config, and returns a bounded server summary. The app accepts the correlated receipt, updates the inventory, clears the pending form/secret, and does not display the token.

Validation: all five `mcp_server_add` focused tests pass (form payload, accessible controls, actor RPC secret separation, app receipt fencing, and the integrated UI/socket round-trip); `cargo fmt --check` and `git diff --check` pass. The first exact-name invocation matched zero tests and was replaced with the correct substring filter. Iteration then corrected focus-driven typing, the source contract's dedicated bearer field, a receipt/socket-close race in the test fixture, and a Rust borrow-check issue.

This is integrated mock-Gateway evidence. It does not establish a running Hermes MCP worker, authenticated live Gateway or provider turn, packaged Windows behavior, OAuth, cold restart/recovery, or formal source-paired acceptance; PAR-0263 remains partial.

Next: continue the pinned MCP connector lifecycle, then exercise the Add flow against a disposable real Hermes Gateway and package.

### Working revision 430 — Stabilize MCP Add UI/Gateway harness (2026-11-30)

A clean rerun exposed a race in the integrated UI test harness: submitting Save triggered enough egui repaints to exceed the harness's four-step default before the Gateway receipt settled. The test now explicitly advances eight frames after the click, removing reliance on the default settle limit. The MCP Add focused suite passes 5/5 after the correction. Regenerating the scoped chat/tool ledger also brought its PAR-0033 row back in line with the source implementation matrix; the source matrix remains authoritative.

Validation: `cargo test --locked -p hermes-native --lib --features agent-automation mcp_server_add -- --nocapture` passes 5/5; task state validation passes at revision 1261; `git diff --check` and formatting check are required before publication. Evidence remains a loopback mock Gateway only, and PAR-0263 remains partial.

### Working revision 431 — Verify main-push DoofusDock integration checkpoint (2026-11-30)

Commit `04167fc560c61638a8cecbc73346e50c9695b092` is present on `origin/main`, and its DoofusDock integration workflow run `46467105839` completed successfully in 1m51s. The hosted audit confirmed the consumed DoofusDock revision is still `7db517938841b55216a5f4fab669d21667cf7c48`; result is `no_update`. Current-pin, UCM/API comparison, URNE comparison, DoofusDock sync audit tests, receipt generation and artifact publication passed. Dependency refresh, Cargo lockfile changes, Clippy and Hermes Rust acceptance suites were skipped because no upstream update was available. This hosted workflow result is integration-policy evidence, not additional validation of the MCP behavior. GitHub emitted a non-fatal Node.js 20 deprecation notice for three workflow actions.

Next: continue PAR-0263 live runtime and packaged acceptance; observe the release-tag integration path only when a real release tag exists.

### Working revision 432 — Live MCP Add from native UI (2026-11-30)

Used the `HermesPage` locator interface against the actual headless egui app connected to a fresh disposable local Hermes Gateway. From Capabilities → Connectors → MCP server management, the UI created a stdio server. Its live `Test MCP server` action reported the server connected and returned one `probe_ping` tool. The UI and Gateway agreed on the exact disposable profile. No provider/model call or installed Hermes profile was involved. Sanitized receipt: `apps/hermes-native/artifacts/agent-ui/mcp-live-ui-add-20261130.json`; UCM receipt `EV-0186` and crosswalk were updated while keeping the capability partial.

The profile-scoped Gateway was stopped, `gateway status` reported not running, and process inspection found no Gateway or fixture process for the test root. Recursive deletion of the dedicated temp root was rejected by automatic approval review, so only stopped synthetic test profile/files remain under TEMP. The evidence does not claim a same-server `mcp.reload` plus `tools.list` call after the UI save; OAuth, packaged Windows, cold restart/recovery and source-paired acceptance remain open.

Validation: live native UI Save and Test actions succeeded against the actual local Gateway; MCP connection test reported one discovered tool; Gateway shutdown and process check passed; the generated 176-row scoped status view was regenerated from the source progress matrix. PAR-0263 remains partial.

### Working revision 433 — Same UI-added MCP server reload and tool discovery (2026-11-30)

Continued the live PAR-0263 flow against the exact disposable profile used for the HermesPage UI Add and Test receipt. The pinned local Gateway accepted the attach handshake, `reload.mcp` returned `reloaded` with no unavailable servers, and `tools.list` exposed `mcp__par0263_native_ui_live__probe_ping`. Profile ID matched the runtime description. No provider call or installed Hermes profile was involved. The Gateway was stopped afterward with zero active work and no matching Gateway/fixture process. Evidence: `apps/hermes-native/artifacts/agent-ui/mcp-live-ui-reload-tools-20261130.json` and UCM `EV-0187`.

The initial harness assumed the attach receipt state would be `attached`; the valid pinned CLI state was `ready`. It failed closed before issuing RPCs, the receipt shape was inspected without displaying its ticket, and the corrected harness completed. The leftover disposable profile remains stopped under TEMP because recursive deletion had been rejected previously. OAuth, packaged Windows behavior and source-paired acceptance remain open, so PAR-0263 stays partial.

Validation: same-profile runtime attach, MCP reload and tool listing passed; post-stop process/state check passed; artifact/evidence JSON and progress CSV validation plus task-state validation recorded in the execution log.

### Working revision 434 — Published same-server MCP runtime evidence (2026-11-30)

Published the PAR-0263 runtime receipt, updated UCM evidence/scenario and progress rows to `main` as `0c08ada9917988e7b470a4f9b33eb7eaeec1812f`. Push-triggered DoofusDock integration run `46488952688` completed successfully in 1m53s. The hosted workflow compared public UCM/API and URNE projections, ran the sync audit, and recorded `no_update` at the pinned DoofusDock revision `7db517938841b55216a5f4fab669d21667cf7c48`; update-only Cargo/Clippy/Hermes suites were correctly skipped. This verifies the continuous sync path, not additional MCP runtime behavior.

Validation: fetched `origin/main` equals the published SHA; hosted run passed; task state validates at revision 1266; progress CSV, evidence JSON and YAML UCM linkage validate. Only pre-existing `.doofus` operator state remains outside the commit.

### Working revision 435 — Packaged MCP Add and Test acceptance (2026-11-30)

Built package commit `1bb70309050011f0cab14a103be539426da51f73` against Hermes source `8783054ef6cbafd86f10892241436862c1171a66` and DoofusDock `7db517938841b55216a5f4fab669d21667cf7c48`. Through the packaged HermesPage UI, saved a stdio MCP server in the isolated TEMP profile, refreshed it into the server list, and ran Test; the UI reported `connected` with one `probe_ping` tool. Gateway identity matched the exact disposable profile. No provider/model call or installed profile was used. The Gateway stopped with zero active agents and no matching Gateway/fixture process. Receipt: `artifacts/agent-ui/portable-mcp-ui-add-test-2026-11-30.json`, UCM `EV-0188`.

Harness corrections during this acceptance: the arguments control is masked until the explicit show-values checkbox is selected; the Gateway must inherit the isolated Python dependency path; and `state.get` must pump the headless UI while awaiting asynchronous results. After those conditions were fixed, packaged Add/Test passed. PAR-0263 remains partial for OAuth, remove, cold restart and source-paired acceptance. This is not full package-backed coding-agent acceptance.

Validation: packaged UI state showed the matching profile and one-tool success; Gateway shutdown and process scan passed; package, UCM evidence and artifact JSON are validated; task state checkpoint is recorded separately. Hosted main-push DoofusDock audit remains at `no_update` for revision `7db517938841b55216a5f4fab669d21667cf7c48`.

UCM follow-up: The focused report now marks `portable-package-native-ui-add-and-test-stdio-mcp-server` covered, with no EV-0188 errors or locator warnings. The full map validator still exits nonzero on 190 pre-existing map-wide errors and eight unrelated reconciliation items; those are outside this acceptance and are not represented as passed.

## Durable tool-result transcript and complete-read evidence — 2026-11-30

The next model-backed coding turn successfully read files, patched the fixture, and ran the required unit tests, but package evidence inspection showed that persisted Gateway tool results were displayed as generic `tool` rows with raw JSON expanded. The UI now joins `role: tool` results to the earlier assistant `tool_calls` by `tool_call_id`, renders a named completion/error summary and keeps bounded raw output collapsed. File-read summaries include returned line spans. The package acceptance validator now aggregates paginated spans and rejects missing, duplicate or gapped coverage instead of treating one page as a complete read.

Validation: focused durable-result and live-tool transcript regressions pass (1/1 each); coding-assignment harness self-check passes 10 turn-completion and 5 tool-evidence cases, including a gapped-page rejection. Rebuild the portable package from this source, then repeat the isolated model-backed coding task to prove actual package accessibility and source-paired results before recording live acceptance.

## Portable coding workflow verified — 2026-12-01

Built portable package `HermesNative-Package-Acceptance-dae1c9a2-20261130-2235` from published Hermes Native commit `dae1c9a21f8c7072b7dce9fcfc5d86c9209d58ed`, then used the packaged automation helper for a live OpenRouter DeepSeek Flash turn against a throwaway TEMP Gateway/profile. The assistant read all 2 lines of `calc.py` and all 21 lines of `test_calc.py`, patched only `calc.py`, and ran `python -m unittest -q`; all four tests passed. Read coverage/order were confirmed from the read-only persisted Gateway transcript, paired by `tool_call_id`. The tool screenshot was reviewed and shows the named `read_file`, `patch`, and `terminal` cards with collapsed output. The revalidated receipt is `artifacts/agent-ui/live-coding-revalidated-2026-12-01T00-10-49-927Z.json`; before/tools/after screenshots are listed in that receipt. Both disposable Gateways were stopped; no installed Hermes profile was used.

The initial package result remained `coding_assignment_evidence_incomplete` because the accessibility-tree artifact captured only the in-viewport test-file read and its summary filter omitted the patch card. The transcript database showed both complete reads and exact call order; the current harness now validates this canonical durable evidence and retains the manual screenshot review as separate evidence. Focused source tests passed 2/2, harness self-check passed, and `doofus_task.py validate` passed. The latest generated capability matrix reports 91 of 176 requirements not tested/accepted, 3 live-runtime verified, and all 176 source-paired requirements pending. The portable coding run adds direct evidence for one complete read → patch → test workflow; it does not establish overall feature parity.


### Working revision 436 — Preserve prompts during active RPC and reconnect — 2026-12-01

The Gateway RPC reader now forwards supported server-initiated approval, clarification, sudo, and vault requests to the UI event channel when those requests arrive during another RPC. Requests without an event receiver and unsupported methods retain the existing explicit decline behavior. The package fixture now accepts the pinned local attach contract (`--start`, implicit no-flag discovery, and `--recover`), keeps answering concurrent RPCs while prompts are pending, and seeds a session event cursor for `session.events.since` replay.

Validation so far: rustfmt passes; focused `supported_server_request_during_rpc_is_forwarded_to_the_ui` test passes; packaged mock acceptance passed both approval and clarification reconnect cycles on a dirty-source package (`apps/hermes-native/artifacts/agent-ui/package-approval-clarification-2026-12-01T03-43-14.686Z.json`). This result is provisional until the same package acceptance is rerun from the committed source SHA. Authenticated live Gateway behavior and source-paired acceptance remain open.


### Working revision 437 — Exact-commit packaged approval and clarification recovery — 2026-12-01

Published the Gateway RPC prompt-dispatch fix on `main` as `1a175660f99457e3236f31bd33f486f617282a1e` and rebuilt the Windows portable package from that exact source commit. The package acceptance passed through a disposable loopback mock Gateway: approval and clarification each survived a controlled disconnect, replayed with their original request IDs, kept approval pending for a fresh user choice, and kept clarification staged until explicit confirmation. The package used no installed Hermes profile and made no provider call. Receipt: `apps/hermes-native/artifacts/agent-ui/package-approval-clarification-2026-12-01T04-05-16.694Z.json`.

Validation: the package manifest source SHA matches `1a175660f99457e3236f31bd33f486f617282a1e`; prompt-recovery receipt is `passed` with two controlled disconnects, two reconnects and two replayed open requests; `doofus_task.py validate` passes. UCM PAR-0514 and PAR-0515 now cite this evidence while remaining partial, live-runtime-unverified, visually unpaired, and source-pair-pending. Authenticated Gateway, provider-backed model/tool execution, physical Windows interaction and pinned-source acceptance remain open.


### Working revision 438 — Revalidate current-main coding workflow and fix read-order evidence — 2026-12-01

Built the Windows portable package from current `main` commit `44b1ec7075aed61e701b8a9dcce85bfd7ad88f03` with pinned Hermes `8783054ef6cbafd86f10892241436862c1171a66` and DoofusDock `7db517938841b55216a5f4fab669d21667cf7c48`. In a fresh TEMP-only profile/project, the OpenRouter DeepSeek Flash turn read both complete fixture files before patching only `calc.py`, displayed named `read_file`, `patch`, and `terminal` cards, and passed all four unit tests. The Gateway was stopped with zero active workers and no remaining process; the installed Hermes profile was untouched. Receipt: `artifacts/agent-ui/live-coding-current-main-acceptance-2026-12-01.json`.

The first result was labeled incomplete because the harness incorrectly allowed a full `calc.py` read performed after patch to invalidate the complete pre-patch read. The transcript was inspected via a redacted read-only extractor; acceptance logic now scopes file coverage to calls before the successful patch and still rejects any read completed only after patch. Seven tool-evidence cases pass, including both post-patch inspection and late-only read completion. Revalidation used the saved transcript and reviewed screenshot; no second provider call was made. Skills, Agent Plugin/MCP flows, cold restart, concurrent sessions, physical-window behavior, and source-paired acceptance remain open.
### 2026-12-01 — PAR-0067 sessionless Gateway scope correction

Aligned bare-slash and typed-slash Gateway requests with the pinned Hermes client contract: use `session_id` for an existing runtime session, and send no `profile` field before a new session exists because the connected Gateway already supplies profile scope. The previous request sent Hermes Native's filesystem profile path, which Hermes interpreted as a profile name and rejected. Focused Rust tests cover both new-chat and session-backed RPC payloads; the pinned Gateway returned the synthetic Agent Plugin skill through both catalog and typed completion without a model call. The headless native UI probe connected and focused the composer but did not expose the suggestion popup, so UI-level live completion remains unverified and PAR-0067 stays partial.


### Working revision 439 — Live namespaced Agent Plugin slash completion in new chat (2026-12-01)

Fixed inline slash-token scanning to accept `:` so namespaced Agent Plugin skill IDs remain complete at the caret. Added redacted automation diagnostics for query presence/length, inline anchoring, pending state, suggestion count and error class without exposing draft or query text. In the headless native app connected to a disposable profile and pinned Hermes Gateway, typing `/agent-parity-probe:` showed `/agent-parity-probe:probe`; selecting it inserted the skill into surrounding prose without sending a prompt. Receipt: `apps/hermes-native/artifacts/agent-ui/slash-plugin-inline-completion-live-2026-12-01.json`; screenshot: `apps/hermes-native/artifacts/agent-ui/slash-plugin-inline-anchor-2026-12-01T13-04-19-224593Z.png`.

Validation: focused slash parser and inline-selection Rust tests pass; Hermes automation binary builds with the locked dependencies; native UI probe shows one suggestion, no completion error, no pending prompt and an empty transcript. This closes the previously unverified app-level suggestion-rendering path for this scenario only. PAR-0067 remains partial: offline/refusal and late-response behavior, other special commands, packaged Windows and source-paired acceptance are open. The probe used a dirty worktree based on `b959e4f3fee9bcb71befac782cfcd4e931421c10`; its source-level tests were rerun locally.


### Working revision 440 — packaged MCP stdio lifecycle and DoofusDock integration (2026-12-01)

The controlled DoofusDock integration advanced the consumed source from `7db5179` to `6d37c514e59ed1ade7776dd5157db24f0ed6751f`. Hosted run `46705839673` passed the full candidate gates and promoted the exact pin to Hermes `main` commit `42a3ac892d909dbfdb51018bc3fd68d80b745b92`; local Cargo manifests, lockfiles, vendored metadata and source files match that pin. A later session-start check now detects upstream `89f245932ca608c41f2897375d33cd4b93678879`; the controlled source/API/UCM/URNE review and gated candidate run are pending, and `6d37c514` remains the consumed pin until they pass.

The portable package built from that main commit passed a headless local-Gateway lifecycle using the native UI: add a stdio MCP server, observe Gateway tool registration, test and render `probe_ping`, confirm removal, cold relaunch and verify it remains absent. Both isolated Gateway stops confirmed zero active agents and absent PIDs. Receipt: `apps/hermes-native/artifacts/agent-ui/portable-mcp-lifecycle-42a3ac89-2026-12-01T19-29-38-304Z.json`; distinct stage screenshots share the same stem.

This closes only the tested stdio lifecycle slice. HTTP MCP, remote authentication, OAuth, child-process shutdown, credential cleanup and provider-backed invocation remain open. The broader agent workflow remains incomplete; visual/source-paired acceptance and the remaining Skills, plugin, model, chat and approval scenarios are still required.

### Working revision 441 — DoofusDock b47e697 source audit (2026-12-01)

A fresh read-only audit of current DoofusDock `main` found `b47e697134771f259b058be9c2c0a471e122b4ce`; it supersedes the earlier `89f2459` availability observation. Hermes remains pinned to `6d37c514e59ed1ade7776dd5157db24f0ed6751f` pending candidate gates. The deterministic crosswalk is recorded at `apps/hermes-native/docs/integration/doofusdock-audit-b47e697-2026-12-01.json`: 24 changed paths, 35 added public declarations, and six reviewed source categories. The notable API additions are canonical UCM widget contracts, UCM-backed A2UI component/event/accessibility projection with compatibility diagnostics, and static Cartesian visualization compile/render APIs. The DoofusDock skill now requires UCM as the single widget-contract authority. Hermes already has partial A2UI stream parsing/rendering, but has not adopted the candidate widget contracts, visualization APIs, or interaction authorization path. No candidate source has been copied into the consumed vendor tree. The main-push workflow must validate the immutable candidate against Hermes, the vendored crate suites, URNE baseline, and its promotion checks before the pin advances.

### Working revision 442 — packaged MCP cold-inventory regression and current framework pin (2026-12-01)

The actual hosted update run `46748407319` passed and promoted DoofusDock `25b5ecf3f6948199d79d75b9485c1f1894880505` to Hermes `main` commit `1fd55ed73702cddd072def1c8e066ee07a958a6c`; the earlier local b47e697 audit became stale before hosted checkout and did not promote that candidate. `doofusdock_sync.py --check-remote` confirms all three manifests, locks, and vendor metadata match 25b5ecf, while detecting newer upstream `e6650f257e83bcf9977b136d279bdc61a53d850b`. The new candidate must complete the isolated source/API/UCM/URNE audit and hosted integration gates before adoption.

An exact-main portable MCP lifecycle run then exposed a cold-start failure: the pinned Hermes profile-scope middleware calls `request.json()` for the bodyless `GET /api/mcp/servers` request and raises `ClientDisconnect`, leaving the native UI at “Loading MCP servers…”. Hermes source remains unchanged. The local Gateway GET helper now sends `Content-Length: 0`, with a request-wire regression assertion. The focused `mcp_server_inventory_uses_profile_scoped_ticketed_get` test passes (1/1) and `cargo fmt --all -- --check` passes. The first packaged run failed and is retained at `apps/hermes-native/artifacts/agent-ui/portable-mcp-lifecycle-1fd55ed7-2026-12-01T22-15-40-614Z.json` with its distinct failure screenshot. The patch is not yet packaged or committed; rebuilt exact-commit MCP acceptance remains the immediate gate.

The broader first-version agent workflow remains incomplete: progress records 1 implemented, 111 partial, 1 absent-by-review and 63 not-reviewed requirements; live runtime has 3 verified and 173 not verified; all 176 source-pair acceptances remain pending. These are evidence states, not a completion percentage. Provider-backed chat, tool/approval/skill/plugin workflows and broad source-paired acceptance remain open.

### Working revision 443 — exact DoofusDock e6650f2 source crosswalk (2026-12-01)

The read-only checkout at `apps/hermes-native/docs/integration/doofusdock-update-review.json` now audits exact candidate `e6650f257e83bcf9977b136d279bdc61a53d850b` against consumed `25b5ecf3f6948199d79d75b9485c1f1894880505`. The candidate changes 16 paths and adds one public API, `ScreenshotNode::canonical_widget_capability_id`; the diff touches A2UI promotion, screenshot/theme compilation, canonical UCM semantics, visualization, and framework evidence. The review contains 14 capability rows and no URNE/Debug Bridge source changes. It does not modify Hermes pins or vendor files. The initial shallow fetch could not find a merge base; fetching the exact consumed base and deepening the candidate history resolved that audit prerequisite, and the full source crosswalk then passed.

The hosted update-candidate workflow must still run its UCM/public API, URNE, lockfile, build, format, Clippy, Hermes test, vendor contract and promotion checks before changing the consumed pin. Once it promotes, build a fresh portable package from the final main commit and rerun MCP cold inventory/lifecycle acceptance for the zero-length GET workaround. Until then, the package-level failure remains unresolved and the active agent-workflow goal remains incomplete.

### Working revision 444 — promoted DoofusDock pin and packaged MCP regression closed (2026-12-02)

Main-push integration run `46768926559`, triggered by Hermes commit `e1d96734069e4b3d2e1225ed762175e104390718`, detected upstream `766febcf4ab1f249eba76a348b97c27f13a95371`, passed every candidate gate, and promoted it by fast-forward to Hermes main `9856a5eabd6f79f3380e86c770551ea854d49572`. The hosted receipt confirms audit, refresh, lockfiles, sync tests, formatting, Clippy, Hermes tests, pin audit, framework contracts, UCM/API diff, URNE diff, and URNE baseline update passed. The subsequent remote pin check detects `820b0b92ac9787160e4eb62e3ec2a7e0c5f49754`; the exact read-only source crosswalk is recorded in `apps/hermes-native/docs/integration/doofusdock-update-review.json` and the candidate remains unpromoted.

Built a fresh portable package from exact main `9856a5e` with DoofusDock `766febc` and ran the packaged MCP lifecycle headlessly. It passed cold inventory load, stdio server save, Gateway registration of `probe_ping`, explicit successful connection test, confirmed removal, two clean Gateway stops, package relaunch, and persistent removed state. Receipt: `apps/hermes-native/artifacts/agent-ui/portable-mcp-lifecycle-9856a5ea-2026-12-02T00-05-06-644Z.json`; five state-specific screenshot hashes are unique. No provider request or installed Hermes profile was used. This closes the reported cold-inventory regression for the tested local stdio package path. HTTP, OAuth, remote authentication, credential/child-process cleanup, broader agent workflows and source-paired acceptance remain open.

### Working revision 445 — latest DoofusDock 43d448c source audit (2026-12-02)

The remote source advanced again after the 820b0b9 audit. A fresh read-only checkout reviewed exact latest candidate `43d448ceea90ca5fd12a42ed768b4ee8d3034d78` against consumed `766febcf4ab1f249eba76a348b97c27f13a95371`. The current deterministic crosswalk is `apps/hermes-native/docs/integration/doofusdock-update-review.json`: 19 changed paths, seven added public declarations, 14 capability rows, and no URNE/Debug Bridge source changes. New framework surface includes canonical widget-extension declarations and registration/validation APIs in addition to UCM property validation and screenshot-to-widget projection. Hermes pins and vendors remain unchanged; the candidate still requires hosted API/UCM/URNE, lockfile, build, test and promotion gates. The exact-main package MCP result remains tied to Hermes 9856a5e and DoofusDock 766febc; rerun it after any later promotion.

### Working revision 446 — exact DoofusDock 7a4f5ea source audit (2026-12-02)

The source review advanced from the now-consumed `43d448ceea90ca5fd12a42ed768b4ee8d3034d78` pin to exact available candidate `7a4f5ea67d8299aa52204e2b5a9fbdf50589b269`. A fresh read-only checkout and the deterministic sync crosswalk recorded nine changed paths, two added public declarations, and 14 capability rows in `apps/hermes-native/docs/integration/doofusdock-update-review.json`. The public additions are `merge_canonical_widget_library` in the theme compiler and `CapabilityLibrary::validate_widget_bindings` in UCM. No URNE or Debug Bridge paths changed. No Hermes pin or vendored file changed during review.

This is source inspection only. The hosted integration workflow must still validate the exact candidate and promote it normally before it can be consumed. A fresh Windows package is being built from current `main` `78be8fc` on consumed pin `43d448c`; its package lifecycle receipt remains pending.

### Working revision 447 — current-main MCP package acceptance and DoofusDock 9e0c1ef audit (2026-12-02)

Built the Windows portable package from exact Hermes `main` `78be8fc39e28d849519b8d89eefdf0170e6f3d53`, pinned DoofusDock `43d448ceea90ca5fd12a42ed768b4ee8d3034d78`, and Hermes source `8783054ef6cbafd86f10892241436862c1171a66`. Headless package acceptance passed cold MCP inventory, stdio server Add, Gateway discovery of `probe_ping`, successful explicit Test, confirmed Remove, two clean Gateway stops with zero active agents and absent process, and relaunch with the server still absent. Receipt: `apps/hermes-native/artifacts/agent-ui/portable-mcp-lifecycle-78be8fc3-2026-12-02T02-14-04-719Z.json`. Five screenshots have distinct SHA-256 hashes and visibly represent add form, successful connection, removal confirmation, removed state, and restart-empty state. No provider call or installed Hermes profile was used. New append-only UCM records EV-0200/0201/0202 bind Add/Test/Remove behavior to this receipt; capability states remain partial because the broader MCP contract is not complete.

The remote advanced again during package acceptance. The exact latest DoofusDock main candidate is `9e0c1ef5a4af76e26ac51714e721ae2a630f6b3a`, crosswalked against consumed `43d448ceea90ca5fd12a42ed768b4ee8d3034d78`. The report records 12 changed paths, 4 added public declarations, 14 capability rows, no URNE/Debug Bridge paths; additions include canonical widget-library merging, UCM widget-binding validation, and canonical widget theme-contract discovery. Hermes pins and vendor bytes remain at 43d448c. The candidate is review-only until a hosted integration run validates and promotes it.

Validation: package receipt passes; five screenshot hashes are unique; UCM evidence is added append-only and will be checked; exact source crosswalk assertions pass. The current package proves local stdio MCP management only; provider-backed tool invocation, OAuth/HTTP/remote MCP, credentials/child-process cleanup, and the remaining agent workflows remain open.

### Working revision 448 — exact-pin MCP acceptance and DoofusDock 65d08bd audit (2026-12-02)

Hosted run `46796553452` passed all gates and promoted DoofusDock `9e0c1ef5a4af76e26ac51714e721ae2a630f6b3a` to Hermes main `743b40c5686ddb1cfe8729ce80556ff91608f5e7`. A fresh Windows portable package from that exact main/pin passed cold MCP inventory, stdio Add, Gateway discovery of `probe_ping`, explicit Test, confirmed Remove, two clean stops with zero agents and absent processes, and relaunch-empty. Receipt: `apps/hermes-native/artifacts/agent-ui/portable-mcp-lifecycle-743b40c5-2026-12-02T03-26-55-481Z.json`. Five stage screenshots are distinct and visually state-specific. No provider call or installed Hermes profile was used. UCM EV-0203/0204/0205 records these three capabilities; their states remain partial because broader MCP behavior is not complete.

DoofusDock advanced to exact candidate `65d08bd2ccacad68d8473e78f32e37f524809e5f`. Its read-only crosswalk against consumed `9e0c1ef` records 8 changed paths, zero added public declarations, 14 capability rows, no URNE/Debug Bridge changes. Changes are limited to a widget showcase and docs/UCM requirements; there are no public API additions. Hermes has not consumed this candidate; hosted validation is required.

Validation: final-pin package receipt passes, five screenshot hashes are unique, UCM evidence validation follows, and the exact candidate source report is current. The package proves synthetic local stdio management only; provider-backed tool invocation and remaining agent workflows remain open.

### Working revision 449 — exact DoofusDock 03855f5 audit (2026-12-02)

After the `9e0c1ef` promotion and exact-main MCP package acceptance (Hermes `743b40c`), upstream DoofusDock advanced from candidate 65d08bd to `03855f553025d4a0828c117f561caec6cabb9f3b`. A read-only crosswalk against consumed `9e0c1ef5a4af76e26ac51714e721ae2a630f6b3a` records 13 changed paths, no added public declarations, 14 capability rows, no URNE/Debug Bridge source changes. The implementation-relevant changes refine canonical UCM-backed A2UI catalog property/event projection, align the playlist widget identity/schema, and add contract tests; the same revision also adds a demo showcase and documentation/UCM updates. No public declaration was added. No Hermes pin/vendor bytes changed. The candidate requires hosted integration validation and promotion.

The exact-current-pin package receipt remains `apps/hermes-native/artifacts/agent-ui/portable-mcp-lifecycle-743b40c5-2026-12-02T03-26-55-481Z.json`; it proves the same local stdio MCP lifecycle on pin 9e0c1ef only.

### Working revision 450 — exact DoofusDock d49db91 audit (2026-12-02)

A subsequent exact upstream check advanced from `03855f5` to `d49db91d6ee1728224f052ba56adecaa9e5bfae3`. The deterministic read-only crosswalk against consumed `9e0c1ef5a4af76e26ac51714e721ae2a630f6b3a` records 13 changed paths, no added public declarations, 14 capability rows, no URNE/Debug Bridge paths. It covers A2UI catalog projection from canonical UCM widget property/event contracts, PlaylistView identity/schema alignment, contract tests, demo showcase, and documentation updates. No public declaration changed and no URNE/Debug Bridge paths changed. The pin/vendor tree remains on `9e0c1ef`; the hosted workflow will validate its exact current upstream tip before any promotion.

Current package evidence is bound to main `743b40c` and pin `9e0c1ef`: `apps/hermes-native/artifacts/agent-ui/portable-mcp-lifecycle-743b40c5-2026-12-02T03-26-55-481Z.json`.


### Working revision 451 — hosted Linux semantic-scroll regression repair — 2026-12-02

Hosted DoofusDock workflow `46807092364` attempt 2 failed the Hermes automation binary suite at `pointer_drag_reorders_recent_rows_within_date_groups`: the test queried the older date-group handle before the virtualized session list exposed it. The test now scrolls through visible semantic rows in bounded increments until the older drag source, older destination and a recent row are visible. It exercises recent-group reorder, older-group reorder, persistence, and rejection of an older-to-recent drop. Application behavior and DoofusDock pins are unchanged.

Validation: focused Windows regression 1/1; full `hermes-automation` binary suite 17/17; rustfmt check and `git diff --check` pass. Hosted Linux validation remains pending publication. The agent workflow goal remains incomplete: provider-backed chat/tool execution, approvals, skills and plugins still need broader acceptance.


### Working revision 452 — hosted Linux regression passed; DoofusDock b4c2 promoted — 2026-12-02

Main-push workflow `46815370929` passed on `401ef131`, including exact source/UCM/API and URNE audits, formatting, Clippy, full Hermes native integration tests, and vendored framework contracts. It promoted DoofusDock `b4c2b5bc01f13ededfda10ce62f7fde2d74f92be` as Hermes main `6322f223`. The formerly failing `pointer_drag_reorders_recent_rows_within_date_groups` therefore passes on hosted Linux as well as the local Windows suite (17/17).

Immediately after promotion, the read-only pin check found current upstream `6ce8909ce05ea47b60a3d3083387911905f71291`; all current pin/vendor/lock bytes still agree with b4c2b5b, but full candidate audit/promotion is now required before final package acceptance.

### Working revision 453 — expose live approval states in acceptance — 2026-12-02

The live coding acceptance classifier now surfaces approval and clarification counts, and explicit errors, before generic pending-submission waits. This prevents a server-initiated approval from being reported as an indefinite wait. Its self-check passes 12 completion cases and 7 tool-evidence cases. The runner still does not auto-approve. Next: hosted integration of the newly detected 6ce8909 DoofusDock source, exact-pin package rebuild, then a user-visible `Allow once` live acceptance on a disposable TEMP Gateway/profile and a sentinel command scoped to that fixture.


### Working revision 456 — approval harness requires onscreen controls — 2026-12-02

The provider-backed approval attempt exposed a harness defect: UI Automation reported the approval controls while the screenshot showed the permission card clipped below the chat viewport. The runner now requires the exact command and matching decision controls to be wholly onscreen, scrolls the transcript downward before re-reading the tree, and checks that the pending approval count clears after the click. Its no-provider syntax and safety checks pass. The prior command was treated as unapproved and did not execute; it will not be retried. Live approval remains open.

### Working revision 457 — audit exact current DoofusDock tip — 2026-12-02

The exact main tip is `62a9ea1e4d1182273a2470cddd139fc6bc39c2d8`; Hermes main currently consumes `498d8039`. The deterministic source crosswalk found 21 changed paths and 33 new public declarations across UCM catalog discovery, typed data-flow contracts/adapters, application package/runtime APIs, and catalog-aware A2UI rendering. No URNE or Debug Bridge source changes were found; existing vendor copies match the consumed pin. A read-only candidate report is stored at `docs/integration/doofusdock-source-review-62a9.json`. Hosted promotion is the next gate before exact-main package acceptance.
### Working revision 458 — make approval command semantically addressable — 2026-12-02

The approval card now exposes its exact Gateway prompt ID and command in a stable accessible label. The headless live-approval harness matches that label to the same prompt's visible Allow/Deny controls and waits up to 65 seconds for the pinned Gateway response contract before declaring acknowledgement incomplete. No provider-backed command was submitted in this slice.

Validation: focused rendered approval-card test passes; Node syntax and safety self-checks pass; formatting and diff checks pass. Live provider-backed approval remains open.

### Working revision 459 — visible skill completion, approval viewport, and latest Dock audit — 2026-12-02

The focused rendered-composer regression confirms that a Gateway skill completion is exposed accessibly and selecting it inserts /review into the draft without submitting. The approval card reserves transcript viewport space and exposes the exact prompt ID and command accessibly; its long-transcript rendered regression keeps decision controls in view. Both tests pass on Hermes main e307d10c, which consumes DoofusDock c3e2067.

The exact latest DoofusDock candidate 2b75228a1c5e3e7eaeb8819567874fc10ccf90b2 was audited read-only against the consumed pin. Report: apps/hermes-native/docs/integration/doofusdock-source-review-2b752.json (27 changed paths, 6 added and 1 removed public declarations, 14 capability rows, no URNE or Debug Bridge paths). Promotion requires the hosted integration workflow. App launches, navigation, and screenshots are visible by default; use headless app interaction only when the owner directly asks. A visible provider-backed turn in the isolated profile remains blocked because its configured OpenRouter credential was not available to the running process; no provider request or tool ran.

### Working revision 460 — promoted current DoofusDock and reran UI regressions — 2026-12-02

Hosted main-push workflow 46984513258 passed the exact source/API and URNE audits, lockfile refresh, sync tests, formatting, Clippy, full Hermes integration/acceptance suite, and vendored framework contracts. It refreshed the Hermes pin to DoofusDock 54ce0bf993ae48029ffb95c093df69be1e6e293a and promoted Hermes main df128b5f0af5d864931a11108d728ed806101a69. A fresh remote check confirms the package pin, manifests, lockfiles, vendor metadata and source agree with current upstream; update_available=false.

After promotion, both focused rendered UI regressions were rebuilt and passed against the new pin: Gateway skill completion inserts into draft without sending, and approval controls remain in view after a long transcript. The broader agent-workflow goal remains in progress; provider-backed chat, live approval and current-package workflow acceptance remain.

### Working revision 461 — local A2UI widget interaction slice (2026-12-13)

The transcript renderer now accepts A2UI `DataPatch` events into the matching profile/session/message cache, so supported widgets can respond to local value edits while a generated surface is shown. The update is ephemeral and never sent to Hermes tools or persisted. `InvokeCall` events remain blocked with a visible notice until the app connects them to a Hermes permission prompt. Added focused regressions for local data updates and blocked function calls.

Validation: the focused widget tests pass 2/2; the complete A2UI transcript module passes 18/18 with `agent-automation`; `cargo fmt` was applied. An initial test invocation without `agent-automation` failed because the existing feature-gated test modules require optional `egui_kittest`; the feature-enabled rerun passed. This is source-level/headless test evidence only. No live Gateway, native-window, packaged, persistent widget-editing, or arbitrary UI-patch preview/apply/rollback acceptance was performed.

Next: add a rendered headless widget interaction test; then implement an agent-addressable UI patch proposal with owner scoping, diff preview, explicit Apply/Cancel/Rollback, revision checks and audit receipts. Keep tool dispatch and persisted surface state behind independent authorization and restoration gates.


## Working revision 462 — revisioned appearance patch proposal — 2026-12-13

Added a strict `doofus-ui-patch-json` assistant-message schema for bounded compact spacing and widget radius. Complete proposals render a typed review card; incomplete fences remain ordinary visible text and cannot stage an edit. Preview applies transient egui style only. Apply atomically persists the allowlisted user preferences and owner-scoped proposal receipt; Cancel removes preview; Rollback requires the latest matching receipt and its exact applied revision. The transaction does not mutate Dock layout or agent/session state.

Validation: the focused `ui_patch` tests pass 6/6, including complete/incomplete fence handling, schema/range rejection, owner-scoped proposal identity, persistence, stale-revision rejection and reversible apply without Dock revision change. The full locked Hermes Native suite passes 986 library, 17 automation-protocol and 3 launcher tests; formatting, task-ledger validation and diff checks pass. This remains a bounded source/headless implementation. No live agent-generated proposal, native-window interaction, packaged acceptance or active-stream preservation proof exists.

Next: add rendered pointer-interaction coverage for Preview/Apply/Cancel/Rollback, then expose a permission-aware agent-addressable UI inspection/patch command; expand typed scope only with validated framework contracts. Keep CE-04 open until natural-language generation and live-stream/session/draft/receipt preservation are accepted.


## Working revision 463 — rendered UI patch controls — 2026-12-13

Added a rendered egui interaction regression that clicks Preview, Cancel, Apply and Rollback on the UI patch card and verifies each typed action. The value transition uses plain text that renders in the headless fallback font.

Validation: the interaction test passes 1/1; the full locked Hermes Native suite passes 987 library, 17 automation-protocol and 3 launcher tests. Formatting, task-ledger validation and diff checks pass.

Next: expose a permission-aware, owner-scoped agent-addressable UI inspect/patch command; prove unchanged active run/session/draft/tool receipts during live streaming; then continue remaining CE-04 scope and CE-05–07 acceptance.


## Working revision 466 — model-invoked active-chat appearance changes — 2026-12-13

Inspected the exact pinned Hermes contract: `tools/set_theme_tool.py` delivers `theme.apply` to attached viewers for its own active session, and the shared request schema carries `session_id` plus optional `accent`, `mode` and `layout`. The native Gateway now forwards this method to the UI. The app requires the exact active runtime session, profile and connection, rejects replayed requests, and applies only validated appearance values. Supported Dock layout profiles are applied through the canonical Workspace profile transaction and persisted; supported accent swatches/custom hex are contrast-checked, persisted and resolved through the compiled Workbench theme. The request returns the upstream `ValueResult` shape with applied values. This client accepts dark mode only; accent `pink` and other values that fail WCAG AA are rejected. Unsupported input is checked before mutation, and a failed Dock profile commit restores prior preferences/layout where possible.

Validation in progress: focused active-owner/persistence test, actual Gateway server-request forwarding test, theme accent/contrast tests, locked all-target check/tests, formatting, diff and documentation-link checks. Initial compilation exposed a borrow conflict in the existing transcript closure and moving the dynamic theme value; fixed by computing the theme before borrowing the transcript caches and using references. Initial accent coverage also showed Hermes' pink swatch fails the Workbench AA text-contrast gate; the native tool now rejects it and reports only the supported swatches. The first runtime path test confirmed the active call persists cyan + `terminal-deck`, returns exact applied values, and leaves the unsent draft/runtime owner unchanged; unsupported mode and non-active session tests fail closed.

This is source-level model-invoked tool integration, not live provider acceptance. It does not add editable sidebar visibility, model-driven semantic inspect/patch, preview/undo for `theme.apply`, live streaming continuity proof, packaged acceptance, CE-05 runtime widget installation, CE-06 hot-swap or CE-07 reference/release acceptance. Keep CE-04 and P0 open.

Next: run final full-suite and pinned contract validations, publish only the reviewed implementation/evidence, then add model-addressable inspect and reviewable semantic widget patches while preserving run/session/draft/tool receipts. Continue through CE-05–07 without narrowing the acceptance scope.


## Working revision 464 — owner-scoped agent UI patch proposal — 2026-12-13

Registered `propose_ui_patch` as a typed native automation action. The host requires an exact connected active owner (Gateway connection, profile, stored session and runtime session), validates the bounded spacing/radius schema, and stages a transcript review card without applying it. Proposals are isolated per session and rendered only in their owner's active transcript. `state.get` exposes owner and current appearance revision/receipt context while a session is connected; the action remains unavailable for a read-only transcript. Cancel removes the staged proposal; Preview/Apply/Rollback continue to use the existing explicit review transaction.

Validation: focused ownership/state tests pass 2/2, including fail-closed mismatched owner and invalid-value checks and preservation of draft, transcript count, active runtime session, Dock revision and appearance revision. This is native automation protocol evidence only. No model-facing Gateway tool invocation, live stream, package or visual acceptance is claimed.

Next: connect a permission-aware model tool path; add inspect and validated layout/widget actions; verify live run/session/draft/tool-receipt continuity and visible packaged interaction. Keep CE-04 and later P0 milestones open.


## Working revision 465 — begin the mockup-facing visual transition — 2026-12-13

Started visual adaptation during CE-01/CE-03 by replacing the cream/cocoa Workbench recipe and hardcoded shell colors with navy surfaces, cyan user highlights, amber agent accents and rounded 6px chrome. The palette remains compiled through DoofusDock's theme compiler and its contrast assertions pass. Captured the offline 1440×900 source renderer with a source/image/executable hash receipt.

Validation: theme compilation/contrast test passes; 1440×900 automation capture succeeds and its sidecar hashes match. The full locked native suite passes 990 library, 17 automation-protocol and 3 launcher tests. Screenshot evidence is headless and the Gateway is isolated.

Next: implement the compact workspace/model strip, activity rail and right task-panel frame while preserving current routes; populate task/tool/permission/verification cards only from validated runtime sources. Keep visible packaged/reference acceptance open.

## Working revision 467 — validate model-invoked appearance application — 2026-12-13

The CE-04 theme.apply implementation recorded in revision 466 now passes the focused owner/persistence regression and the complete locked Hermes Native all-target suite. The pinned contract was rechecked: set_theme applies appearance to its exact attached active session and returns applied values. The native implementation also checks replay, connection/profile/runtime-session ownership, dark-only mode, Dock layout availability and WCAG AA accent contrast before committing. Runtime theme changes are rendered from the compiled Workbench palette.

Validation complete for this source slice: 995 library tests, 17 automation-protocol tests and 3 launcher tests pass with agent-automation; cargo fmt --check and git diff --check pass. One pre-existing RuntimeDescription::supports dead-code warning remains. This remains source/headless evidence; no live provider, packaged window or reference acceptance is claimed.

Next: add a permission-aware model-addressable inspect/patch workflow that stages the existing review transaction; then verify active-stream ID, draft and tool-receipt continuity and implement declarative runtime widget creation/hot-swap. Keep CE-04 and CE-05–07 open.
## Working revision 468 — add the pinned theme picker request — 2026-12-13

Implemented the pinned Hermes theme.pick lifecycle as a separate waiting server request. It is forwarded through the native Gateway and displayed as a transcript choice card for the exact active session: contrast-valid accent choices or supported built-in/user Dock layouts, plus Cancel. A user choice applies through the existing validated Workbench/Dock path, then responds with the standard picked result; Cancel responds cancelled. The request remains pending until that action, is limited to one per exact owner, and is removed when the matching Gateway request.cancel arrives. Invalid parameters, replay, a duplicate pending request, a stale active owner and an unavailable session are refused without applying a choice.

Validation complete for this source slice: focused picker lifecycle and rendered-control tests pass 3/3; the Gateway forwarding regression passes 1/1; locked all-target tests pass (998 library, 17 automation-protocol and 3 launcher); locked all-target check, cargo fmt --check and git diff --check pass. The pinned contract was inspected directly. A full-app draw attempt could not locate a pane in the synthetic fixture, so rendered controls are verified in the component harness and owner/response lifecycle in app tests; visible packaged interaction is still open. The pre-existing RuntimeDescription::supports warning remains. Doofus Hermes task-list refresh still returns tunnel_client_not_seen; no canonical task-board update is claimed.

Next: make model-generated semantic UI patches stage the existing preview/apply/rollback transaction, prove active-stream continuity, then progress through runtime widget creation, registration and hot-swap. CE-04 and P0 remain open.

## Working revision 469 — retain theme picker after a failed response send — 2026-12-13

The picker previously removed local pending state even when its Gateway writer was unavailable, making it appear resolved although Hermes had not received the picked/cancelled result. Response submission now reports missing/closed Gateway errors to the app. Successful choices retain the picker when Hermes cannot receive the result, and stale-owner cancellation reports when its cancellation result could not be sent. A focused regression verifies that a valid appearance choice applies, the request remains pending, and the user sees the response failure status when the Gateway is unavailable.

Validation: focused `theme_picker` tests passed 4/4; locked serial all-target suite passed 999 library, 17 automation-protocol and 3 launcher tests; locked all-target `cargo check`, `cargo fmt --check` and `git diff --check` passed. The all-target build retains one pre-existing dead-code warning for `RuntimeDescription::supports`.

Next: publish this existing picker slice plus its response-loss correction. Then continue CE-03 live task/evidence cards and CE-04 model-addressable semantic widget inspection/editing with stream continuity. CE-04 and P0 remain open.

## Working revision 470 — expand real tool results in the Task Manager — 2026-12-13

The Task Manager activity projection now matches a tool result back to its `tool_call_id`, uses its persisted result summary/details, and lets the user expand a collapsed, bounded result disclosure without duplicating or exposing tool arguments. When a matching terminal result carries a nonzero `exit_code`, that result settles the activity row as failed even if the preceding tool-call record still said running. Rows with no result remain pending/status-unavailable rather than being treated as successful. This is selected-session transcript evidence only and does not represent Doofus plan progress or measured duration.

Validation: focused Task Manager projection/rendered disclosure tests passed 4/4; locked serial all-target tests passed 1001 library, 17 automation-protocol and 3 launcher tests; `cargo fmt --check` and `git diff --check` passed. The build retains one pre-existing `RuntimeDescription::supports` dead-code warning.

Next: bind the panel to the canonical Hermes-Doofus plan/evidence source when the authenticated bridge is available, then add verified durations and requirement-linked verification cards. Preserve CE-03 as in progress and P0 as open.

## Working revision 471 — verify Task Manager disclosure input — 2026-12-13

Extracted the result disclosure renderer into a testable shared function used directly by the Task Manager. A rendered interaction regression checks that the result starts collapsed, clicks its accessible header, and observes the disclosure body become open. This strengthens headless pointer evidence for the feature; it does not replace visible packaged Windows acceptance.

Validation: disclosure click test passed; locked serial all-target suite passed 1002 library, 17 automation-protocol and 3 launcher tests; `cargo fmt --check` and `git diff --check` passed. One pre-existing `RuntimeDescription::supports` dead-code warning remains.

Next: continue with canonical task/evidence data integration and mockup-backed verification cards when the Hermes bridge is available. Keep CE-03 and P0 open.

## Working revision 472 — expose reasoning control in the compact shell — 2026-12-13

The mockup-facing workspace bar now opens the existing owner-scoped model/reasoning picker for an active session or new chat. It disables the control when the selected model reports no reasoning support and exposes an accessible unavailable label. This brings the shell one interaction closer to the reference while reusing the existing picker and session policy path.

Validation: focused bar interaction tests passed 2/2; locked serial all-target tests passed 1004 library, 17 automation-protocol and 3 launcher tests. `cargo fmt --check` and `git diff --check` are pending the documentation and publication pass. One pre-existing `RuntimeDescription::supports` dead-code warning remains.

Next: continue adding real-source task/evidence and permission cards to the mockup-facing shell; keep CE-01/03 and P0 open pending full acceptance.

## Working revision 473 — summarize observed command outcomes — 2026-12-13

The Task Manager now derives a compact command-results summary from selected-session terminal tool calls. It counts only matching terminal results and keeps explicit exit 0, nonzero exit, tool error, missing exit outcome, and pending result states separate. The card states that observed process outcomes do not certify task requirements; canonical task progress remains unavailable until the authenticated Hermes-Doofus source is connected.

Validation: focused outcome aggregation test passed; rendered Task Manager test confirms the count appears beside an observed failed command. Locked serial all-target tests passed 1005 library, 17 automation-protocol and 3 launcher tests. Bridge health/list calls returned `tunnel_client_not_seen`; no canonical task or requirement evidence was read or claimed. One pre-existing `RuntimeDescription::supports` dead-code warning remains.

Next: connect the authenticated canonical task/plan/evidence source when it is available, then bind requirement-backed verification to real receipts. Keep CE-03 and P0 open.

## Working revision 474 — reviewable Task Manager width patch — 2026-12-13

Extended the existing owner-scoped `doofus-ui-patch-json` review proposal with optional `task_panel_width_px` from 220 to 480 px. The preview changes the wide shell's right Task Manager width; apply persists the preference with the existing revisioned receipt, and rollback restores its prior width. Omitting the field retains any current width. Existing preferences/proposals without it remain compatible, and invalid persisted values fall back to 280 px. The narrow breakpoint continues to hide the panel. The Dock document, session, run, draft and tool receipts are not mutated by this preference transaction.

Validation: focused layout/persistence, omission-preservation, legacy-deserialization, width calculation, rendered-card Preview/Apply/Cancel/Rollback, catalog-schema and exact-owner tests passed. Locked serial all-target tests passed 1008 library, 17 automation-protocol and 3 launcher tests; `cargo fmt --check` and `git diff --check` passed. One pre-existing `RuntimeDescription::supports` dead-code warning remains.

Next: complete full-suite validation, then continue semantic widget inspection/patch authorization and CE-05 runtime component creation. Keep CE-04 and P0 open.

## Working revision 475 — route transcript widgets through the shared A2UI host — 2026-12-13

Replaced the transcript cache's bare A2UI adapter with DoofusDock's `A2uiHostSession`. Incremental assistant-stream parsing still applies messages directly to the adapter so transcript-created Dock operations remain discarded. User widget data updates and the exact `doofus.propose-ui-patch` renderer action now use `dispatch_widget_events`; the host must return the matching action ID and allowlisted function before the native code validates the literal patch and current chat owner. Other widget functions remain blocked.

Validation: focused A2UI tests passed 23/23, including the rendered proposal-button flow, transcript-local data update, and blocked non-allowlisted call. This is source/headless integration only. It does not add model Gateway tools, general widget inspect/patch, persistent user-edited surfaces, active-stream continuity or packaged acceptance.

Next: expose an actual permission-aware model-addressable inspect/patch route backed by the canonical framework APIs; then validate live turn continuity and continue CE-05 compiler/install work. Keep CE-04 and P0 in progress.

## Working revision 476 — add reviewed accent presets to UI patches — 2026-12-13

Extended the existing owner-scoped UI patch proposal with optional, contrast-checked accent presets (`theme`, `mono`, `green`, `cyan`, `nous`, `violet`, `red`, `orange`). Preview resolves the selected preset through the existing Workbench theme compiler; Apply persists it with the same revisioned preference transaction, and Rollback restores the prior choice. Omitted accent preserves the current value and legacy preferences remain compatible. A later direct accent selection clears the patch override and advances the patch revision so an older rollback cannot overwrite the newer explicit choice.

Validation: focused UI patch tests passed 14/14; direct accent supersession, action catalog schema and theme palette tests passed. The locked serial all-target suite passed 1010 library, 17 automation-protocol and 3 launcher tests. `cargo check --locked -p hermes-native --all-targets --features agent-automation` and `cargo fmt --all -- --check` passed; only the pre-existing unused `RuntimeDescription::supports` warning remains. This is source/headless evidence; live agent edit and stream-continuity acceptance remain open.

Next: continue the permission-aware model-addressable inspect/patch route and demonstrate live turn continuity; then progress to CE-05 runtime widget creation and CE-06 hot-swap. Keep CE-04 and P0 open.
## Working revision 477 — make the mockup activity rail reviewable — 2026-12-13

Extended the owner-scoped `doofus-ui-patch-json` schema with optional `activity_rail_visible`. Preview changes the compact chat shell's left activity rail, while Apply/Rollback persist and restore the value through the existing revisioned appearance transaction. Omission preserves the currently saved setting; preferences and proposals predating the field remain compatible, with the rail visible by default. The top toolbar remains available as a recovery/navigation path when the rail is hidden.

Validation: locked serial all-target suite passed 1010 library, 17 automation-protocol and 3 launcher tests; the focused rendered review-card regression passed 1/1; cargo check, rustfmt check and git diff check passed. The first full run caught a missing-font glyph in the new arrow separator and a default-rail disclosure assertion; replaced the glyph with plain text and made the default visible state explicit, then the focused test and full suite passed. This does not add a new Gateway model tool or prove a live model-driven patch during streaming; CE-04/P0 remain open.

Next: implement the permission-aware model-addressable semantic inspect/patch route and prove session/run/draft/tool-receipt continuity; then proceed to CE-05 widget creation and CE-06 hot-swap.