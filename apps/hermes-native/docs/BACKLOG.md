# Immediate release critical path (updated 2026-12-01)

**Slash/Agent Plugin follow-up:** sessionless slash RPCs now follow the pinned Gateway contract and focused Rust actor tests pass. The pinned runtime lists the enabled portable plugin skill through `commands.catalog` and `complete.slash` without inference. A focused rendered-composer regression now routes a mocked Gateway completion event into the visible skill row, inserts it without sending, and checks the active composer. It does not exercise a live Gateway-to-viewport probe. A visible run against the isolated pinned Gateway loaded slash commands and Skills and inserted /humanizer into the draft without sending. Verify this again on the exact current published package.

1. **Live model response — verified:** a visible Hermes Native chat used the configured OpenRouter DeepSeek Flash model and returned the exact `OPENROUTER_OK` response. The isolated Gateway received the dedicated key through process environment only. Broader provider reliability remains open.
2. **Tool workflow — current-main provider-backed coding verified:** the portable package from main commit `44b1ec7075aed61e701b8a9dcce85bfd7ad88f03` read both complete fixture files before patching only isolated `calc.py`, preserved `test_calc.py`, rendered named tool cards, and passed all four tests. The saved transcript confirms the exact read → patch → terminal sequence; the post-patch read is inspection. Remaining gates include streaming-progress behavior, other tool families, authenticated remote Gateway behavior, and source-paired acceptance.
3. **Session resume and prompts — package checks pass, live service remains open:** the same saved session restored through a portable package before and after a cold restart of its disposable Gateway. A packaged loopback mock Gateway also verified approval and clarification replay across disconnects with the same request IDs and fresh user confirmation. Authenticated live Gateway behavior, broader in-flight recovery and source-paired acceptance remain open.
4. **Project context and artifacts:** verify working directory, file/image attachment handling, terminal/file/artifact access in the same workflow.
5. **Reliability/release:** verify in-flight and concurrent session recovery, then cold-launch the Windows package and complete a provider-backed coding task through it. Current-package offline UI navigation and completed-session cold Gateway restart/resume now pass.
6. **Skills UI — prior snapshot evidence only:** an earlier live build loaded 38 installed Skills and applied the text-only `humanizer` Skill. That evidence predates the current pinned DoofusDock package; current-build Skills listing, toggle, install/update and invocation remain open.
7. **Fresh-session model options — live verified:** both model-options flows loaded two providers; OpenRouter DeepSeek Flash was selected and returned a response. The native active-session picker and revision/generation-fenced `session.mutate` path are implemented; rendered test verifies model update, refusal, explicit confirmation, and preservation of draft/attachment. Live provider-backed packaged acceptance remains open; the separate local-default session alias/duplicate-row issue was later resolved in a disposable profile.

Earlier live coding runs remain successful evidence. The 2026-11-29 package-backed retry did not reach the model: OpenRouter rejected the process-bound credential with HTTP 401, leaving the transcript empty and fixture unchanged; no credential was inspected or retried. The current `31caf02` Windows x64 package has a source-qualified manifest, all four payload hashes verified, 11 headless UI routes verified, and package-backed 9-message session restoration verified before and after a cold restart. A visible cold launch, provider-backed tool turn through this package, and remaining live approval/Skills/plugin/MCP workflows remain release gates. Detailed capabilities and acceptance live in [DELIVERY_OBJECTIVE.md](DELIVERY_OBJECTIVE.md).

## Active follow-on workstream — Doofus Host Integration (2026-12-02)

**Begin read-only research now; preserve the immediate release critical path above.** Owner direction is to integrate the original Hermes-Doofus functionality and heterogeneous multi-agent research into the native Rust host, with minimum necessary Python. The authoritative dependency-ordered queue DHI-00 through DHI-13, local repository discovery instructions, research deliverables and acceptance gates are in [Doofus Host Integration](../../../docs/DOOFUS_HOST_INTEGRATION.md#ordered-delivery-queue--codex-and-subsequent-providers-2026-12-02). Codex should read that queue at startup and reconcile with the current task ledger/lease before selecting work.

- [ ] DHI-01: local source discovery, full legacy/native/Dock crosswalk (including original 66 excluded rows and newer capabilities).
- [ ] DHI-02: primary-source protocol/library/security/provenance research and reproducible version probes; preserve source evidence and benchmark design.
- [ ] DHI-03: canonical authority/migration contracts and regression fixtures.
- [ ] DHI-04–06: after applicable release gates, Hermes adapter seam, Rust Truth Layer vertical slice, security/Vault/early provenance foundation.
- [ ] DHI-07–09: Codex then Antigravity/Gemini adapters, legacy planner/MATC, memory/capability reuse and full attribution.
- [ ] DHI-10–11: durable isolated parallelism, dependency-aware routing, bounded recursive delegation and URNE inspection.
- [ ] DHI-12–13: further adapters/remote peers, optional scripting integrations and verified host cutover.

**Ecosystem integration gate:** every DHI slice must satisfy the [ecosystem-native integration invariant](../../../docs/DOOFUS_HOST_INTEGRATION.md#ecosystem-native-integration-invariant-owner-direction-2026-12-02), including canonical ownership, applicable UCM/URNE/UDE/UTE/UWS/A2UI and shared lifecycle/permission/evidence integration, upstream coordination and end-to-end cross-system acceptance. No bolted-on feature silos; compilation alone is not integration. These IDs are backlog work packages, not claims of existing ledger entries or accepted execution plans. Maintain evidence, Doofus Rules, existing native release and framework promotion gates. Rust-first, not Rust-only: Python is optional for scripts/skills/external backends; dedicated Python infrastructure is low priority. No source changes to sibling repositories without separate authorization.

## Terminal slice — local implementation, partial acceptance

The existing Dock Terminal pane now exposes a configurable working folder and explicit **Start local shell** action. It runs a local `portable-pty` process independently of the Hermes Gateway, displays a bounded VT screen, accepts complete command lines, supports resize, Ctrl+C, and Stop, and never launches merely because the pane was rendered. The separate Hermes **Agent output** section stays collapsed by default; opening it reveals each process output viewer immediately. Windows tests cover command output, query-response handling, resize, and clean exit. This is line-oriented; full key-by-key terminal input, full-screen TUI behavior, packaged-app interaction, and pinned-source acceptance remain open.

## Deferred until after first usable release

Electron Desktop plugin compatibility, comprehensive native Desktop plugin hosting, advanced delegated-worker UI, voice, pixel parity, exhaustive edge cases, unrelated Desktop administration, visual polish, and formal acceptance for every historical requirement stay deferred unless a demonstrated dependency blocks a release workflow. Hermes backend plugins and MCP integrations remain in the immediate scope.

# Hermes Native parity backlog

The pinned source inventory is downloaded Hermes snapshot 8783054ef6cbafd86f10892241436862c1171a66. The preserved research package has 499 stock Desktop rows and 66 excluded Hermes-Doofus rows. The current milestone is a first usable agent-workflow version: model/provider connection, chat and prompt lifecycle, tool execution/progress/results and approvals, skills, plugins/MCP, plus supporting context and attachments. It is not a full Hermes Desktop replica; pixel matching and unrelated administration are deferred. Doofus Hermes follows the agent-focused milestone.

**Historical DoofusDock baseline (2026-11-24):** Cargo pinned `robertheadley/doofusdock@f23ed02a99c7f8c57f83164d98feadb17cc4ed87`; the historical refresh decision was superseded by the operator’s later request to keep future work on the latest DoofusDock source.

**DoofusDock baseline before 2026-11-30 refresh:** Active Hermes Native, preserved rev1 manifests/lockfiles, and all four vendored packages were pinned at `197d1ffdcc18b8667aafbf64718fdc1b94276253`. The isolated candidate is now refreshed to `7db517938841b55216a5f4fab669d21667cf7c48`; local Hermes, rev1 and vendored validation passed, and the main workflow run `46377848744` verified private-source access, pin/vendor audit, UCM/public API diff, URNE diff and sync tests. That hosted run was a no-update audit, so update-specific build/test/promotion steps were correctly skipped. The source capability crosswalk is in [doofusdock-status.json](integration/doofusdock-status.json). Daily/manual GitHub integration is active; it requires `DOOFUSDOCK_READ_KEY` and promotes only a passing isolated candidate. The current `31caf02` package passed headless UI navigation and completed-session cold Gateway resume; visible launch and provider-backed package acceptance remain open.


PAR-0064 now displays a dedicated `agent_init_failed` recovery card and opens the current chat's model picker. The Retry action remains separately controlled by Hermes' `retryable` flag. `payload_too_large` now offers current-session context compression plus a new-session fallback; `ssl_cert_verification` opens the pinned TLS setup guide; `format_error` offers model selection or a new session; and `upstream_blocked` opens the current chat model picker. Provider API-key editing and OAuth reauthentication still lack a native provider-secret API.

**Portable agent continuity:** `.doofus/` now holds versioned, validated checkpoint, task-ledger and append-only event records. `tools/doofus_task.py` provides status/progress, explicit task ownership, recipient handoff preview/resume, checkpoint, process/external-operation record updates, and uncertain-write/worktree reconciliation. Unknown or running process/operation records are visible for takeover reconciliation and persist through handoff. The CLI does not discover provider processes automatically. Handoffs narrow authorization scope and do not infer user approval. Local state is initialized for this checkout; the current Codex lease remains active. See the repository [handoff guide](../../../docs/AGENT_HANDOFF.md).

## Current user goal — first usable agent workflow (2026-11-20)

PAR-0053's deep-rewind confirmation now has rendered headless evidence: a deep-cut Send action stays disabled before consent, becomes available only after explicit checkbox consent and edited text, and existing request tests prove the confirmed Gateway truncation. Live Gateway, packaged Windows and formal source-paired acceptance remain open. PAR-0066 now has a real local PTY and selectable output that can be appended to the unsent chat draft. The Terminal Dock also has a collapsed-by-default Agent output section that loads bounded `process.list` snapshots on expansion, refreshes every five seconds, and merges them with session-scoped Hermes background-process streams. Authenticated live Gateway, packaged Windows, and formal source-paired acceptance remain open.

PAR-0059 now routes pinned `background.complete` payloads into the originating transcript as a persistent system row; empty text is suppressed, task-ID repeats are ignored, profile/session ownership is fenced, and late completion after Stop remains visible. `cron.changed` is only a refresh signal and `subagent.complete` is temporary status in the pinned source, so cron history and persistent subagent completion rows are not claimed. Headless tests pass; live Gateway, packaged Windows and formal source-paired acceptance remain open.

PAR-0055 now records transcript scroll state as bottom intent or a per-session distance from the bottom, keyed through the existing profile/connection/session identity. Headless coverage verifies owner isolation, offset restore, bottom tolerance and extent transformation. This is partial only: state is in-process, and history-prepend anchoring, restart persistence, physical Windows input, live Gateway, packaged Windows and formal source-paired acceptance remain open.

PAR-0056 now includes local mutation-triggered index invalidation and viewport-aware active-prompt markers. A successful prompt admission marks the matching session/profile history stale; the collapsed index refreshes once while preserving old rows, then replaces them from the fresh first page. The loaded transcript and indexed history mark the prompt at the reader's viewport as “Current,” with the last prompt selected while following the bottom. Explicit refresh and manual paging remain available. Time-based expiry and changes made by another client are not detected automatically. Authenticated live Gateway, packaged Windows, physical input and formal source-paired acceptance remain open.

### PAR-0056 around-row history window — 2026-11-22

The native client now uses Hermes' pinned bounded around-row route for unloaded prompt navigation. It preserves the existing prompt timeline and manual older-message controls, validates owner and row bounds, and prevents a stale connection response from replacing the visible chat. Successful prompt admission now invalidates the matching metadata index, and the index refresh preserves old rows until a fresh first page replaces them. A viewport rule identifies the active transcript prompt and marks matching loaded/index entries as Current. Headless regressions cover invalidation owner matching, refresh replacement and viewport selection. Local transcript, timeline, and around-row reads now use their attached native HTTP ticket as the profile boundary instead of sending the local home path as a profile name; remote logical profile selectors remain explicit. Authenticated live Gateway, packaged Windows, physical input, time-based expiry, cross-client changes and source-paired acceptance remain open.

PAR-0045 now renders pinned `inline_diff`/`diff` payloads in an accessible, bounded Changes disclosure independent of result summaries. Added/removed lines are styled separately, tool completion errors and explicit successes are preserved with success precedence, and unknown outcomes remain `complete`; headless regressions pass. Live Gateway, packaged Windows, and formal source-paired acceptance remain open.

The user wants a first usable, verified native UI for the features directly related to using Hermes as an agent: model/provider connection, chat and prompt lifecycle, tool execution/progress/results and approvals, skills, plugins/MCP, and necessary context/attachments. The pinned downloaded source is the behavior reference. This is not a full UI replica; visual presentation can be changed after these workflows work. The 176-row [chat/tool scope](status/CHAT_TOOL_SCOPE.csv) and generated [progress](status/CHAT_TOOL_PROGRESS.csv) remain the detailed feature ledger, while the 499-row source matrix remains a reference inventory rather than a whole-desktop acceptance gate. Current evidence state is 1 implemented, 111 partial, 1 not implemented and 63 unknown; 113/176 have mapped evidence, and all 176 remain without live-runtime verification or source-paired acceptance. These figures are evidence coverage, not overall completion. PAR-0054 now adds per-session transcript bottom-follow and reader-offset preservation through egui stick-to-bottom state; headless state coverage proves follow, pause and re-lock, while physical Windows input, live Gateway streaming and formal acceptance remain open. PAR-0039 safely dispatches HTTP(S)/mailto Markdown links, keeps heading anchors in the transcript, and opens project-contained local files in DoofusDock's preview pane only for a positively matched local session; remote filesystem previews, audio/video players, broader Markdown media/directive behavior, and live/packaged/source-paired acceptance remain open. PAR-0036–0038 record existing Markdown, list/table and fenced-code rendering with headless evidence. PAR-0049 now recovers Stop from a stale runtime ID by resuming the matching stored session without replay and retrying interrupt once with fresh generation ownership; live Gateway, packaged Windows and source-paired acceptance remain open. Previously implemented or partially functional work that supports this goal is preserved; new work should build on it rather than remove it.

Scope includes chat/session lifecycle, composer/transcript and streaming behavior, chat tool calls/results and blocking approval/clarification, delegated work surfaced to chat, model/reasoning controls, skill and toolset browsing/install/configuration, MCP tool integrations, plugin permissions and lifecycle/contributions, voice input, session history search/export, and required Gateway ownership/safety. Standalone Files, Terminal, Review, Messaging, Scheduled Jobs, broad model catalog/quota, maintenance, layout-profile, and unrelated administration workflows are out unless a scoped chat/tool requirement depends on them. Hermes remains authoritative for runtime and tool execution. Doofus Hermes is sequenced after scoped parity.

Current chat slice: PAR-0046 reasoning disclosure now includes a profile-scoped Chat · Behavior control that loads and saves `display.show_reasoning`; drafts apply only after a matching Gateway save receipt. PAR-0047 Simple-mode collapse and PAR-0048 session token/context usage also have headless implementation evidence. These remain partial pending authenticated live Gateway behavior, packaged Windows interaction, and pinned-source acceptance.

PAR-0052 adds an accessible Regenerate answer action to assistant messages only when the nearest prior user prompt has a unique positive durable row ID. The prompt is read-only; deep truncation requires confirmation; the active composer remains intact; transcript survivor IDs are rebound only from Gateway receipts, with missing mappings dropping stale IDs. Live Gateway, packaged Windows and pinned acceptance remain open. PAR-0051 prior-message editing now has stable positive `row_id` targeting, a separate dialog, active-composer draft/file preservation, new image/file uploads within the edit dialog, deep-cut consent, owner/target/later-turn revalidation, and native `prompt.submit` truncation parameters. For admitted active turns it first waits for the owner-scoped interrupt receipt; a definitive Gateway busy 4009 refusal now causes one owner-scoped interrupt and one bounded retry. If prompt submission is explicitly refused because the runtime session ID is stale, native resumes the exact stored session and retries the unchanged truncating payload once after a connection/profile/owner-fenced rebind; wrong-owner recovery fails closed. Unknown interrupt or edit outcomes do not auto-replay destructive work. Local history changes only after Gateway admission, and refusal restores the edit without overwriting the current composer. The pinned source confirms edits replace the old message with text, dropping its old attachments; native matches and allows replacement files to be staged separately. Remaining: live Gateway behavior, packaged Windows picker/drop behavior, and fixed-source acceptance. Rendered, staged-upload, stale-plan, interrupt order, busy/stale-runtime retry, wrong-owner no-retry, uncertain/no-send, refusal-preservation, submit-routing and payload tests pass. See PLAN.md Revisions 298–304.

**Status snapshot (2026-11-22):** pinned-source acceptance is 0/499. The broad evidence overlay records 6 implemented locally, 103 partial, 1 explicitly not implemented, and 389 unknown; 110/499 requirements have mapped evidence, which is evidence coverage rather than product completion. All 499 source-pair states remain pending. The scoped chat/tool ledger has 1 implemented, 73 partial, 1 not implemented and 101 unknown; 75/176 have mapped evidence. Live-runtime verification and source-paired acceptance remain 0/176. No weighted overall completion percentage or reliable ETA is available. PAR-0002 has a child-process launch and isolated layout; PAR-0010 has a guarded active-session move action. PAR-0011 has profile-fenced session refresh, project trees, discovery settings/local and remote scan paths, and a forced post-scan tree refresh in headless coverage. PAR-0007/0008 now record existing split/zone-drop behavior as partial, with source-radial geometry matched; whole-zone targeting, multi-zone drag, strip insertion, physical Windows interaction and source-paired acceptance remain open. Narrow overlays now include Sessions, Files, Review and Bots. Bots has a read-only active-profile `profiles.list` roster, stale-response fencing and transient narrow reveal. The typed agent action accepts `chat-sidebar`, `file-browser` and `bots`. Conditional Bot Mode lifecycle, boot-time dock enforcement, remote agent-union rows, management surfaces, exact zone geometry, physical Windows interaction and paired visuals remain open. See [COMPLETION_OVERVIEW.md](COMPLETION_OVERVIEW.md) and [IMPLEMENTATION_PROGRESS.csv](status/IMPLEMENTATION_PROGRESS.csv). The structural crosswalk at [REQUIREMENT_CROSSWALK.csv](status/REQUIREMENT_CROSSWALK.csv) explains why the 491-row supplemental validator is not the denominator. No weighted overall percentage is published.

The child process launcher carries the active route/profile, isolates each window's Dock layout/preferences, and shares Hermes credential storage. The active session can be queued for a new child window when it has no unsent draft or active response; the source tab closes only after a valid first-frame receipt and a fresh idle/draft check. Float round-trip parsing preserves source split-weight checksums across reload. Physical Windows launch/move and child close/reopen remain open. PAR-0011 handles backend `sessions.changed`, emits local opaque event hints after matching changes and refreshes active/open profile-owned transcripts using the canonical gateway path. Headless tests cover list coalescing, profile collisions, stale result fencing, pane closure and busy suppression. Physical peer IPC, project-tree/reconnect behavior and source-paired acceptance remain open.

PAR-0076 now has source-shaped date grouping and profile-scoped manual order within each group. Headless egui pointer coverage verifies a persisted same-group reorder, rejects a cross-group drop, and protects against a concurrent saved-order update. Source-paired Windows visuals/physical input and authenticated gateway acceptance remain pending.

PAR-0078 now has the source's 12-swatch Appearance submenu, row color markers, atomic local override persistence keyed by the session's durable `_lineage_root_id`, clear action, bounded palette validation, and end-to-end headless menu interaction coverage. Profile-scoped `projects.tree` ownership/color lookup now provides the inherited fallback under the local override. It remains pending because source-paired Windows/live evidence is absent.

### PAR-0085 — Display session profile and Gateway — 2026-11-24

The active chat now shows the session's owning profile, exact current Gateway connection label, and attached/negotiating/offline/identity-mismatch state in a dedicated row below the main toolbar. The view derives labels from the active connection owner and negotiated runtime; it does not substitute the workspace connection picker or send a request. Headless rendering, AccessKit-name, and offline/negotiating/mismatch tests pass. Authenticated live Gateway behavior, packaged Windows acceptance, and formal source-paired review remain open, so the capability stays partial.

- [ ] Complete first-run bootstrap parity: source-style setup choice is rendered after failed initial gateway discovery. Remote discovery and exact-payload token/OAuth tests gate Apply. Apply persists the URL and DPAPI-protected credential, starts authenticated WebSocket attachment, and loads runtime identity and sessions; startup loads saved credentials. Implemented remote HTTP coverage includes session/history/search/capability reads plus session metadata and toolset writes. Still open: remaining remote APIs, live-service verification, legacy/password-provider embedded login, and local Hermes installer/startup/cancel/recovery. Source-paired acceptance remains open and PAR-0001 remains pending.

## Stage 1 — exact native shell
- [ ] Complete source command-palette parity (PAR-0025): native Ctrl/Cmd+K/P HUD, query and keyboard selection are implemented for a bounded set of registered app actions. The nine native-supported Go to routes now follow pinned source order and are verified through shared route actions. Missing source/contributed actions, settings search context, new-window context, matched visuals and physical-keyboard proof keep the row pending. Query ranking mirrors the pinned source score tiers and AND semantics. Search now refreshes the source-shaped first 200 active records across all profiles plus archived records, and includes direct session-ID jumps. Connection-scoped pin order now persists across restart/profile changes and drives both sidebar Pins and palette Pinned ordering; an accessible drag handle reorders sidebar pins while retaining unresolved IDs. Exact source connection-key mapping, source-contributed groups, settings context, matched visuals and physical-key proof remain open.

- [x] Implement source Advanced Default geometry, Basic, Focus, Terminal Deck, Quad and Sidebar left/right trees through `WorkspaceProfile`.
- [x] Implement independent Simple/Advanced selection and shadowed optional-pane visibility policy.
- [x] Bundle JetBrains Mono and Fira Code with OFL 1.1 texts, source versions and archive hashes; use the pinned Hermes platform UI face for proportional UI text and JetBrains Mono first for monospace surfaces.
- [ ] Match the source titlebar, sidebar controls, tabs, welcome/setup content, status bar, dialogs, fonts/icons, hover/focus and native window behavior at matched viewport and DPI.
- [x] Add route classification for new chat, sessions, reserved workspace routes, overlays and registered contributed routes; keep query/hash out of route matching.
- [ ] Implement source route content and all overlay workflows. Capabilities has source-style Skills/Plugins/Connectors/Toolsets tabs, searchable Skills/Toolsets reads, and Toolsets enable/disable through a shared UI/agent action with receipt validation and rollback; local HTTP fixtures pass. Plugins fetch the source public catalog off-thread, merge profile-installed Agent Plugins into matching catalog entries and append installed-only rows, show 60-row pages, search/select details, and provide tier/category/tag, installed/update filters plus source-order stars and date sorts. The typed refresh action returns bounded diagnostics; the live isolated UI loaded 2,378 entries. The installed inventory supports profile-scoped toggle and confirmed user/git uninstall. Uninstalled curated entries now use a shared UI/agent action with source inspection, explicit commit review and profile/pin-scoped install receipt; desktop halves, scan-finding force review, catalog updates and custom repositories remain open. Connector reads and source-style grouping/search use the profile-bound gateway actor. Local WebSocket and AccessKit fixtures pass. Desktop plugin runtime/settings, connector sign-in, local MCP reconciliation, tools/policy editors, hosted-account operations, live profile behavior, and source-paired visuals remain incomplete. Messaging now has a profile-scoped channel inventory/status/search/selection slice with loading, offline, error and retry states, confirmed enable/disable, and metadata-driven configuration save/clear with profile-correlated receipts and schema refresh. Pairing inventory, pending approval, approved-user revocation with confirmation, profile scope, and pending badges are implemented; Telegram QR onboarding and restart execution are implemented; bot management and source-paired acceptance remain open. Artifacts support connected session indexing, search/type filters, remote file download and bounded image previews; source-paired acceptance remains open. Overlays still have only a generic modal shell.
- [x] Persist canonical layout via `LayoutStore`; persist bounded UI preferences separately with a validated temp-file replacement.
- [x] Implement user and agent titlebar drag/drop: center targets create reachable, accessible tabs; edge targets split through revision-checked DockingService transactions; headless fixtures exercise actual pointer events, canonical tab selection, persisted center drops and an edge split.
- [x] Add accessible DoofusDock split resize handles; preview adjacent weights during pointer movement, clamp each adjacent side to at least 5% of the pair, and commit one canonical `ResizeSplit` transaction on release. Feature protocol test verifies pointer-driven weight change and persisted layout state.
- [x] Add semantic pointer dragging for same-group DoofusDock tab reorder through canonical `ReorderPanel`; test tab order, active selection and revision persistence with the isolated agent UI protocol.
- [x] Implement fixed-source `Ctrl+Tab` / `Ctrl+Shift+Tab` and `Ctrl+PageDown` / `Ctrl+PageUp` cycling through the hovered/focused/workspace ladder, with wraparound and agent keypress coverage. When no eligible strip exists, quickly jump to the next/previous profile-scoped recent session; holding the chord reveals a top-center switcher after 220 ms, repeated chords move its highlight, Ctrl release commits, and Escape/click-away dismiss it. Opening sessions appends to the existing workspace tab group and normalizes legacy nested session tabs. Physical Windows focus/keyboard acceptance remains open.
- [x] Preserve the panel-docking drag when a tab drag is released outside its own tab strip; cover the handoff state with an app-level regression test.
- [ ] Verify native-host docking, resize, tab reorder, save/restore, pinned tabs, narrow-width overflow and keyboard/accessibility behavior.

The first shell passed compile and two layout-policy tests and was opened on Windows. A manual Simple → Advanced round trip and Files reveal/hide check passed. The route slice adds four route-classification tests. These checks cover shell contracts only; they do not count as visual parity receipts. The upstream source preview later displayed its backend-start timeout recovery dialog, so its initial setup screen needs to be recaptured in a fresh isolated profile for paired evidence.

- [x] Add the canonical dynamic session-pane layout foundation: stable profile-scoped IDs, validated panel metadata, AddPanel/SelectTab/ClosePanel transactions, profile-switch preservation, and close/reopen persistence. This is not yet connected to UI controls or per-session chat rendering.
- [x] Add profile+stored-session keyed in-memory chat views that retain draft/transcript/page/runtime state when routes switch, hydrate on resume, and route uniquely identified background message/tool events to the hidden session. Bound the idle cache and protect active work. Durable view cache and scroll-state persistence remain open.

- [ ] Complete source-faithful session-pane behavior in the canonical DoofusDock layout tree. Dynamic panes now render profile-keyed transcript, composer, history action, and visible approval/clarify state; existing/deep-linked sessions front canonical tiles; blank sessions create an unlisted tile; admitted first prompts list the session; DoofusDock close controls preserve background Hermes work and confirm active closes. Headless pane, profile-collision, background-receipt and close-policy tests pass. `Ctrl+W`/`close_active_tab` closes the selected busy tile through confirmation, promotes the next open pane into primary, or resets an occupied primary chat to a fresh draft; profile identity is retained. New session reuses only an untouched primary draft or a known idle, empty, unlisted same-profile tile; edited drafts remain. Resume results are correlated and errors render with tile-local Retry even when cached history exists, while stale results are ignored. See PLAN.md revisions 50–54. Still open: Bot Mode owner-route and attachment-aware draft behavior, durable per-pane scroll and pending state, full hover/focus precedence and tool-tab handoff, narrow overflow, authoritative not-found/removal recovery, live gateway and source-paired Windows acceptance. Session-tab context menus now expose Close tab, Close others, Close tabs to the right and Close all through an exact-source vendored DoofusDock renderer hook; workspace remains protected and closes only session tiles. The agent can open that same menu via `actions.right_click`. The current headless fixture is `artifacts/agent-ui/session-pane-resume-error-20261115.png`; it does not depict the error state. Ctrl+W now targets a session tile in a hovered or last-clicked eligible Dock tab group before falling back to the workspace; generic tool-tab close and keyboard focus traversal remain open.
## Stage 2 — gateway and core UI

- [ ] PAR-0083 is partially implemented: the Sessions row menu lists only same-profile project roots and excludes the current project, no-project bucket and rootless choices. It calls pinned `session.workspace.move`; matching confirmed receipts update that row and refresh project grouping, while busy/denied/stale/unknown failures leave rows unchanged with no automatic retry. Gateway contract, target filtering and UI owner/failure fixtures pass. Still required: authenticated live Gateway, packaged Windows interaction and formal pinned-source acceptance.

- [ ] PAR-0084 is partially implemented: active chat can change its working directory through profile/session/connection-scoped `session.cwd.set`; known-busy sessions are blocked, local folder browsing is limited to loopback, remote sessions accept host paths, and cwd/branch update only after a validated Hermes receipt. Full locked tests and headless screenshot pass. Still required: authenticated live Gateway behavior, installed Windows folder-picker interaction, denied/offline recovery validation, and formal pinned-source acceptance.

- [ ] PAR-0048 session usage is partially implemented: the chat toolbar shows cumulative token totals and reported context occupancy, parses both nested Desktop and canonical top-level Gateway usage payloads, merges sparse updates, and fences by connection/profile/session. Headless owner-isolation and rendered toolbar tests pass; live Gateway, packaged Windows and source-paired acceptance remain open.

- [ ] PAR-0214/0215/0216/0217 are partially implemented: the active composer shows profile/session-scoped model and reasoning controls, fetches capabilities, accepts custom model IDs, remembers accepted IDs, and passes configured custom provider slugs through revision/generation-fenced mutations with guarded confirmation. Headless editor interaction, persistence and Gateway fixtures pass; candidate activation through the UI harness, live Gateway, Windows packaging and source-paired acceptance remain open. Custom provider endpoint editing is not included.
- [ ] PAR-0220 is partially implemented: Settings edits the selected profile's ordered fallback provider/model routes with pinned provider/model catalog selectors and custom-ID entry, then saves a sparse profile-scoped Gateway config patch while preserving unknown route keys. Headless selector/request-fencing coverage and local/remote HTTP fixtures pass. Add full UI save/readback coverage, then verify Hermes executes the configured fallback after a default-model failure, live Gateway behavior, Windows packaging and source-paired acceptance.

- [ ] PAR-0253 Skill Hub category filtering is implemented and headless-tested: counted categories sort alphabetically with Other last, allow multi-select OR filtering, compose with text search, and reset through All. Live Gateway, packaged Windows, and source-paired evidence remain open.
- [ ] PAR-0259 Toolsets inventory is partially implemented: profile-scoped inventory already renders toolset descriptions, enabled/configured state, and included tools; the native view now filters the five platform/internal names hidden by the pinned Desktop and has a headless rendered-list regression. Live Gateway, Windows interaction and source-paired acceptance remain open; Toolsets themes, usage sorting and detail/config panels are separate gaps.
- [ ] PAR-0260 Toolsets master switch is partially implemented: toggles the full Desktop-visible inventory regardless of search and serializes updates; denial rolls back/stops and disconnect flags unknown outcome. Live Gateway, Windows/source-paired validation, themes, usage ranking and detail/configuration remain open.
- [ ] PAR-0261 prerequisite state is partially implemented: native rows display Configured/Needs setup and headless coverage exercises both. The current Gateway schema has no list of missing keys/providers; live Gateway, Windows and source-paired validation remain open.
- [ ] PAR-0269 linked Desktop plugin permissions are not implemented in the native target. The pinned grants are Electron-local `preview.executeJavaScript` origin consents, not Gateway AgentPluginInfo. A native Desktop-plugin host and app-local grant persistence are prerequisites; do not synthesize grants from agent plugins.
- [ ] PAR-0033 create-and-send is partially implemented and now has a full-app egui success-path test. Verify authenticated Gateway behavior plus create/submit failures and reconcile against the pinned source before marking complete.
- [ ] PAR-0034 incremental assistant text is partially implemented and now has a staged rendered-egui regression. Verify authenticated streaming and the pinned loading-status behavior before marking complete.
- [ ] PAR-0035 final text settlement now seals interim/tool-delimited assistant bubbles, removes exact cumulative terminal prefixes, preserves streamed text for empty finals, and avoids duplicate partial-error text. Native still lacks the pinned structured text/reasoning/tool part model and reasoning disclosure; live Gateway and source-paired acceptance remain open.
- [ ] PAR-0256 Skills hub browse is partially implemented: the pinned public feed loads off-thread with bounded parsing and successful-response caching, then supports local search, selectable details, retry/error states, category facets and 60-row paging. Finish upstream installed/catalog merging, discovery shelves, source/tag facets, sort modes, and the card/list preference; then record live and source-paired evidence.
- [ ] PAR-0257 skill installation is partially implemented: install IDs follow the pinned source rule, the native app starts profile-scoped Gateway installation, polls visible action logs, and offers read-only “View security scan” after Hermes reports a security block. The scan displays verdict/policy/findings and does not bypass Hermes policy; the install action remains available for an ordinary retry. Validate live profile changes, install cancellation, Windows interaction and source-paired acceptance.

- [x] Implement credential-free `gateway ensure --json` discovery and reject non-ready, non-loopback, wrong-protocol or non-authority endpoints.
- [x] Mint one-use Windows interactive tickets through the installed Hermes Python bridge; keep credentials out of URLs, logs and persisted state.
- [x] Validate canonical WebSocket protocol/echo, wait for `gateway.ready`, negotiate `client.capabilities`, and verify `runtime.describe` instance/profile/epoch.
- [x] Load canonical `session.list`, keep the gateway worker open, and restore a session transcript through `session.resume`.
- [x] Add the first existing-session composer submit path and basic live message start/delta/complete projection, with runtime session ID kept distinct from the stored route ID.
- [x] Add the initial fresh-session `session.create` → `prompt.submit` path; fixture-test that navigation uses stored ID while prompt submission uses runtime ID.
- [x] Implement debounced, profile-scoped upstream `/api/sessions/search` over full stored history; retain backend result order, map highlighted snippets and `last_active`, append loaded-only local matches, fence stale responses, and test the HTTP request through a local fixture. Installed-profile live acceptance and paired source/target screenshots remain open.
- [x] Load the pinned Desktop session list through a one-use native HTTP ticket and match `last_active || started_at` sidebar recency. Keep the Gateway session list on read failure and merge Gateway-only rows after the HTTP result; local HTTP fixture covers the request and nullable/fractional timestamps.
- [x] Add session-row Pin/Unpin, persisted Mark unread/Mark read, Archive, and paged cross-profile archived-session browsing with profile-scoped Unarchive; writes use mutation-snapshot revision/generation fencing, fresh tickets, correlated receipts and profile-aware agent locators. Opening/resuming and chat actions for foreign-profile rows, remote connection aggregation, transient unread indicators, rename and confirmed delete remain open.
- [ ] Reconcile source gateway and Desktop behavior from `8358fc7` through the fixed `8783054` snapshot, preserving recovery/delivery/profile-scoped behavior; the source interval spans 1,070 repository files and is not fully reconciled. Discovery/ticket/WebSocket/session reads and `session.interrupt` are implemented; installed-profile parity acceptance remains open.
- [ ] Implement typed JSON-RPC contracts, complete interactive server-request handlers, heartbeat, live event projection, bounded replay/reconnect and profile isolation. The idle actor routes `approval` and batch `clarify` to the unique profile-scoped session pane, and prompt actions use the stored owner scope; clarify Confirm sends ordered `clarify.lock` RPCs. PAR-0507 now checks sequential numeric request IDs, stale-response rejection, and that the current actor holds one synchronous RPC at a time; concurrent in-flight multiplexing, other request handlers and multiwindow ownership remain incomplete, so capability advertisement stays disabled. Unknown inbound methods still receive `-32601` without blocking an outstanding RPC.
- [ ] Complete chat parity with upstream create options/retry, retained admission identity/idempotency, drafts/outbox recovery, remaining server-request methods, full tool/reasoning cards, model selection, attachment follow-through (PAR-0062 transport and PAR-0063 no-send recovery are partial; live Gateway/restart acceptance remains open), Streamdown-specific rendering parity, and full event reconciliation. Failed-turn events merge into one assistant error row while preserving the user message; Retry reuses the original submission ID and prompt payload without duplicating the user row, and non-retryable failures are blocked. PAR-0064 now offers code-specific edit/provider-settings/model-picker/new-session recovery and suppresses retries for unconfirmed admission; usage-window failures offer suggested-model switching with receipt-gated same-prompt retry, a bounded reset timer, a validated Nous portal link, and profile-scoped credits opt-in that retries only after `{ ok: true }`. Structured billing errors expose the Nous portal only for Nous/default provider and otherwise fail closed; full billing-block descriptor recovery, billing settings, remaining error codes, and live/package acceptance remain open. A cancellable one-shot scheduled retry now covers known rate-limit codes with a future reset; it is connection/session fenced and ephemeral across restarts. Context overflow now offers revision-fenced compression with a fresh transcript refresh and a Start new session fallback; uncertain writes are not retried. Approval events render accessible, backend-choice-limited cards and call generation-scoped `approval.respond`; single-question clarify events offer source choices, free text, multi-select, skip and generation-scoped `clarify.respond`; current-session tool start/complete events render generation-scoped transcript groups with AccessKit labels. Local WebSocket and AccessKit fixtures cover these slices. Other server-request methods, live-profile proof, and complete chat coverage remain open. Active-response Stop also has local fixture coverage. Bounded 120-message older-history paging now validates profile, session, offset and latest ordering, prepends overlap-safe pages, and fences late responses. Unpaginated legacy transcripts can exceed 120 rows within the 512 KiB response and 10,000-row caps; transcript virtualization, scroll anchoring, retention and live acceptance remain incomplete.
- [ ] Match pinned `display.timestamps` transcript behavior. The native UI reads the selected profile's config through authenticated `/api/config`, displays local millisecond timestamps from stored metadata and stream lifecycle events, and lets `/timestamps` commands override config for the current window. Hover details expose the full local date, milliseconds and UTC offset. Structured tool-run lifecycle stamps and source-paired acceptance remain open (PAR-0065 partial).

## Stage 3 — semantic control service and development bridge

- [x] Add a headless egui_kittest/AccessKit runner that inspects the semantic tree, clicks by accessible name, and captures a screenshot without opening a native window or starting Hermes.
- [x] Add an opt-in inherited-stdio v1 child protocol for health, capabilities, state, tree, events/diagnostics, click/type, screenshot, and close with bounded requests, generation checks, structured receipts and idempotent replay protection. Screenshot captures now include a same-stem provenance JSON with source/build/image hashes, route/state, viewport, timestamp, isolated profile and prior action receipts.
- [x] Add a dependency-free Node-compatible `HermesPage` client with Playwright-shaped semantic locators, UI actions, generation-safe sequencing, state/tree reads and screenshot capture; validate against a fake protocol child and a real Rust child process.
- [x] Verify one actual Hermes Files HTML preview lifecycle in an off-screen, non-activating native window; record the before/after Windows foreground process and assert the smoke process did not become foreground. The renderer screenshot is byte-identical to a prior capture for this fixed fixture; the separately labeled WebView child image remains the visible HTML proof.
- [x] Add an isolated native app launch with `WS_EX_NOACTIVATE` and read-only Windows UI Automation inspection of the real window/accessibility tree; a 32-element tree read preserved the foreground PID. Native UIA mutations currently activate the window, so the command does not expose them.
- [x] Add accessible selector option choice, keypress and bounded wait-for-visible-control methods; expose focused state and nullable bounds in the tree.
- [x] Expose stable test IDs for fixed first-party controls and dynamic session rows (`session.row.<stored-id>`) alongside role/name locators; headless tests cover click/type/select/wait and dock drag using IDs. Contributed/user content still needs explicit IDs; layout revision and selection metadata are available in state snapshots.
- [x] Add the versioned typed app-action registry slice for navigation, pane toggles, interface mode, layout profiles, Capabilities, Toolsets, Stop, approval and clarify decisions; normal controls and `app.action.execute` share handlers and expected-generation checks. Remaining Hermes/DoofusDock operations and per-action authorization metadata are still open.
- [ ] Extend the shared typed registry to all app actions and DoofusDock/Hermes operations, with per-action permission, confirmation, idempotency and revision metadata. `close_active_tab` now shares the close handler with `Ctrl+W` and is listed in the semantic catalog.
- [x] Add an in-process generation-fenced native channel for route state, the existing typed app-action handlers, same-window renderer PNG requests and clean close. A native `/` → `/capabilities` run captured distinct offline state while preserving the foreground process.
- [x] Make the native coordinate `ui.click` return `failed: target_effect_unverified` after dispatch instead of claiming success; the receipt includes dispatch/generation context and requires a state reread before retry.
- [x] Connect a bounded, read-only Windows UI Automation control tree to the off-screen native process; verify distinct `/` and `/capabilities` trees without foreground activation.
- [x] Add verified native semantic `click`, `focus`, `set_value` and `replace_selected_text` actions from exact current UIA locators through egui/AccessKit, with generation receipts and fail-closed stale/ambiguous/disabled checks.
- [ ] Extend native semantic input and HermesPage actions; `HermesPage.launchNative()` now connects locator click/fill/type, ComboBox `selectOption`, keypress, state reads and screenshot capture to the off-screen process. Actual-process navigation, Simple/Advanced mode selection, Basic/Default layout selection, Ctrl+P/Escape palette readback and PNG capture passed. Viewport wheel input is now available and visually verified on the loaded Plugins catalog; exact-locator scrolling still requires a complete UIA tree and times out on dense routes. Native drag and source-matched Windows workflows remain open.
- [ ] Add a versioned authenticated loopback development bridge for capabilities, bounded state/UI/layout/panel/window snapshots, logs/events, diagnostics, action preview/execute, tests and reload status. The current native smoke is a one-shot fixture, not a persistent controllable window host.
- [ ] Enforce read/write scopes, operation authorization, schema/size validation, idempotency, revision checks, redaction, audit, revocation and production-disabled packaging.
- [x] Retain source/build/image hashes, route/state, viewport/scale, timestamp, isolated profile and prior action receipts for headless captures in same-stem JSON sidecars; physical DPI is explicitly unavailable in headless mode.
- [x] Complete native UIA tree snapshots and verified receipts for the supported semantic actions; matched fixed-source Windows evidence, live gateway workflows and source-parity acceptance remain open.
- [ ] Verify the agent can complete user-visible workflows and inspect additional state without bypassing normal confirmations.

## Stage 4 — development supervisor and reload

- [ ] Watch relevant sources/resources, debounce, rebuild incrementally, report diagnostics, and retain last-known-good runtime where possible.
- [ ] Validate and reload supported declarative resources with rollback.
- [ ] Restart native Rust builds with build/process generation, bridge readiness and client reconnect; restore only state verified to survive.
- [ ] Confirm reload/reconnect never terminates or double-submits active Hermes work.

## Stage 5 — remaining stock widgets

- [ ] Files and dynamic previews: the local Files panel uses session `cwd` from the fixed-source session list, lazy async read-only directory enumeration, source transport/build-noise exclusions, `.gitignore` filtering with a persisted per-project “Show gitignored files” toggle, nested-repository boundaries, retry, refresh, and stale-generation fencing. Double-click opens a transient preview; later files stack as tabs; Markdown and highlighted source render; text reads cap at 512 KiB; BMP/GIF/JPEG/PNG/WebP/SVG previews decode on the worker with byte and pixel limits; SVG external references are ignored; PDFium 8125 supplies a fit-to-pane continuous page stack with zoom, page jumps and an eight-page cache; Windows HTML previews switch between highlighted Source and a lazy child WebView2 rendering mode. Preview descriptors are removed from saved layouts. Still open: remote filesystem routing, missing-root fallback, file context actions, external HTML navigation, exact Chromium PDF toolbar behavior, exact visuals, and live/source-paired acceptance. Artifacts, terminal/PTY lifetime, Git review/worktrees and subagents also remain open.
- [ ] Profiles, models, settings, memory graph, skills/MCP/plugins, voice, Quick Entry/HUD, onboarding, scheduling, messaging, notifications, theming and accessibility.

## Stage 6 — source parity evidence

- [ ] Execute the 499 in-scope Hermes Desktop rows from docs/reference/Hermes_DoofusDock_Rust_Parity_2026-11-12/planning/ACCEPTANCE_MATRIX.csv with matched fixed-snapshot/target fixtures, screen captures, protocol receipts and negative paths. Keep 66 Hermes-Doofus rows excluded and pending; do not replace the fixed target with later upstream revisions.
- [ ] Keep core/protocol, semantic UI integration and physical Windows host evidence separate.
- [ ] Verify background agent work does not foreground the native app or touch the installed Hermes profile.
- [ ] Close all in-scope capability gaps and record limitations; no screenshot-only or test-only completion claims.

## Stage 7 — alternate Morph profiles

- [ ] Add alternate layouts only after Hermes source parity. Preserve panel instances/state/focus; sample Morph transiently and commit canonical geometry once.
- [ ] Verify interruption, retarget/reverse, reduced motion, restore-to-Hermes and rollback.

## Known risks

- The parity target is the downloaded Hermes snapshot `8783054ef6cbafd86f10892241436862c1171a66`. Keep implementation and acceptance tied to that commit; re-pin only if the user explicitly selects a different downloaded source.
- The source map remains research evidence rather than live visual acceptance. A real-source first-run onboarding capture now exists at `artifacts/agent-ui/hermes-upstream-first-run-878305-20261115.png`, and the native 1220×800 launch candidate is `artifacts/agent-ui/hermes-native-launch-1220x800-20261115.png`; they reveal a concrete visual gap but are not a matched source-state pair. The 499 in-scope requirements remain pending source-paired acceptance.
- Native viewport behavior and multi-DPI acceptance need physical Windows evidence.
- Gateway discovery may start or attach to the user's persistent upstream gateway when the native app opens. The installed Hermes CLI does not provide `gateway attach`; Rust uses the installed-runtime ticket bridge. A live gateway list and transcript restore were observed.
- A live session listing and resume were verified against the existing local gateway. Local protocol fixtures cover fresh-session create then submit and existing-session submissions; the socket worker forwards basic message events. The fresh-session write path has not been exercised against the installed gateway. Disconnect recovery, server requests, replay, heartbeat and full current-source parity remain unverified.


## Agent automation

The operator requires unattended, non-disruptive agent navigation and screenshots. The headless runner covers Files-panel reveal, Capabilities-route navigation, accessible panel docking, tab selection/reorder and split resize; the child-process stdio protocol has a documented v1 contract and exercised click/right-click/scroll/type/fill/select/modified-keypress/wait/drag plus safety/error paths. A named isolated Files-preview fixture navigates before capture, so it displays a different target state than the default New session screen. The typed shared app-action registry covers route/layout controls, Capabilities tab/refresh and Toolsets enable/disable through shared human/agent handlers; a complete registry, external authenticated bridge, supervisor, and broader app/host coverage are still required. See `AGENT_AUTOMATION.md`, `AGENT_AUTOMATION_PROTOCOL.md` and `AGENT_CONTROL_CROSSWALK.md`.

Capabilities progress (HUR-001-040): Skills and Toolsets are read from current Hermes API routes with profile-scoped one-use tickets; Toolsets enable/disable uses the upstream PUT route, a shared typed action, FIFO bounded HTTP processing and response-confirmed optimistic state with rollback. Plugins fetch the pinned Desktop public catalog off-thread, merge matching profile-installed Agent Plugins into catalog entries and append unmatched installed rows, expose source-normalized tier/category/tag facets, installed/update filters and stars/newest/updated sorting. Filters, installed metadata and update targets are reflected in bounded agent diagnostics and distinct fixture screenshots. Profile-scoped Agent Plugin list/toggle, confirmed user/git uninstall, reviewed curated installation, update consent/scan review, automatic-update settings and Update all use shared actions and correlated gateway receipts; WebSocket and AccessKit fixtures cover these flows. Install review binds the catalog identity and selected profile to the full inspected SHA and blocks insecure/non-Agent sources. Update review retains capability consent across scan gates, permits explicit force only for caution findings, and blocks override for dangerous findings. Update all preserves review-required plugins and runs on a separate authenticated worker so its long operation does not block the primary gateway actor. Connectors read source list/catalog/accounts RPCs, union list-only slugs, and implement source state groups, ordering, active-account preference, and name/slug-only search; isolated WebSocket and AccessKit fixtures pass. Desktop plugin runtime halves/settings and package reconciliation, uncertain live-update resolution, custom-repository installation, connector sign-in/local-server/tool/policy management, hosted-account operations, live profile acceptance, and source screenshot comparison remain open; this does not close the Stage 1 source-route gate.

- [x] Route hidden-session approval and batch clarification prompts to the unique profile-scoped Dock pane and allow their registered semantic actions to respond using the prompt's stored profile. Ambiguous runtime ownership remains rejected. Local hidden-pane fixtures cover accessible cards and action routing through the no-live-writer boundary; authenticated response and receipt behavior remains unverified.

- [x] Implement fixed-source primary workspace close behavior: promote the nearest live session tile into the main chat through a canonical Dock close plus profile-scoped view restore, or reset an occupied primary chat to New session; close the selected session tile through the existing busy confirmation. Register the same handler for `Ctrl+W`/Command+W and agent `close_active_tab`. Local tests cover promotion, reset, busy confirmation and action discovery.

- [x] Match the pinned New session draft reuse rule for supported native routes: front the clean primary draft or a known idle, empty, unlisted and current-profile session tile; retain typed/edited drafts; preserve per-window single-flight creation. Local fixtures cover primary reuse, typed-primary preservation, tile reuse and edited-tile separation. Bot Mode owner routes, attachments and live composer debounce flushing remain unavailable.

Remote attach progress addendum (2026-11-16): Apply starts the tested token/OAuth WebSocket connection and reads runtime identity plus the initial session list; saved credentials are loaded for startup attach. Remote session/history/search/capability reads and session metadata/toolset writes are also implemented with the remote auth header. Remaining blockers are other remote APIs, live remote-service verification, and source-paired acceptance. This does not change PAR-0001's pending state.
Capabilities progress addendum (HUR-001-041): the fixed-source plugins.manage action=auto_update preference now loads and saves per selected profile. The checkbox is hidden when the backend lacks support, disabled offline/in-flight, and receipt-fenced by profile and request ID. An isolated WebSocket fixture asserts exact RPC scope and values; AccessKit covers disabled state. Update-all, live profile behavior and source-paired visuals remain open.
Capabilities progress addendum (HUR-001-042): profile-scoped `plugins.manage action=update_all` now has a shared registered action, correlated result summary, and inventory reload after successful updates. Review-required items remain unchanged; uncertain outcomes disable retries until refreshed inventory. A WebSocket fixture verifies profile scope and mixed result rows, and an offline app fixture rejects action attempts. HUI-043 moves the long RPC to its own authenticated connection and proves the primary actor remains responsive while update-all is held. Live profile and source-paired visual verification remain open.

Messaging progress addendum (HUR-001-169): profile-bound Telegram QR onboarding now has typed start/status/apply/cancel calls, token/OAuth or local-ticket transport, generated QR display, expiry and ready states, allowlist validation, and stale-profile/session fencing. Bot management, post-setup gateway restart execution, localization, live authenticated behavior and source-paired acceptance remain open.

Messaging progress addendum (HUR-001-170): the profile-scoped `/api/gateway/restart` call and `/api/actions/{name}/status` polling now follow Telegram setup receipts, with bounded retries, terminal outcomes and a retry control. The local HTTP fixture and offline-disabled UI control pass. Live restart behavior, bot management and source-paired Windows acceptance remain open.

- [ ] Finish the pinned `/artifacts` route. Recent-session indexing and oldest-first transcript paging run on a background worker; extraction covers assistant/tool outputs and supported media, file and link references. The UI has type filters, search, image previews, file/link tables, pagination and source-chat navigation. Remote file downloads preserve path, session and profile scope through authenticated `/api/fs/download`; gateway-local image paths load through authenticated `/api/fs/read-data-url` into bounded thumbnails. Exact route/query-state parity, source-matched visuals, live-gateway checks and PAR acceptance remain open. Fixed source: `8783054ef6cbafd86f10892241436862c1171a66`.

Messaging progress addendum (HUR-001-171): Telegram QR onboarding now mirrors the pinned desktop's removable allowed-user chips, one-at-a-time ID entry, detected-owner marker, empty-list apply rejection and configured-bot replacement warning. Focused mutation and headless accessibility checks pass. Manual bot credential replacement and removal, localization, live authenticated behavior and source-paired Windows acceptance remain open.

Messaging progress addendum (HUR-001-172): the Telegram QR card now places setup and allowlist controls beside the right-hand 224 px QR/expiry panel; Cancel follows the source's ready/waiting action grouping. Headless ready-state UI and full suite pass. Pixel-paired Windows validation and remaining Messaging parity remain open.

Scheduled Jobs progress addendum (HUR-001-173): `/cron` now loads the active profile's job inventory asynchronously and renders a searchable master/detail view with status, schedule, run timestamps, model, delivery, prompt and errors. Remote profile/auth fixture and headless UI fixture pass. Mutations, run control/history, blueprints, localization, live authenticated behavior and source-paired acceptance remain open.

Scheduled Jobs progress addendum (HUR-001-174): selected jobs now support profile-scoped Pause/Resume with exact empty-body POSTs, request/profile/job/target fencing, returned-state validation and refresh after success. Remote HTTP fixture and headless button fixture pass. Create/edit, run/stop, delete, history, delivery/blueprints and paired Windows acceptance remain open.
Scheduled Jobs progress addendum (HUR-001-175): selected-job detail now loads the latest 20 profile-scoped run records through bounded authenticated transport, validates unique rows, and renders loading/empty/error/retry plus title/preview/time. Trigger/Stop, run-to-session navigation, create/edit, delete, blueprints, live acceptance and source-paired Windows validation remain open; PAR-0308 remains pending.

Scheduled Jobs progress addendum (HUR-001-176): selected-job Run now/Stop now uses isolated bounded trigger capacity, profile-scoped authenticated endpoints, independent cancellation, live-state refresh, queued-history replacement/expiry and execution-ID-aware settlement. Local transport and headless UI fixtures pass; create/edit/delete, run-to-session navigation, live gateway proof and source-paired acceptance remain open; PAR-0305 remains pending. Stop/cancel has no separate acceptance row.

Scheduled Jobs progress addendum (HUR-001-181): blueprint choices now preserve source-provided enum defaults without silently selecting the first option, map missing/empty/`origin` delivery defaults to `local`, use a single weekday choice, and validate required/optional time fields as bounded 24-hour HH:MM values. A saved model missing from the current catalog remains visible and selectable. Focused blueprint/default/time and model-picker tests pass; PAR-0301/0302 stay partial and source acceptance remains pending.

Scheduled Jobs progress addendum (HUR-001-179): added profile-scoped create/edit/delete, delivery-target selection, model catalog, automation blueprint gallery/typed slots, safe script-only updates, catch-up controls and confirmed delete. Local authenticated HTTP fixtures cover token, OAuth and loopback-ticket transport; headless UI tests cover details, editor and blueprint fields, delivery defaults and delete confirmation. PAR-0301/0302/0306 remain partial, PAR-0307 is implemented locally, and every source-pair result remains pending. Run-to-session navigation, live gateway proof, localization and paired visuals remain open; PAR-0302's timezone wording conflicts with the pinned editor.


Hermes Native PAR-0016 progress addendum (HUR-001-180): the Plugins catalog now uses separate selectable results and selected-item detail columns. The accessible capabilities-split sash follows the pinned 180 px/320 px drag clamps, persists width by stable ID in atomic UI preferences, and double-click resets to the 0.75fr/1fr default. Geometry, persistence/reset, accessible pane discovery and real headless egui pointer dragging pass. PAR-0016 remains partial; narrow-width visual matching, physical Windows behavior, live runtime and source-paired acceptance remain open.


Hermes Native PAR-0011 progress addendum (HUR-001-181): backend sessions.changed now refreshes the active idle transcript with a profile-scoped offset-zero latest-page GET. Request/session/endpoint-profile/runtime and transcript-snapshot fences prevent stale replacement; overlap merging preserves already loaded history, an empty or unprovable result is rejected, and drafts remain untouched. Local HTTP and headless tests pass. Busy deferral, all open tiles, peer-window BroadcastChannel parity, project/focus/reconnect refresh, live gateway and source-paired acceptance remain open.

Hermes Native PAR-0011 session-list peer hints (HUR-001-182): local session create, rename and matching turn completion publish bounded opaque receipts; peers request their own canonical profile snapshot.

PAR-0011 transcript peer refresh (HUR-001-185): typed transcript hints now refresh matching active and open profile-owned session panes over the scoped latest-page path. Headless tests cover profile collisions, stale transcript, closed pane and busy suppression while preserving drafts/history. Project-tree and focus/reconnect behavior, actual Windows IPC, live gateway and source-paired acceptance remain open.

Hermes Native PAR-0011 transcript peer refresh (HUR-001-185): the typed event-file bus now carries a stored session ID and message count after a matching completed turn. A peer refreshes its matching active route and currently open profile-owned session tiles using its own canonical latest-page read. Target deduplication, busy/pending suppression, stale transcript and closed-pane fences, safe overlap merge, history and draft preservation have headless regression coverage. Project tree, focus/reconnect, actual Windows IPC, live gateway and source-paired acceptance remain open.


Hermes Native PAR-0011 focus recovery addendum (HUR-001-187): on an egui window focus edge, refresh the canonical profile session list through the existing in-flight/coalescing path and recheck active/open transcripts; after gateway reconnect, recheck open transcripts. A deterministic headless test covers gateway gating, focus edge, five-second throttle and a trailing refresh. Active-session status rehydration, source-equivalent visibility/sleep recovery, authoritative project-tree reconciliation, authenticated live gateway, actual Windows peer delivery and source-paired acceptance remain open.

Hermes Native PAR-0011 status and project refresh addendum (2026-11-17T17:42:52Z): profile-scoped `session.active_list` now rehydrates working/waiting session-row indicators on connect, `sessions.changed`, focus regain and a focused 30-second backstop. Request/profile/gateway-instance/authority and per-runtime event-revision fences protect newer state; successful same-profile snapshots reap only previously seen absent runtimes. `projects.changed` refreshes only the current color projection. Still open: reconnect settle/watchdog parity and legacy fallback, native source-equivalent project list/tree/groups/repo discovery, all-profile ownership, source deletion tombstones, live gateway, physical Windows UI, and paired acceptance.

PAR-0011 project-tree continuation (2026-11-17T17:56:43Z): implemented the bounded single-profile `projects.tree` RPC and a collapsed Projects hierarchy under Sessions. Backend project membership is retained with nested repo/group/session preview rows, and session rows open in the matching profile. `sessions.changed` and `projects.changed` refresh through generation/profile/connection/authority-fenced cache-preserving reads. Focused tree fencing and the pinned-profile wire/parser tests pass. Still open: all-profile REST ownership, projects.list refresh, local repo discovery, deletion tombstones, grouped-view source preferences, live gateway, physical Windows focus/peer behavior and source-paired acceptance.

PAR-0011 project hydration follow-up (2026-11-17T19:00:00Z): profile-scoped project drill-in refreshes when its overview node changes and filters late archive responses using profile-scoped lifecycle generations. Overview “Show all” hydrates one profile and exposes 50-row incremental paging; all-profile entry uses the aggregate tree locally. Remaining: projects.list consistency, dedicated all-profile nested hydration semantics, full pinned-source result ceiling, local repository discovery, non-archive deletion tombstones, live gateway/Windows behavior and source-paired acceptance.

PAR-0011 global project preview preference (2026-11-17T19:20:00Z): native UI preferences now persist the source-equivalent “Show all sessions” setting. The accessible Projects control refreshes the active or aggregate tree at preview_limit 2000 when enabled and 3 when disabled; expanded preview rows render directly without a redundant per-project hydration action. Tests cover preference reload, the visible control, both active-profile limits, all-profile limit, and expanded rendering. Remaining: projects.list metadata consistency, dedicated all-profile nested hydration semantics, repo discovery, non-archive deletion, cross-gateway project rows, live gateway/Windows behavior and source-paired acceptance.


PAR-0011 project-list continuation (2026-11-17): added the pinned explicit-profile `projects.list` read, bounded metadata parser, separate list/tree active pointers, fenced refresh, cache-preserving errors, and rendered active-project marker. Focused and full headless suites pass. Remaining: full metadata-to-tree reconciliation, cross-gateway synthetic rows, dedicated all-profile nested hydration, local repo discovery, non-archive deletion tombstones, live service, physical Windows behavior and source-paired acceptance. Keep PAR-0011 partial and strict acceptance at 0/499.

PAR-0011 explicit project removal continuation (2026-11-17): added a confirmation action for explicit projects, profile-scoped `projects.delete`, optimistic list/tree and active-pointer removal, late-read tombstones, returned-list reconciliation, tree refresh, and error rollback including the open project detail. It never sends synthetic `profile=all`; auto-discovered project dismissal/Undo is separate and remains open. Focused wire/state tests pass. Next: repository discovery and auto-dismiss/Undo, then live gateway and source-paired validation.

PAR-0011 auto-project hide/Undo continuation (2026-11-17): dismissed auto-project repo-root IDs now persist in a dedicated shared Hermes Native profile-state file; two windows see changes through a 500 ms bounded refresh. The accessible hide action is local-only, exits matching detail, and offers an eight-second Undo. Atomic state validation, writer locking, stale-lock recovery, concurrent update merge, reload persistence, explicit-ID collision, scoped exit and zero gateway calls are headlessly tested. Remaining: local/remote repo discovery, live gateway, physical multi-window visual behavior, full metadata reconciliation and source-paired acceptance.

### Continuity and progress reporting follow-up

- [ ] Add auditable automatic checkpoint triggers around long-running provider-owned processes; keep manual repository checkpoints authoritative until process identity and termination evidence can be collected safely.
- [ ] Add authoritative task dependency and normalized-size evidence before reporting a critical path or ETA. The report now returns unavailable with missing task IDs when remaining work has no size data.
- [ ] Preserve headless Codex → Antigravity → Hermes simulations as protocol evidence only; actual receipt/takeover needs a provider receipt.

### PAR-0011 repository discovery — remaining validation

- [x] Add source-equivalent Workspace settings for enabled flag, configured roots and excluded paths.
- [x] Add configured-root local scanner and profile/policy-fenced projects.record_repos path.
- [x] Add remote host projects.discover_repos(scan=true) request and explicit all-profile refusal.
- [x] Trigger discovery in single-profile project context, skip all-profile mode, and throttle focus rescans.
- [ ] Add live remote success/failure/cache-preservation receipts and physical Windows filesystem/focus checks.
- [ ] Complete the rest of PAR-0011, including project-list metadata reconciliation and all-profile nested hydration; pair source and native visuals and runtime before acceptance.

Headless implementation is recorded in PLAN Revision 196. It is partial and does not close strict acceptance.

Progress note (2026-11-17): the bounded local scanner core is now present and its six temporary-fixture tests pass. Keep the backlog item open until settings, off-thread dispatch, exact host policy recording, remote discovery and lifecycle triggers are integrated and tested.

Repository discovery status (2026-11-17T21:40:42Z): implementation exists for profile-scoped settings, explicit-root local scan/record, remote host scan request, stale-scope fencing, and all-profile skip; focused and full headless suites pass. Keep the workstream open for live remote gateway receipts and cache-preservation failures, physical Windows behavior, source-paired acceptance, and remaining PAR-0011 project-list/all-profile gaps. See PLAN Revision 196. This feature does not close the 499-row acceptance gate.


PAR-0013 and PAR-0014 now have partial headless semantic visibility controls with persistence and typed agent actions. Ctrl/Cmd+B and Ctrl/Cmd+J first fold an eligible live root-edge group, then fall back to semantic Sessions/Files controls. Minimized groups render selected-tab restore rails, with a tab context-menu minimize action. Narrow widths use transient Sessions/Files/Review/Bots overlays without canonical Dock revision changes. Bots is a real pinned-ID HideOnly tab in the Sessions group; its read-only `profiles.list` request is profile/endpoint fenced, refreshes while visible, retains last-good rows after transient errors, and is available to native automation state. The source 237px overlay fallback is capped at 85vw; Bots has a source 260px width represented as its native minimum. Actions accept `chat-sidebar`, `file-browser`, and `bots`. Conditional Bot Mode registration, boot-time dock re-homing, alias route resolution, cross-gateway `host.agents()` union, bot create/edit/delete, filters, groups/activity/source health, exact zone sizing, physical Windows input, authenticated runtime and source-paired acceptance remain open. Strict source acceptance remains 0/499.


DoofusDock group minimize/restore is implemented in an isolated worktree at the pinned revision and vendored into Hermes with relative Cargo patches and provenance notes. Hermes now integrates canonical group transactions and rails (PLAN Revision 202). Preserve the validated pin for this feature slice; framework revisions advance only through the controlled integration workflow. Remaining work is listed above, followed by Windows source-paired acceptance.


Hermes Native Files activation update (2026-11-18T15:27:13Z): clicking a file row now routes the selected path into the existing dynamic DoofusDock preview descriptor. Directory expansion remains separate. This remains a partial local interaction; direct egui pointer/keyboard testing, rename suppression, remote Files, context actions and source-paired acceptance remain open. The fixed-snapshot progress overlay remains 38/499 reviewed and 0/499 accepted.


Scheduled Jobs route update (2026-11-18T15:29:50Z): `/cron` now renders `cron_content` in its overlay host instead of placing it behind a generic unavailable message. The route-level harness covers the actual `draw` path. Runtime/source-paired acceptance remains pending; Command Center remains the next major overlay gap.


Command Center update (2026-11-18T15:41:00Z): `/command-center` now renders its source-ordered section controls in the real modal. Sessions supports local title/ID search, recency ordering and profile-aware Open Session. System, Usage and Maintenance remain explicitly incomplete; pin/unpin, export, confirmed delete, profile-union pagination, full source visuals and runtime proof remain open. Fixed-snapshot counts remain 38/499 reviewed and 0/499 accepted.


Command Center Sessions follow-up (2026-11-18T15:46:23Z): rows now include accessible Pin/Unpin controls wired to the existing receipt-fenced, profile-scoped native pin handler. The headless test proves the control is disabled offline; no live mutation was performed. Export, confirmed delete, cross-profile pagination and System/Usage/Maintenance remain open.


Command Center System continuation (2026-11-18T15:59:53Z): the System tab now reads typed profile-scoped `/api/status` and `/api/logs`, offers source log file/level filters, refresh and local search, and shows cached gateway/version/session health plus recent logs. Authenticated remote HTTP fixture and real-overlay headless rendering test pass. Usage and Maintenance, export/confirmed delete/cross-profile pagination, exact source query/debounce behavior, runtime and source-paired visuals remain open. Fixed-snapshot counts stay 38/499 reviewed and 0/499 accepted.


Command Center Usage, Maintenance, Sessions delete/export/load-more and System actions continuation (2026-11-18): Usage now reads bounded active-profile `/api/analytics/usage` data for the source's 7/30/90-day ranges, and renders totals, stacked daily token bars, top models and skills. Maintenance now reads profile-bound `/api/curator` and `/api/memory` status, launches and polls `doctor` / `security-audit` / `backup` / `curator-run` action status (1.2s up to 240 polls), toggles Curator pause, captures pre-confirmation profile ownership for `DebugShare`, and confirms `MEMORY.md` / `USER.md` resets. Command Center session rows expose confirmation-gated `"Delete…"`, source-formatted `"Export"`, and pinned 50-row pagination through `/api/profiles/sessions/sidebar`, using profile-level truncation and carrying forward failed profiles; 404 uses the legacy profile sessions API. Command Center System exposes `"Restart gateway"` and `"Update Hermes"` with the pinned action polling contract. Focused remote-authenticated HTTP and headless overlay fixtures pass. Exact search debounce, live gateway/Windows behavior and source-paired visuals remain open; fixed-snapshot review and strict acceptance remain 38/499 and 0/499.

Command Center search debounce continuation (2026-11-18T22:26Z): the raw query now settles after the pinned 180 ms before filtering, changing empty-state text or hiding/showing Load more; matching uses the trimmed title/preview/Untitled fallback plus ID. Clearing the query has the same delayed transition. Focused and full headless tests pass. Fixed-snapshot review remains 38/499 and acceptance 0/499; live gateway, Windows and source-paired visual work remain open.

Command Center route-state continuation (2026-11-18T22:35Z): section selection now reports the pinned replace-style route query (`?section=system|usage|maintenance`, default Sessions omits it) through the native agent state surface. Headless UI clicks cover switching to System and back to Sessions. Browser history and formal source acceptance remain outside this native route-state proof; fixed-snapshot review remains 38/499 and acceptance 0/499.

Validation addendum (2026-11-18T22:40Z): 337 native library + 15 automation protocol + 3 launcher tests, workspace check, task continuity, package/progress, compileall, format and diff checks pass. The default profile remains headless; no live gateway or installed app was opened.

Command Center row presentation continuation (2026-11-18T23:00Z): session rows now follow the pinned title/date layout, remove native-only details, show compact pin/export/delete marks only during row hover/focus, and use the remaining pane height for scrolling. The offline CLI fixture produces eight synthetic rows and a separate PNG. Remaining source differences include exact icon shapes and locale-sensitive medium/short date formatting; live runtime and source-paired visuals remain open. Validation passes: 339 library + 15 protocol + 3 launcher tests, locked workspace check, continuity 18/18, package (491 pending), progress 38/499 reviewed and 0 accepted, compileall, rustfmt, diff check, headless inspect and capture. No live gateway/app proof.


Command Center navigation and framing (2026-11-18T23:45:00Z): wide mode now follows the pinned persistent left rail; compact mode uses a section dropdown below 760 logical pixels. Breadcrumb/search placement and near-full viewport framing are implemented and headlessly verified. Remaining: global toolbar responsive layout under a 700px viewport, exact source icon assets/pixel pair, browser-history equivalent, installed Windows runtime and formal source-matrix acceptance.


### Session row follow-up — 2026-11-19

- Implemented and headlessly verified pinned precedence for archive, new window, new tab, pin/unpin, plain in-place open and middle-click tab; the new-window route targets the clicked session and leaves the current pane in place.
- Remaining: match the pinned explicit `requestSessionResume` call when opening an already-active stored session; exercise physical Windows click modifiers and live gateway behavior; collect source-paired visual and formal capability evidence.


### PAR-0510 — Reattach to an in-flight turn without duplicating submit

- Implemented: an explicit click on an already-active stored-session row now queues a fresh, profile-scoped `session.resume` request. It replaces request ownership without clearing the live transcript/runtime/draft. The active request's snapshot refresh is correlated; stale completions cannot overwrite it; archive/delete in-flight rows do not resume. Headless tests verify the actual row click, one resume and no prompt submit.
- Added gateway-actor loopback proof: refusal is reported for the first resume, retry streams start/delta events while the snapshot is pending, then applies the refreshed transcript and completion.
- Exact selected-connection row ownership is now covered by a headless reselect test. Still open: automatic resume routing when the row belongs to an inactive saved connection (currently fail-closed until the user selects it), live Hermes Gateway in-flight/reconnect behavior, installed/source Windows behavior, and source-paired evidence. Formal acceptance stays pending.


### Keybinding settings follow-up (2026-11-19)

- Implemented app-data persistence, Settings navigation, searchable/collapsible keybinding UI, capture/cancel, clear/reset/reset-all, conflict display, and live dispatch for the ten currently supported native action IDs.
- Headless tests cover the real Settings draw route, persisted override dispatch, Escape capture cancellation, existing palette/find flows, and the panel's search/capture/conflict/text-entry behavior.
- Remains partial: physical Windows keyboard-layout behavior, every rebound action's runtime interaction, pinned-source conflict precedence/normalization comparison, and source-paired acceptance are unverified. No formal progress row was promoted.


### Backport sequencing — user clarification (2026-11-19)

- [ ] After the native Hermes UI reaches verified functional parity with the pinned downloaded source, backport Doofus Hermes to the new UI.
- [ ] Until that gate, keep the installed Hermes/runtime path intact; do not make backporting a prerequisite for native feature parity.
- [ ] Hermes remains authoritative for runtime and tool loops; DoofusDock provides UI hosting/docking. Visual polish is sequenced after feature/settings parity.


PAR-0510 owner-route progress (2026-11-19T02:15:20Z):
- [x] Add a tested exact-owner registry primitive with explicit single legacy routing and fail-closed unknown tagged connections.
- [ ] Wire stable connection descriptors into persisted workspace settings without storing secrets there.
- [ ] Route actual session rows, state keys, Gateway commands/results and mutations using (connectionId, profile, sessionId); test same-ID isolation and zero dispatch for unknown owners.\n

PAR-0510 persisted owner metadata progress (2026-11-19T02:25:50Z):
- [x] Persist stable local/remote connection descriptors and selected ID; migrate legacy last_remote_gateway_url deterministically; keep secrets out of settings.
- [ ] Use the selected descriptor for Gateway discovery and connection management; preserve all saved descriptors through Settings UI.
- [ ] Carry exact connection/profile identity through sessions, caches, Gateway commands/events and mutations; unknown tagged owners fail closed.\n

PAR-0510 selected Gateway startup progress (2026-11-19T02:34:30Z):
- [x] Startup honors the selected persisted descriptor; remote auth stays in the existing protected token/OAuth store.
- [x] Persist a local/remote selection atomically and reject unknown descriptor IDs.
- [ ] Add the saved-connection picker and lifecycle management for multiple GatewayDiscovery actors.
- [ ] Route session state and every Gateway request/result/mutation by exact connection/profile and add same-ID isolation tests.\n

PAR-0510 owner enforcement follow-up (2026-11-19T15:23Z):
- [x] Resolve session row owners against registered saved connection descriptors and refuse unknown or non-selected tagged owners before session actions send a Gateway command.
- [x] Add explicit GatewayDiscovery shutdown that retires event delivery and closes command/worker channels; document the in-flight HTTP and network-attach limits.
- [ ] Integrate a saved-connection picker and multi-connection discovery with generation/owner fencing.
- [ ] Key session views and pending operations by connection, profile and session; carry owner through requests/results and prove same-ID isolation.


PAR-0510 connection-owned resume progress (2026-11-19T16:41:18Z):
- [x] Scope session pane IDs, persisted metadata, close/restore and view cache identity by stable Gateway connection plus profile/session.
- [x] Fail closed when the selected saved remote Gateway has no endpoint-matched token or OAuth session; do not start the local Gateway under a remote owner ID.
- [ ] Add the saved-connection picker and lifecycle management for multiple GatewayDiscovery actors with draft preservation, pending-operation handling, and stale-result fencing.
- [ ] Prove reattach against a live Hermes gateway during an in-flight turn, actual offline/reconnect behavior, and source-paired Windows behavior.
- [x] Attribute `SessionResumed` to its discovery connection and fence resume results and peer transcript refresh by that owner.
- [x] Add same-profile/same-session cross-connection pane isolation and persistence regression coverage.
- [ ] Add the saved-connection picker and concurrent discovery actor lifecycle/generation fencing.
- [ ] Carry exact owner routing through every remaining session request, result and mutation; validate with live Gateway reconnect behavior and Windows/source-paired evidence.


PAR-0511 replay-gap recovery progress (2026-11-19T16:58:47Z):
- [x] Detect `session.replay_gap` and request an authoritative resume for the uniquely matched active session or open pane.
- [x] Preserve transcript/draft state, keep connection/profile owner scope, and coalesce duplicate gap events while a resume is pending.
- [ ] Add automatic WebSocket reconnect and validate replay semantics against a live Hermes Gateway.
- [ ] Verify ambiguous-owner/offline failure behavior and collect installed-Windows, source-paired, and formal acceptance evidence.


PAR-0062/0063 composer attachments (2026-11-19):
- [x] Add native multi-file picker for an active session and create a blank session before picking on New Chat.
- [x] Upload image bytes through `image.attach_bytes` and files through `file.attach` data URLs; cap uploads at the pinned 16 MiB browser limit.
- [x] Bind attachment requests/results to the selected session/profile, preserve per-session composer state while switching, and prepend returned refs to prompt text.
- [x] Add restart-safe prepared-image draft journal and explicit Restore action that never sends automatically. The data is profile/session scoped; live attachment validity after restart remains open.
- [x] On a definitive `session not found` upload refusal, resume the exact stored session under its profile, publish the runtime rebind, and retry the same already-read image/file payload once. Mismatched/missing resume identity fails closed; ambiguous timeouts and non-stale refusals never retry. EV-0125 and loopback actor/app regressions cover the flow.
- [x] Route focused-composer clipboard image paste into the existing file/image upload pipeline. Native egui supplies `PasteImage` only when no usable clipboard text exists; staging is atomic, verified, and bounded to 16 megapixels/16 MiB (EV-0126).
- [x] Render accessible 32×32 image thumbnails in the composer through the bounded preview/cache path; focused rendered UI and texture-cache tests pass (EV-0174).
- [ ] Complete remaining attachment behavior: verify images and remote/container/unknown/mismatched filesystem paths use bytes; use inline `@file:` only when exact-session metadata proves a local loopback gateway, local terminal backend and matching absolute path style; validate authenticated live Gateway outcomes and packaged Windows/source-paired behavior. Multi-file OS drops stage absolute local paths and bounded pathless payloads into the composer upload flow; headless byte-staging, name-sanitization, image-extension inference and app-owned cleanup tests pass (PAR-0062 partial).
- [ ] Validate Gateway RPC success/refusal/offline paths against the pinned backend, then collect installed-Windows and source-paired acceptance evidence.

- Terminal capabilities are partial: the native app has an explicitly started, line-oriented local shell; text selection appends to chat without sending; and Hermes process snapshots and live events merge into a collapsed-by-default read-only section. Full-screen local TUI/key-by-key input, authenticated live Gateway behavior, packaged Windows, and formal source-paired acceptance remain open. PAR-0067 now supports caret-based inline suggestions, including a live namespaced Agent Plugin skill suggestion that inserts into surrounding prose without sending; token-only replacement, click and keyboard selection, and panel-scoped request/result fencing are covered. Directive-chip interactions, suggestion caching, special local commands, offline/refusal and delayed-response cases, packaged Windows, physical-window behavior, and source-paired acceptance remain open.
- PAR-0040 now has a headless assertion for the accessible Copy action and full fenced-code clipboard payload. Still open: convert valid `@url:` references to literal URLs, physical Windows clipboard validation and fixed-source acceptance.
- PAR-0068 source audit found pinned rich-chip hover actions for URL/session references, with a 500 ms transit grace period and mousedown suppression to preserve editor selection. Native composer is plain TextEdit and has no directive preview router; defer until it has a safe token/chip interaction model.
- PAR-0058 transcript find is now mapped partial: native case-insensitive search, count, keyboard stepping, Escape and whole-card highlight cover loaded transcript rows. Search across the full rendered chat view, per-substring highlight, other panes, physical Windows and fixed-source acceptance remain open.

- PAR-0057 remains partial: pinned around-row history reveal now uses the shared prompt-index predecessor and pages the index until it reaches the visible anchor. Older windows merge only when their message offsets are contiguous; a separated older page replaces the visible window. Headless regressions pass. Still open: explicit cancellation/latest-request replacement, scroll-anchor preservation through physical Windows input, authenticated Gateway behavior, packaged Windows behavior and source-paired acceptance.

- PAR-0041 remains partial: group consecutive native tool rows into pinned-style run summaries, add live activity ticker and persisted disclosure behavior, and expand specialized tool renderers. Then validate live Gateway and source-paired Windows behavior.
- PAR-0044 is partial: native tool rows show bounded local or authenticated remote image previews and an accessible enlarge window. Remaining work is data URLs, full-resolution remote images, zoom/pan, retry, live Gateway, Windows and source-paired acceptance.

- PAR-0251 is partial: add dedicated headless Skills row rendering and match pinned usage ordering, then cover profile switching, unavailable/error behavior and source-paired Gateway acceptance. Keep skill toggles/details/install/update as separate requirements.

- PAR-0252 now matches pinned field filtering and usage-descending/name ordering; remaining work is rendered search interaction, locale-sensitive ties, profile switching and live/source-paired acceptance.

- PAR-0254 now covers individual and profile-wide Skill enable/disable, plus disable-unused based on pinned usage counts. Bulk writes serialize one confirmed profile-scoped update at a time, stop on denial, and fence stale profile receipts. Skill edit/lock/archive, install/update gaps, live Gateway behavior, packaged Windows interaction and source-paired acceptance remain open.
- PAR-0255 now opens the selected installed skill's content and source path through profile-scoped Gateway access. Skill edit/lock/archive, hub install/update, live Gateway behavior, packaged Windows interaction, and source-paired acceptance remain open.
- PAR-0258 now provides the batch “Update installed” action with profile-scoped admission, bounded live action logs, receipt-PID/status fencing and a success refresh. Remaining: update checks and per-skill update controls, cancellation/recovery after uncertain admission, live Gateway/Windows/source-paired validation.

**Latest scoped progress (2026-11-19):** PAR-0267 now reads the pinned Desktop REST catalog contract, including credential prompts and bootstrap metadata. PAR-0268 adds a profile-fenced install form with masked required fields, the exact install payload, secret-safe errors, synchronous refresh, and background action polling. PAR-0043 projects live tool progress into profile/session-scoped running transcript rows and clears stale updates on completion or failure. PAR-0042 exposes formatted raw Arguments and Result behind an Advanced-mode disclosure. PAR-0044 now previews tool images and opens an accessible enlarge window. Live Gateway behavior, authenticated remote behavior, physical Windows interaction, and source-paired acceptance remain open.

- [ ] Complete PAR-0050 cut-off response continuation with live Gateway and packaged Windows verification; the accessible truncated-only action, safe session submit, and draft fallback have headless evidence (EV-0077).

### PAR-0067 inline skill suggestions and panel ownership (2026-11-25)
### PAR-0067 rendered multi-pane focus handoff (2026-11-25)

The existing side-by-side profile session UI test now switches focus between both rendered composers while inline skill suggestions are active. It verifies that the focused pane receives a distinct composer owner, the prior pane's suggestions disappear, a new skill query belongs to the focused pane, and neither interaction submits a prompt. A dedicated test-result record, EV-0183, binds this behavior to the source commit. Explicit late Gateway response-after-blur, authenticated live Gateway, packaged Windows and source-paired acceptance remain open.


Inline slash triggers after whitespace now request skill suggestions at the caret. Selection replaces only the slash token, preserving the prose before and after it; click, arrows, Enter and Tab update only the draft. Stable panel-scoped composer IDs prevent another visible pane from clearing or taking over the focused query, and late Gateway results are rejected after ownership changes. A stale egui caret is clamped to the shortened draft. Focused headless UI/helper coverage and the full workspace suite pass. Remaining: directive-chip interaction, suggestion caching/invalidation, special local `/skin` and session commands, authenticated live Gateway, rendered two-pane focus switching, packaged Windows behavior and source-paired acceptance.

### PAR-0512 — Deduplicate canonical Gateway event sequences (2026-11-22)

Canonical Gateway frames with a session, replay epoch, and sequence now pass through an owner-scoped bounded deduplicator before event handlers can change transcript or agent state. Exact identities include the Gateway connection and profile, so equal sequence values across owners do not suppress each other. Unsequenced legacy events preserve their existing behavior. The cache holds 8,192 recent identities; retransmissions older than that window can be processed again.

Validation: PASS three focused tests for duplicate suppression, owner/epoch/connection isolation, legacy compatibility, and bounded retention; full locked suite (533 library + 15 protocol + 3 launcher); all-target check, rustfmt and diff checks. The capability progress overlay now records PAR-0512 as partial with exact evidence and limitations. Live Gateway reconnect/replay and pinned-source formal acceptance remain open.


### PAR-0051 failed-turn edit update (2026-11-22)

The next additive slice supports editing failed user prompts that lack durable row IDs. A stable local submission ID and immediate assistant error are revalidated; resubmission uses plain `prompt.submit` with no history truncation. The user/error pair changes only after admission, later transcript entries and the composer stay intact, and definitive refusal preserves the failed turn for another edit. Focused rendered/submission/admission/refusal tests pass. Full validation, live Gateway, packaged Windows, and pinned-source acceptance remain open.


PAR-0051 failed-turn update: full locked tests (543 library + 15 protocol + 3 launcher), all-target check, progress, continuity and package validators now pass. This adds headless evidence only; live Gateway, packaged Windows and formal source-paired acceptance remain open.


### PAR-0051 missing durable row-ID recovery — 2026-11-22

Eligible prior user messages without a local durable row ID now use bounded profile-scoped /api/sessions/{id}/messages history lookup. Exact unique matches can use the existing confirmed truncating edit. Duplicate matches resolve only for a locally and durably newest user turn; failures and ambiguity use ordinary prompt.submit. Stale result ownership is rejected. Adjacent full pages now overlap by one persisted row; a changed boundary fails closed to ordinary prompt.submit. Headless regressions and the full suite pass. Remaining: single-page/post-lookup history races, authenticated live Gateway, packaged Windows interaction, and fixed-source acceptance.

PAR-0051 offset-page mutation guard: full locked tests pass (598 library + 15 protocol + 3 launcher), all-target check and 19/19 task continuity tests pass. The additive change preserves the current edit, attachment, confirmation, recovery and admission behavior. EV-0116 records partial evidence for overlap and shifted-boundary refusal; the pinned endpoint has no snapshot cursor, so writes during a single-page read or after lookup remain open.


### PAR-0514 — Answer server-initiated approval requests — 2026-11-22

The existing approval card's permitted choices now have a headless regression proving `once` and `deny` reach the originating Gateway request with its exact request ID and profile; unsupported choices send nothing. Same-socket actor response and generation-scoped receipt tests cover the Gateway path. EV-0117 records partial evidence. Remaining: authenticated live Gateway approval flow, packaged Windows interaction, and formal pinned-source acceptance.


### PAR-0515 — Answer Gateway clarification requests — 2026-11-22

The existing clarification card now has app-to-Gateway regressions for ordered single/multi-select `clarify.lock` answers and Skip on the exact originating request. Pinned source confirms the final lock settles the batch with its answers; existing actor fixtures verify same-socket routing and lock receipts. EV-0118 records partial evidence. Remaining: authenticated live Gateway, packaged Windows interaction, and formal pinned-source acceptance.


PAR-0060 implementation update (2026-11-22): atomic bounded text drafts now restore by connection/profile/session, clear when empty, and remain protected from view-cache eviction. Six focused tests and the full 556 + 15 + 3 Rust suite pass. Source-paired acceptance and packaged Windows validation remain open.


PAR-0061 update (2026-11-22): rendered model selection now has headless evidence that accepted changes, refusal, confirmation-required and stale profile receipts preserve unsent text and attachment chips. A stale receipt no longer clears the current pending mutation. Full locked suite passes (557 + 15 + 3). Live Gateway, packaged Windows and pinned-source acceptance remain open.


### PAR-0521 — Withdrawn Gateway request handling (2026-11-22)

Native clears only the matching approval or batch-clarification prompt when Hermes emits `request.cancel`; a supplied profile must also match the prompt owner. Missing/unknown IDs are safe no-ops. Remaining: sensitive prompt handlers, authenticated live Gateway, packaged Windows interaction, and pinned-source acceptance.


### PAR-0522 — Unknown Gateway response outcomes (2026-11-22)

Native approval, clarification, and clarification-lock responses now preserve ambiguous transport outcomes as unknown, distinguish them from explicit Gateway refusals, keep the affected prompt visible, and block unsafe resubmission. Disconnects preserve the in-flight response state. Remaining: apply a typed uncertainty policy to other mutating Gateway commands, then validate live Gateway, packaged Windows, and pinned-source acceptance.

### PAR-0523 — Gateway/profile ownership for prompts (2026-11-22)

Approval, single-question clarification, and batch-clarification prompts now retain the Gateway connection and profile that delivered them. UI keys include owner identity, so duplicated request IDs on different Gateways do not collide; rendering, answering, response receipts, and request cancellation are fenced to the owner. Headless tests pass for stale-owner rejection, reused IDs, connection-tagged events, owner-specific cancellation, and existing prompt UI. Other mutating Gateway operations still need a full ownership audit; live Gateway, packaged Windows, and formal pinned-source acceptance remain open.

### PAR-0524 — Prevent stale profile-scoped request receipts — 2026-11-22

Gateway answer commands and ServerRequestAnswered receipts now retain the prompt profile. Receipt application requires the exact (connection_id, profile, request_id) tuple; an unscoped receipt on a tagged connection does not clear a prompt. Headless approval-owner and Gateway actor regressions pass. Other mutating Gateway operations, authenticated live Gateway behavior, packaged Windows behavior, and formal pinned-source acceptance remain open.
### PAR-0525 — Expose profile secret-redaction setting — 2026-11-22

Native Settings now exposes Hermes' security.redact_secrets setting per profile. Reads and writes use the authenticated profile-scoped /api/config path; absent values default on, while an explicit opt-out is retained. Hermes owns detection and log formatting, so the native log viewer does not impose an unconditional second redaction policy. Headless config/UI tests pass. Pinned source tests could not run in the available Python environment because  ruamel.yaml is missing; live Gateway and packaged Windows behavior remain unverified.

### PAR-0526 — Distinguish permission rejection from network error — 2026-11-22

The chat error card now uses Hermes' structured `error_surface` layer/code to distinguish provider policy/safety refusal and invalid credentials from provider timeouts, unreachable custom endpoints and dropped network streams. Raw server details stay in the collapsed Details section. Headless rendered coverage passes; authenticated live Gateway events, packaged Windows behavior, and source-paired acceptance remain open. Current evidence coverage is 113/176 chat/tool rows and 111/499 broad inventory rows; these are not completion percentages.

### PAR-0527 — Reject malformed successful session refreshes — 2026-11-22

The sidebar parser rejects `{}` and `{"recents":{}}` as malformed instead of treating them as authoritative empty lists. A malformed all-profile refresh leaves cached sessions intact and surfaces the parse error. Valid authoritative empty lists and source-shaped explicit profile failures remain accepted. Focused headless tests pass; authenticated live Gateway and packaged Windows behavior remain open.

### PAR-0528 — Select model and reasoning before the first prompt — 2026-11-22

New Chat loads the selected profile's model catalog and allows manual model/provider and reasoning choices before creating the first session. The create payload carries these values only when the active connection and profile match the selection. “Use Hermes default” omits model/provider, preserving backend profile policy. Settings → Main model now saves the profile default for future sessions through `/api/model/set`; Hermes-required confirmation is explicit, while denied and stale-connection receipts leave the visible default unchanged. Headless rendered UI, Gateway HTTP contract, and owner-fencing tests pass. Remaining: authenticated live Gateway behavior, packaged Windows interaction, and formal pinned-source acceptance.

### PAR-0516 — Answer Gateway sudo requests securely — 2026-11-22

Headless app and same-socket Gateway tests now cover the masked ephemeral password flow, exact request/profile response, empty-value refusal, strict connection/profile cancellation ownership, and unknown-outcome no-resend behavior. The actor routes `sudo` instead of returning method-not-found. EV-0119 is partial: authenticated live Gateway, packaged Windows, formal pinned-source acceptance and transient secret allocation during JSON-RPC serialization remain open.

### PAR-0517 / PAR-0520 — Vault unlock prompts and server-request advertisement — 2026-11-22

The native UI now handles `vault.unlock_prompt` with a masked, session/profile/connection-owned master-password card. Unlock responds to the exact request with `{value: password}`; “Keep locked” sends an empty value. Cancellation is exact-owner scoped, route changes and disconnects clear app-owned input and egui undo history, unknown write outcomes prevent retries, and a same-ID replay can only restore a blank card. Local and remote Gateway attachments now advertise `server_requests: true` without granting remote connections `desktop_local`; unhandled methods still receive -32601. EV-0120 and EV-0121 remain partial pending authenticated live Gateway and packaged Windows verification; serialized transport copies are transient ordinary JSON values.


### PAR-0508 — Bounded Gateway reconnect and backoff — 2026-11-22

The primary Gateway actor now retries transient attach and transport failures with the pinned 300 ms full-jitter exponential schedule, capped at 15 seconds. Attempts reset after the socket stays open for five seconds. HTTP 401/403 and saved-auth mode errors stop retries; a changed profile/instance owner fails closed. Shutdown cancels the retry wait. After reconnect, profile/session/replay-epoch cursors request `session.events.since`; only strictly matching events are forwarded. Reconnect never replays an outcome-unknown `prompt.submit`, and queued old-socket commands are discarded.

Validation: loopback fixture covers a transient attach failure, accepted prompt followed by a forced TCP drop, exact scoped event replay, invalid-session rejection, live event continuation, and one prompt submission only. Backoff tests cover jitter bounds/cap, stable reset, auth stop and shutdown cancellation. Full locked suite passes 617 + 15 + 3; all-target check, formatting/diff and 19 continuity checks pass. EV-0122/PAR-0508 and EV-0123/PAR-0511 remain partial pending authenticated live Gateway and packaged Windows acceptance. Known gap: auxiliary HTTP/profile workers keep the first API endpoint after reconnect; endpoint changes require a worker rebind.

### PAR-0503 — Preserve the pinned Desktop local Gateway grant

The native local UI currently follows the pinned Desktop main-window path: `hermes gateway ensure --json`, then an interactive `scope=host` ticket before dialing. The public third-party `hermes gateway attach --json` command returns a profile-scoped ticket instead. It can support one-profile chat, tools, skills and plugins, but sibling session list/resume/submit/control return `profile_mismatch`; `profiles.list` on a profile ticket cannot expose sibling session previews. Keep the working host-scoped shared connection so existing profile switching and aggregate recents continue to work. A separate one-profile attach mode would need its own explicit connection descriptor and fake-CLI coverage before claiming PAR-0503 complete. Authenticated live Gateway and packaged Windows behavior remain unverified.


### PAR-0509 — Resume saved sessions with the correct profile

Existing native code and headless regressions already cover profile routing, returned-session identity checks, Gateway/profile/request fencing, in-flight refusal recovery, and opening a saved session without submitting a prompt. PAR-0509 is now mapped as partial rather than unknown. Authenticated live Gateway, packaged Windows cold-start resume and formal source acceptance remain open.

- [ ] Add Hermes Free sign-in host flow for free_tier_* recovery. Current native behavior gives code-specific explanation, offers model selection, and permits retry only when the Gateway marks the failure retryable; authenticated live Gateway and source-paired checks also remain open.

### PAR-0071..0082 follow-up — session lifecycle and secure auth prompts

- [x] Add saved-session branching through the pinned revision/generation-fenced `session.mutate` contract; exact retries reuse the original request identity, confirmed branches open the child, and the parent remains unchanged. Headless contract and UI tests pass.
- [ ] Add branch-from-transcript-position behavior and validate saved-session branching with an authenticated Gateway and packaged Windows app.
- [x] Implement pinned foreign-session list, bounded preview and explicit Continue/Open import for Claude Code and Codex. The result is owner/request fenced, import is idempotent, and only the returned Hermes session ID opens. Headless tests pass.
- [ ] Validate foreign-session import with an authenticated Hermes Gateway and packaged Windows app; PAR-0082 remains partial until live/source-paired acceptance.
- [x] Implement pinned `secret`, `vault.code`, and `vault.save_login` request cards with same-socket responses, owner fencing, ephemeral secret handling, masked inputs, and no-resend behavior after unknown writes; headless tests pass.
- [ ] Verify the three prompt types and saved-session branch against an authenticated Hermes Gateway and packaged Windows app.

### PAR-0518 — Session-scoped MCP and connector setup operations

- [x] Parse bounded `connection.request` and full `connection.update` snapshots; attach setup state to the originating tool row, ignore stale sequences, render pending approval/skip/authorization/setup-input controls, and send the pinned `connection.respond` RPC through the owning Gateway actor. Secret fields are masked, retained only in zeroizing memory drafts, and excluded from transcript and receipt/debug projections. Local parser, reducer, actor, and headless UI tests pass.
- [x] Hydrate pending connection operations from session resume snapshots into the matching tool row without duplication or sequence rewind; safely reissue one failed/expired connector or MCP target on its existing open operation, and clear unknown retry state only after a newer authoritative snapshot. Headless tests pass.
- [ ] Complete connector-directory actions and validate the full setup flow against an authenticated Hermes Gateway and packaged Windows app; PAR-0518 remains partial pending live and source-paired acceptance.

### PAR-0086 — Concurrent profile sessions

- [x] Keep same-ID sessions separate by Gateway/profile owner and render their transcripts and drafts in side-by-side Dock panes.
- [x] Scope each composer widget identity to its owning Gateway, stored session ID and profile; headless interaction coverage types into both composers independently.
- [x] Reject a pane from a different active Gateway with an actionable switch-connection state while preserving the active chat.
- [ ] Validate actual Gateway prompt routing and packaged Windows behavior; PAR-0086 remains partial until live and source-paired acceptance.

### PAR-0088 — Read-only historical sessions

- [x] Recover an unresolved-owner transcript by stored session ID and render it read-only; block prompt/session mutations until explicit profile selection and successful live resume.
- [x] Keep ordinary live-resume errors from silently opening historical fallback; validate headless owner and transport fences.
- [x] Add explicit older-page controls for the cursor-capable read-only path; failed initial reads can be retried without silently re-resuming or mutating the historical session.
- [ ] Verify authenticated live Gateway and packaged Windows behavior; keep PAR-0088 partial pending source-paired acceptance.

### PAR-0090 — Opaque-cursor transcript reads

- [x] Use `session.transcript` with opaque cursors for unresolved-owner read-only transcript pages; preserve endpoint and cursor fences, merge duplicate boundaries, honor reset/exhaustion, and keep the primary prompt lane responsive during reads.
- [ ] Extend the cursor read path to known-owner paging and verify authenticated live Gateway, packaged Windows behavior, and formal source-paired acceptance; the capability remains partial.

### PAR-0513 — Replay-gap detection and authoritative recovery

- [x] Convert an explicit `snapshot_required: true` replay response into the pinned profile/session-scoped `session.replay_gap` event; clear only the stale cursor and suppress unusable replay rows.
- [x] Verify the loopback transport event metadata and retain owner-fenced snapshot recovery tests that preserve transcript/draft and never resubmit a prompt.
- [ ] Verify authenticated live Gateway and packaged Windows behavior; keep PAR-0513 partial pending runtime and source-paired acceptance.


### PAR-0263 — MCP server credential writes
- [x] Add masked per-server credential entry through the profile-scoped pinned RPC; validate redacted receipts, accessible entry, stale-owner fencing, and unknown-outcome refresh gating.
- [x] Add accessible environment passthrough rows to the stdio create form; serialize names as `${NAME}`, split exact imported self-references, validate variable names/duplicates, and cover add/remove plus payload/import round-trip. Full locked suite passes 825 library + 17 automation + 3 launcher tests.
- [x] Verify one model-driven `mcp__codex_par0263_live__probe_ping` invocation through a fresh Hermes Native chat using OpenRouter DeepSeek Flash; the transcript displayed the actual `MCP_PROBE_OK` tool result. See `artifacts/agent-ui/mcp-agent-turn-20261127.json`.
- [x] Keep MCP management reachable at standard window height by bounding the connector directory and adding a dedicated MCP view; headless UI form and credential-entry harnesses pass at 1440×900.
- [x] Validate native-UI-driven credential persistence against a live isolated profile using a synthetic credential. The UI reported a successful save and environment-variable name without echoing the value; see apps/hermes-native/artifacts/agent-ui/mcp-native-ui-credential-20261128.json.
- [x] Drive the MCP HTTP Add form through an integrated egui-to-Gateway loopback test; verify profile-scoped `mcp.servers.add`, bearer-secret separation, success receipt, inventory update and secret clearing. Five focused `mcp_server_add` tests pass. Live Gateway reload and tool discovery are now verified for the same native-UI-added server; packaged Windows acceptance remains open.
- [x] Drive the MCP stdio Add form through the headless native UI against a fresh isolated Hermes Gateway profile; the live `Test MCP server` action returned connected with one discovered `probe_ping` tool. Sanitized evidence: `artifacts/agent-ui/mcp-live-ui-add-20261130.json`. The Gateway was stopped and no matching processes remain; temp-profile cleanup was rejected by automatic approval review, so synthetic test files remain inactive under TEMP. Follow-up: same profile passed `reload.mcp` and `tools.list`, which exposed `mcp__par0263_native_ui_live__probe_ping`; receipt `artifacts/agent-ui/mcp-live-ui-reload-tools-20261130.json`, UCM `EV-0187`.
- [x] Verify the packaged Windows UI can save a stdio MCP server, reload it into MCP management, and run its Test action successfully with one discovered tool. Receipt `artifacts/agent-ui/portable-mcp-ui-add-test-2026-11-30.json`, UCM `EV-0188`. The Gateway stopped with zero active agents and no matching Gateway/fixture processes. OAuth, server removal, cold restart, source-paired acceptance and provider-backed package workflow remain open.
- [x] Verify one no-tool OpenRouter DeepSeek Flash turn through the native headless UI; the assistant returned exact `OPENROUTER_OK`. The model options were ready and listed two providers. Evidence: `apps/hermes-native/artifacts/agent-ui/live-openrouter-key-verified-2026-11-28T22-47-48-489Z.json`.
- [x] Invoke the text-only `humanizer` Skill through a native headless Hermes chat; the skill result and assistant rewrite appear in the transcript. Evidence: `apps/hermes-native/artifacts/agent-ui/live-humanizer-skill-result-2026-11-28T23-20-57-780Z.json`. The first attempt failed before agent initialization because an auto-started Gateway did not inherit the key; after checking the terminal failure, the isolated Gateway was restarted with the key inherited only in process environment and a successful new Skill turn completed.
- [x] Canonicalize the local Gateway `default` profile alias to its absolute endpoint home identity when merging live and stored session lists; regression confirms one same-owner row remains while a named sibling profile stays distinct.
- [x] Canonicalize the same local alias during HTTP session loading and sidebar refresh replacement; regression keeps sibling profiles intact and retains cached rows when the default profile reports an explicit failure.
- [x] Re-run the prior session list against the corrected binary in a disposable live Gateway: 9 visible row labels map to 9 distinct session IDs; open-session identity reports Connected/matching with no pending work. The disposable Gateway was stopped after verification.
- [x] Complete one live tool-backed coding assignment after the DoofusDock refresh; four fixture tests passed and only the authorized source fixture changed.
- [ ] Validate OAuth, in-flight approval/clarification recovery, concurrent sessions, packaged Windows behavior, source-paired acceptance, and live tool approval/clarification before claiming full agent-workflow acceptance.
- [x] Verify completed-session cold Gateway restart/resume through fresh Hermes Native processes before and after a profile-scoped Gateway stop/start; restore 9 messages, maintain 13 unique session rows and matching profile identity, with no pending work or prompt replay. Receipts: apps/hermes-native/artifacts/agent-ui/cold-gateway-resume-before_gateway_restart-2026-11-29T20-12-01-643Z.json and apps/hermes-native/artifacts/agent-ui/cold-gateway-resume-after_gateway_restart-2026-11-29T20-19-32-472Z.json.

- [x] PAR-0263 follow-up: pointer-event automation and the MCP Set API key flow were verified headlessly against the isolated live profile with a synthetic credential; the editor opened and saved without echoing the value. The dedicated OpenRouter key was used only in a disposable Gateway process environment; one live DeepSeek Flash chat and one harmless Skill invocation now pass. The failed provider-setup turn and the 256 KiB UI-tree response cap are recorded; no key value is stored in evidence.

### DoofusDock continuous integration and conversational A2UI (2026-11-29)

- [x] Fetch and compare upstream `main` with all root/native/rev1 dependency pins. Current upstream and consumed revision both resolve to `7db517938841b55216a5f4fab669d21667cf7c48`.
- [x] Verify vendored core, presentation, render-egui, and UCM source against that revision; preserve the declared Hermes GroupRail/group-minimize overlays.
- [x] Add deterministic status/capability crosswalk and unit-tested revision/vendor audit plus fail-closed three-way update preparation.
- [x] Add headless scheduled/manual CI that validates an isolated candidate and promotes it to `main` only after every check passes.
- [x] Execute a hosted manual CI run: run `46377848744` passed its upstream pin, vendor, lockfile, UCM/API, and URNE checks with `result=no_update`.
- [x] Verify the first every-main-push run: hosted run `46449991202` completed successfully, passed pin/vendor/lock audit, UCM/public API comparison, URNE comparison, and sync tests; update-only build/test steps skipped because the upstream pin was current.
- [ ] Verify the `v*` release-tag trigger in GitHub; confirm release validation cannot promote changes.
- [ ] Integrate A2UI v1 surfaces into Hermes assistant message streaming with structural validation, session/message/surface ownership, restoration, and Dock detachment.
  - [x] Initial transcript slice: complete assistant `a2ui` / `a2ui-jsonl` fences are bounded to 256 KiB, validated by the pinned DoofusDock catalog/adapter, hidden from prose rendering, rendered inline, and cached by profile/session plus message index. Transcript content remains the restoration source; incomplete fences stay visible. Focused tests pass 4/4.
  - [x] Stream valid, newline-terminated A2UI events into the inline surface before the assistant closes its fence; keep the open protocol text visible, defer incomplete JSON fragments, and preserve the disabled-control boundary. Focused tests pass 7/7.
  - [ ] Add persistent interactive snapshots, compiled theme inheritance, detach-to-Dock, and restoration after window/session changes.
- [ ] Route interactive surface events through Hermes authorization, expose state in URNE/Debug Bridge, and implement explicit promotion into reusable applications.
- [ ] Validate charts, tables, calculators, forms, configuration editors, task trees, dashboards, accessibility, reduced motion, and persisted/restored surfaces with native UI plus live agent acceptance.


### Continuous DoofusDock integration — private upstream access (2026-11-29)

The workflow and source-sync audit are committed on `main`. First dispatch `46250084654` failed at upstream checkout because `robertheadley/doofusdock` is private. The workflow now reports the missing `DOOFUSDOCK_READ_KEY` secret before attempting checkout, and README instructions specify a repository-scoped read-only deploy key. Credential provisioning was blocked by automatic approval review; no key or secret was created. A local read-only key is still not available. The workflow itself remains unverified until the repository secret is configured; candidate validation has since passed locally in isolation.

**Approval workflow evidence (2026-11-30):** accessible approval UI and Gateway actor now pass together in an in-process loopback test; see inbound_approval_ui_response_reaches_the_same_mock_gateway_socket. This remains fixture evidence. Authenticated live approval, packaged behavior, and approval/clarification restoration across reconnect remain release gates.

**Pending approval/clarification recovery (2026-11-30):** implemented mock-proven reconnect handling for server requests returned in the pinned Gateway's per-session open_requests replay response. The app restores matching owner-scoped cards, preserves clarification drafts, and waits for a fresh user action. Authenticated live Gateway and packaged Windows recovery acceptance remain open.


### DoofusDock synchronization follow-up (2026-11-30)

- [x] Refresh the isolated Hermes candidate from DoofusDock `197d1ff` to `7db5179`; regenerate the exact-revision UCM manifest and preserve vendor overlays. Hermes workspace tests pass 863/863, with locked workspace/rev1/vendor checks, formatting, Clippy, package tests, and vendor contract suites recorded in the candidate receipt.
- [x] Preserve separate pre-refresh source review and post-refresh pin/vendor proof; add deterministic UCM/public-API and URNE projection diffs, duplicate-identity validation, atomic reports, and a revisioned URNE baseline.
- [x] Record the new `render.theme.animated_slot_reuse` capability as framework-integrated and Hermes-runtime-deferred.
- [x] Configure scheduled/manual workflow to run from `main` and promote only validated updates using a normal fast-forward push; branch protection or a non-fast-forward race fails closed.
- [x] Verify a hosted manual run with the private upstream read key and Actions write permission; run `46377848744` passed with no upstream update. The earlier scheduled run `46272127893` failed closed when the key was absent.
- [x] Add a no-clone session-startup pin check, every-main-push compatibility audit, and full locked test/contract validation for release tags. Main-push and release-tag event behavior still needs its first hosted receipt.
- [x] Reuse the upstream incremental A2UI parser directly while preserving Hermes fence extraction, size limits, adapter ownership and read-only controls; focused streaming/cache tests pass 11/11. Live Gateway and packaged acceptance remain open.
- [x] Add a read-only Capabilities → DoofusDock status tab with committed consumed/available revisions, framework/runtime state counts, deferred capability list, and validation step outcomes; query route and typed action restore/select the tab (headless 2/2).
- [ ] Add a Hermes-owned URNE integration projection and authenticated Debug Bridge exposure for the integration snapshot; the tab and current file artifacts remain repository snapshots.
- [ ] Record a structured upstream integration request if a future audit finds a framework-owned gap; no new blocking framework request was identified in this refresh.
- [x] Rebuild the portable package with durable transcript tool-result projection and complete the isolated model-backed coding assignment. The package connected through the native UI, read both fixture files completely, patched only `calc.py`, passed four unit tests, and produced a reviewed screenshot; acceptance evidence is bound to the persisted session transcript.

- [x] Refresh DoofusDock through a deterministic isolated candidate and promote `6d37c514` after hosted run `46705839673` passed the source/API/UCM/URNE, lockfile, build, formatting, Clippy, Hermes and framework contract gates. Exact pins and vendor bytes pass the local no-drift audit.
- [x] Build portable Hermes commit `42a3ac89` and verify the native UI's local stdio MCP add → tool discovery → explicit connection test → confirmed removal → cold relaunch lifecycle. Receipt: `apps/hermes-native/artifacts/agent-ui/portable-mcp-lifecycle-42a3ac89-2026-12-01T19-29-38-304Z.json`; PAR-0263/0264/0266 remain partial because other transports, authentication and cleanup scenarios remain open.
- [ ] Validate the newly detected DoofusDock upstream revision `89f245932ca608c41f2897375d33cd4b93678879` through the isolated source crosswalk and hosted candidate gates before changing the consumed pin or building the next package.
- [ ] Continue A2UI runtime integration: persist interactive state, route events through Hermes authorization, expose state in URNE/Debug Bridge, detach to Dock panels and support explicit application promotion. Validated inline streaming remains read-only.


### Approval and clarification recovery follow-up — 2026-12-01

A pending packaged acceptance exposed an RPC interleaving gap: a server prompt arriving while the native WebSocket actor awaited another RPC was being declined by the generic response reader. Supported prompt methods are now routed to the UI event channel during that wait. The loopback fixture also keeps serving concurrent RPCs, creates a replay cursor before approval, and exercises the pinned no-flag `--discover` attach mode. A dirty-source packaged recovery run completed both cycles and verified approval replay, no automatic answer, staged clarification preservation, and explicit confirmation. Exact committed-source package validation is still required. Authenticated live Gateway and source-paired acceptance remain open.


### Approval and clarification reconnect acceptance — 2026-12-01

The committed-source portable package now passes the loopback mock-Gateway recovery scenario from `1a175660f99457e3236f31bd33f486f617282a1e`. Both pending server prompts reconnect and replay with preserved request IDs; approval still requires a new user choice and clarification still requires explicit confirmation. Receipt: `apps/hermes-native/artifacts/agent-ui/package-approval-clarification-2026-12-01T04-05-16.694Z.json`. PAR-0514 and PAR-0515 remain partial: authenticated live-Gateway/provider-backed behavior, physical Windows interaction, and source-paired acceptance are still open.

## DoofusDock controlled candidate and packaged MCP regression

- [x] Rebuild and rerun package MCP stdio add/test/remove/stop/relaunch acceptance with the explicit `Content-Length: 0` Gateway GET workaround. Exact-main package `9856a5e` / DoofusDock `766febc` passed; receipt `artifacts/agent-ui/portable-mcp-lifecycle-9856a5ea-2026-12-02T00-05-06-644Z.json`. The earlier failure on `1fd55ed` remains preserved as regression history.
- [x] Complete read-only source crosswalks for DoofusDock candidates `e6650f257e83bcf9977b136d279bdc61a53d850b`, `820b0b92ac9787160e4eb62e3ec2a7e0c5f49754`, and `43d448ceea90ca5fd12a42ed768b4ee8d3034d78`; the current report is `docs/integration/doofusdock-update-review.json` (19 changed paths, 7 added public APIs, 14 capability rows; no URNE/Debug Bridge source paths changed).
- [x] Promote DoofusDock `766febcf4ab1f249eba76a348b97c27f13a95371` after hosted run `46768926559` passed all gates; exact promoted Hermes main is `9856a5eabd6f79f3380e86c770551ea854d49572`.
- [ ] Promote the newly audited DoofusDock upstream `43d448ceea90ca5fd12a42ed768b4ee8d3034d78` only after hosted source/API/UCM/URNE, lockfile, build, format, lint, Hermes-test, vendor-contract, and receipt gates pass. The current consumed pin is `766febcf4ab1f249eba76a348b97c27f13a95371`.
- [ ] Evaluate Hermes adoption of canonical UCM widget contracts and A2UI projection while preserving its existing agent-tool authorization path.
- [ ] Keep visualization compile/render adoption separate from agent workflow completion unless Hermes consumes it for an explicit agent-facing capability.
- [ ] After the next framework promotion, rebuild and rerun package acceptance against its exact Hermes main commit; record MCP transports, OAuth, remote auth, credential cleanup, and provider-backed invocation as separate gaps.

## DoofusDock candidate reviewed — 7a4f5ea (2026-12-02)

Exact read-only crosswalk against consumed pin `43d448ceea90ca5fd12a42ed768b4ee8d3034d78`: nine changed paths, two added public declarations (`merge_canonical_widget_library` and `CapabilityLibrary::validate_widget_bindings`), 14 capability rows, no URNE/Debug Bridge changes. The audit is recorded in `apps/hermes-native/docs/integration/doofusdock-update-review.json`. Candidate is not consumed; wait for its hosted integration gates and promotion.

Current package verification is rebuilding from Hermes `main` `78be8fc` / DoofusDock `43d448c`; after it completes, run the headless packaged MCP lifecycle and bind evidence to its exact package and pin.

## Current-main package evidence and DoofusDock 9e0c1ef (2026-12-02)

Exact-main package `78be8fc` on DoofusDock `43d448c` passed headless MCP cold inventory, stdio Add, `probe_ping` discovery, explicit Test, confirmed Remove, two clean stops, and relaunch-empty. Receipt: `apps/hermes-native/artifacts/agent-ui/portable-mcp-lifecycle-78be8fc3-2026-12-02T02-14-04-719Z.json`. Evidence EV-0200/0201/0202 covers Add/Test/Remove; broader MCP modes and provider-backed agent flows remain open. Latest read-only upstream audit is `9e0c1ef5a4af76e26ac51714e721ae2a630f6b3a` against consumed `43d448c`: 12 changed paths, 4 added public declarations, 14 capability rows, no URNE/Debug Bridge paths. Hosted candidate gates and promotion are next; do not change app pins ahead of them.

## Exact-pin MCP package and DoofusDock 65d08bd (2026-12-02)

Package from Hermes main `743b40c` / DoofusDock `9e0c1ef` passed cold MCP inventory, stdio Add, probe_ping discovery, explicit Test, confirmed Remove, two clean Gateway stops, and restart-empty; five state screenshots are distinct. Receipt: `apps/hermes-native/artifacts/agent-ui/portable-mcp-lifecycle-743b40c5-2026-12-02T03-26-55-481Z.json`; UCM EV-0203/0204/0205 cover Add/Test/Remove. Latest read-only upstream candidate `65d08bd2ccacad68d8473e78f32e37f524809e5f` versus consumed `9e0c1ef` has 8 changed paths, zero added public declarations, 14 capability rows, no URNE/Debug Bridge changes, focused on a showcase and docs. Hosted candidate gates remain next. Provider-backed tool turns and other primary agent flows remain open.

## New DoofusDock source audit — 03855f5 (2026-12-02)

Exact candidate `03855f553025d4a0828c117f561caec6cabb9f3b` reviewed against consumed `9e0c1ef`: 13 changed paths, no added public declarations, 14 capability rows, no URNE/Debug Bridge source changes. Framework changes refine UCM-backed A2UI catalog projections and playlist widget schema with contract coverage, alongside demo/docs updates. Hermes has not consumed this candidate; the hosted candidate workflow must pass before pin change. Existing package evidence is bound to Hermes `743b40c` / DoofusDock `9e0c1ef` and remains valid for that pin.

## Latest DoofusDock source review — d49db91 (2026-12-02)

The exact candidate `d49db91d6ee1728224f052ba56adecaa9e5bfae3` was crosswalked against consumed `9e0c1ef`: 13 changed paths, no added public declarations, 14 capability rows, no URNE/Debug Bridge paths. Changes include UCM-backed A2UI component properties/events and playlist schema alignment with contract coverage, plus demo/documentation updates. Hosted exact-tip validation and promotion remain required before pin changes. The latest packaged MCP proof remains exact to main `743b40c` / `9e0c1ef`; broader provider-backed and other agent workflows are open.


## Hosted cross-platform UI automation

The session reorder regression now scrolls virtualized rows into view before semantic queries and covers both date-group reordering plus cross-group rejection. Local Windows evidence is 17/17 automation tests passing; hosted Linux proof is pending the next main-push run. Keep this gate open until that run completes successfully.


## Live provider-backed approval remains open

The acceptance harness now distinguishes an approval/clarification request from generic pending submission. Its local self-check passes. Existing package approval evidence is still mock-Gateway only; live provider-backed approval remains unverified. Run it only after the current DoofusDock candidate is validated/promoted and a package is rebuilt from that exact main commit. Use a disposable TEMP profile/project, inspect the visible command and offered choices, permit only the exact `Allow once` choice for an in-fixture sentinel, and verify the request/result and fixture state.

## DoofusDock current-tip gate

After main 6322f223 promoted b4c2b5b, the read-only pin check found upstream 6ce8909. Current pin/vendor/lock metadata are internally consistent, but the new candidate must complete the source/API/UCM/URNE and hosted validation flow before the next exact package acceptance.


## Live approval viewport acceptance

The live approval harness now scrolls the transcript downward, requires the exact accessible prompt-ID/command label and matching buttons to fit onscreen, and allows the pinned Gateway's 60-second response timeout plus a small margin for acknowledgement. Local syntax and safety self-checks pass. The previous destructive request was correctly left unapproved and must not be retried. Provider-backed approval remains open; the next attempt should use a read-only tool command on a fresh isolated profile.

## Current DoofusDock source candidate

Hermes main `a020e9e9` consumes DoofusDock `498d8039`; exact upstream main is `62a9ea1e`. The read-only crosswalk is recorded in `docs/integration/doofusdock-source-review-62a9.json`. Do not change the pin before the main-push hosted integration workflow validates and promotes the candidate.
