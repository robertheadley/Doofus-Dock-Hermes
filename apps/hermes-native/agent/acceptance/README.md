# Hermes Native live coding acceptance

`live-coding-assignment.mjs` uses the semantic Hermes Native control API and the isolated local Hermes Gateway to run one deterministic file-edit assignment. It requires the prepared test profile and fixture under `%TEMP%\HermesNative-Delivery-Test-*`; it refuses paths outside that temp-only profile/project pair. It snapshots every regular fixture file (rejecting symlinks and bounding file size/count), checks the visible named read/patch/terminal cards, and reads the exact session's Gateway SQLite transcript in read-only mode through `durable-tool-evidence.py`. The extractor pairs result rows to assistant function calls by `tool_call_id` and returns only redacted tool names, file basenames, line ranges, command status, and order. Complete file reads require contiguous, non-truncated line coverage. The harness checks that only `calc.py` changed and `test_calc.py` stayed byte-identical before its independent unittest run. It writes unique before/tools/after screenshots and a JSON result.

If a completed run predates persisted transcript extraction, `--revalidate-existing` can reconcile its result artifact against the same isolated profile's saved session. Set `HERMES_TEST_PROFILE`, `HERMES_TEST_RESULT`, `HERMES_TEST_SCRIPTS`, and `HERMES_TEST_REVIEWED_SCREENSHOT`; the screenshot must be one of the prior run's recorded tool captures and the profile remains constrained to `%TEMP%\HermesNative-Delivery-Test-*`. This mode makes no model call and writes a separate atomic revalidation receipt.

Build the current automation executable first:

```powershell
cargo build --locked -p hermes-native --bins --features agent-automation
```

Set the four environment values to the already prepared isolated fixture, then launch from the repository root:

```powershell
$env:HERMES_TEST_PROFILE = "$env:TEMP\HermesNative-Delivery-Test-<date>\gateway-profile"
$env:HERMES_TEST_PROJECT = "$env:TEMP\HermesNative-Delivery-Test-<date>\project"
$env:HERMES_TEST_EXE = (Resolve-Path .\target\debug\hermes-automation.exe).Path
$env:HERMES_TEST_SCRIPTS = "$env:TEMP\hermes-native-pinned-test-venv\Scripts"
node apps/hermes-native/agent/acceptance/live-coding-assignment.mjs
```

The runner reports provider/model failures, approval or clarification waits, unknown outcomes, changed files, durable tool evidence, and test results separately. A provider error is a failed workflow; session creation or prompt submission alone never counts as coding acceptance. It does not auto-approve server requests. The completion classifier reports approval and clarification requests even while the Gateway submission is pending, so a live acceptance controller can inspect the card rather than wait indefinitely. A successful release gate requires complete reads of both files, the exact read → patch → terminal tool sequence, only `calc.py` changed, unchanged tests, visible named tool cards, and passing fixture tests. `node apps/hermes-native/agent/acceptance/live-coding-assignment.mjs --self-check` runs bounded completion and tool-evidence scenarios without Gateway or model access.

## Cold Gateway restart and completed-session resume

cold-gateway-resume.mjs opens one existing completed session through a fresh Hermes Native automation process. It verifies profile identity, transcript restoration, unique sidebar IDs, and clear submission/approval/clarification state. It never submits a prompt and refuses a profile outside %TEMP%\HermesNative-Delivery-Test-*.

Build first with the command above. Set HERMES_TEST_PROFILE, HERMES_TEST_EXE, HERMES_TEST_SCRIPTS, and a completed local HERMES_TEST_SESSION_ID, then run it once with HERMES_TEST_PHASE=before_gateway_restart. Stop and restart only that profile's Gateway (HERMES_HOME must equal HERMES_TEST_PROFILE), then run again with HERMES_TEST_PHASE=after_gateway_restart. The runner writes a unique JSON receipt for each phase under apps/hermes-native/artifacts/agent-ui/; it does not capture screenshots or call a model.

Example for the prepared disposable profile:

    $env:HERMES_TEST_PROFILE = "$env:TEMP\HermesNative-Delivery-Test-<date>\gateway-profile"
    $env:HERMES_TEST_EXE = (Resolve-Path .\target\debug\hermes-automation.exe).Path
    $env:HERMES_TEST_SCRIPTS = "$env:TEMP\hermes-native-pinned-test-venv\Scripts"
    $env:HERMES_TEST_SESSION_ID = "local-<64-hex-session-id>"
    $env:HERMES_TEST_PHASE = "before_gateway_restart"
    node apps/hermes-native/agent/acceptance/cold-gateway-resume.mjs

    $env:HERMES_HOME = $env:HERMES_TEST_PROFILE
    & "$env:TEMP\hermes-native-pinned-test-venv\Scripts\hermes.exe" gateway stop
    $gatewayCli = "$env:TEMP\hermes-native-pinned-test-venv\Scripts\hermes.exe"
    Start-Process -FilePath $gatewayCli -ArgumentList @("gateway","run","--quiet","--idle-exit") -WindowStyle Hidden
    $env:HERMES_TEST_PHASE = "after_gateway_restart"
    node apps/hermes-native/agent/acceptance/cold-gateway-resume.mjs
    & $gatewayCli gateway stop

Never stop the installed/user Gateway as part of this check. Confirm the temporary profile's gateway_state.json is running, its hermes_home equals the requested profile, and active_agents is zero before running either phase.
## Same-profile saved-session switching (read-only)

`concurrent-session-isolation.mjs` attaches one native client to one disposable local Gateway and switches between two saved sessions A -> B -> A. It checks raw visible session-row uniqueness, active runtime/session IDs, profile ownership, transcript message counts, and pending-work state. It never submits a prompt or calls a model. The receipt explicitly does not prove parallel generation, overlapping profiles, message-content isolation, or in-flight approval/clarification recovery.

Use only a prepared profile beneath `%TEMP%\HermesNative-Delivery-Test-*`, with a sibling `project` directory. Build the automation executable first:

```powershell
cargo build --locked -p hermes-native --bins --features agent-automation
$env:HERMES_TEST_PROFILE = "$env:TEMP\HermesNative-Delivery-Test-<date>\gateway-profile"
$env:HERMES_TEST_PROJECT = "$env:TEMP\HermesNative-Delivery-Test-<date>\project"
$env:HERMES_TEST_EXE = (Resolve-Path .\target\debug\hermes-automation.exe).Path
$env:HERMES_TEST_SCRIPTS = "$env:TEMP\hermes-native-pinned-test-venv\Scripts"
$env:HERMES_HOME = $env:HERMES_TEST_PROFILE
$gatewayCli = "$env:HERMES_TEST_SCRIPTS\hermes.exe"
Start-Process -FilePath $gatewayCli -ArgumentList @("gateway", "run", "--quiet", "--idle-exit") -WindowStyle Hidden
```

Wait for that profile's `gateway_state.json` to report `running`, `active_agents=0`, and the same `hermes_home` before running the acceptance. Then stop only this profile after the runner exits:

```powershell
node apps/hermes-native/agent/acceptance/concurrent-session-isolation.mjs
& $gatewayCli gateway stop
```

The runner writes a JSON receipt under `apps/hermes-native/artifacts/agent-ui/`; it does not capture screenshots or change transcript data.

## Concurrent native-client session ownership (read-only)

`parallel-session-clients.mjs` launches two Hermes Native automation clients against the same prepared disposable TEMP Gateway profile. It settles the first client out of Settings before launching the second, then verifies that each client can hold a different saved session while the other client switches away and back. Both clients check unique visible session rows, active runtime IDs, routes, profile ownership, transcript counts, and pending-work state. The test sends no prompt and calls no model.

Use the same environment variables and exact-profile Gateway start/stop procedure from the previous section. After the Gateway reports running in that TEMP profile, run:

```powershell
node apps/hermes-native/agent/acceptance/parallel-session-clients.mjs
& $gatewayCli gateway stop
```

This proves parallel UI-client ownership within one profile only. It does not prove overlapping model generation, multiple Gateway profiles, physical display behavior, or pending approval/clarification recovery.

## Portable package headless UI smoke

Run **Windows portable package smoke** from the repository's GitHub Actions tab on `main` to build and verify a candidate without using a local Windows PC. The hosted job uses the existing read-only `DOOFUSDOCK_READ_KEY` deploy key and builds the exact triggering Code commit with its locked Dock revision. A successful build uploads a seven-day artifact labeled `build-only` before running the off-screen UI smoke. If the graphics environment cannot start the smoke, the run still fails and the package remains downloadable for diagnosis or a later Windows test. A run-specific smoke receipt is uploaded when available, including after a failed smoke. This does not publish a release or change a source pin.

This hosted check is off-screen and does not connect to Hermes or call a provider. Use the normal portable application in a visible Windows session with a disposable Gateway profile for the separate live acceptance gate.

`package-ui-smoke.mjs` verifies the hashes and pinned sources in a freshly built Windows portable package, then launches that package's own `hermes-automation.exe` and bundled `agent/hermes-page.mjs` through the off-screen native window interface. It asserts the Task Manager and Reusable widgets controls are available at startup. In Simple mode, it opens the Sessions navigation panel before using its Capabilities, Messaging, Artifacts, and Scheduled jobs routes. It checks those routes and the Skills, Plugins, Connectors, and Toolsets tabs through semantic controls and reads every resulting route/tab state back without requesting a full accessibility tree after each navigation. It requires an isolated, credential-free package directory directly under `%TEMP%` named `HermesNative-Package-Acceptance-*`; it confirms the Gateway remains isolated with zero sessions and writes a JSON receipt without a screenshot.

```powershell
$commit = (git rev-parse --short HEAD).Trim()
$stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$env:HERMES_PACKAGE_DIR = Join-Path $env:TEMP "HermesNative-Package-Acceptance-$commit-$stamp"
.\apps\hermes-native\tools\package-windows-portable.ps1 -OutputDirectory $env:HERMES_PACKAGE_DIR
node apps/hermes-native/agent/acceptance/package-ui-smoke.mjs
Remove-Item Env:HERMES_PACKAGE_DIR
```

Build the package first with `apps/hermes-native/tools/package-windows-portable.ps1 -OutputDirectory $env:HERMES_PACKAGE_DIR`. This verifies packaged offline UI navigation only. It does not verify Gateway attachment, provider calls, prompt approval/recovery, or physical display behavior.

## Portable package cold Gateway resume

`package-cold-gateway-resume.mjs` launches the package's own `hermes-automation.exe` with `--stdio-live-gateway` and resumes one already completed local session. It verifies that the package is a direct child of `%TEMP%` named `HermesNative-Package-Acceptance-*`, its manifest matches the checked-out Hermes commit and DoofusDock Cargo pin, and every declared payload matches its length and SHA-256. It also requires an idle Gateway already running under the exact disposable `%TEMP%\HermesNative-Delivery-Test-*\gateway-profile` profile, with the sibling `project` directory present. The script checks duplicate row IDs, the exact active session, restored transcript, profile identity, and pending/uncertain work. It never submits a prompt or calls a model, and it does not start or stop the Gateway.

First build the package into a fresh temp directory. Prepare the disposable profile/session separately and ensure its Gateway is already running and idle before invoking the runner. For each phase, set the required environment variables and run from the repository root:

```powershell
$env:HERMES_TEST_PACKAGE = "$env:TEMP\HermesNative-Package-Acceptance-<source-commit>-<timestamp>"
$env:HERMES_TEST_PROFILE = "$env:TEMP\HermesNative-Delivery-Test-<date>\gateway-profile"
$env:HERMES_TEST_SCRIPTS = "$env:TEMP\hermes-native-pinned-test-venv\Scripts"
$env:HERMES_TEST_SESSION_ID = "local-<64-hex-completed-session-id>"
$env:HERMES_TEST_PHASE = "before_gateway_restart"
node apps/hermes-native/agent/acceptance/package-cold-gateway-resume.mjs
```

After an operator-controlled cold restart of only that disposable profile's Gateway, run the same command with `$env:HERMES_TEST_PHASE = "after_gateway_restart"`. Before either invocation, the profile's `gateway_state.json` must report `running`, the matching `hermes_home`, a live recorded process, and `active_agents = 0`. The runner writes a unique atomic JSON receipt under `apps/hermes-native/artifacts/agent-ui/`, including package source refs and verified payload hashes; errors in receipts are redacted. The bounded validator self-checks run with:

```powershell
node --test apps/hermes-native/agent/acceptance/package-cold-gateway-resume.test.mjs
```

This verifies package-backed session restoration across the supplied before/after phases. It does not perform the Gateway restart, call a provider, or establish visible-display behavior.

## Portable package MCP add, test, remove, and restart

`package-mcp-lifecycle.mjs` validates the exact package commit and framework pins, then launches the package headlessly with a fresh `%TEMP%\HermesNative-MCP-Lifecycle-*` profile and a synthetic stdio MCP fixture. It uses the accessible UI to add the server, verify the discovered `probe_ping` tool, confirm removal, stop only the fixture Gateway, relaunch the package, and verify the removed server stays absent. The receipt records four state-specific screenshots: the add form, successful test result, removal confirmation, and empty state after restart. No provider/model call or installed profile is used; the isolated profile is retained for inspection.

Build a fresh package into a `%TEMP%\HermesNative-Package-Acceptance-*` directory, then run:

```powershell
$env:HERMES_PACKAGE_DIR = "$env:TEMP\HermesNative-Package-Acceptance-<source-commit>-<timestamp>"
$env:HERMES_TEST_SCRIPTS = "$env:TEMP\hermes-native-pinned-test-venv\Scripts"
node apps/hermes-native/agent/acceptance/package-mcp-lifecycle.mjs
Remove-Item Env:HERMES_PACKAGE_DIR
Remove-Item Env:HERMES_TEST_SCRIPTS
```

This verifies packaged local stdio configuration and lifecycle behavior only. It does not establish authenticated remote MCP, OAuth, provider-backed tool invocation, or physical-display behavior.

### Native approval round-trip fixture

`cargo test --locked -p hermes-native --lib --features agent-automation inbound_approval_and_clarification_ui_responses_reach_the_same_mock_gateway_socket` drives both a server-initiated approval and batch clarification from one local mock Gateway socket through the native egui UI. It chooses Allow once, selects a clarification option, confirms the `clarify.lock` payload, and checks the original approval JSON-RPC request ID plus the settled clarification card. The original approval-only test remains as a regression check. These tests use no provider/model call and are not live Gateway, packaged-app, or reconnect-restoration acceptance.

### Pending approval and clarification replay

The Gateway reconnect test replays a session.events.since response containing both approval and clarification open_requests and checks that the reconnect actor emits both with the replay marker, captured profile, and correct session scope. The app tests verify these prompts become actionable after replay without resending the old response; a fresh accessible action targets the current request. Run these individually:

```powershell
cargo test --locked -p hermes-native --lib --features agent-automation reconnect_replays_only_read_events_and_never_resubmits_an_unknown_prompt
cargo test --locked -p hermes-native --lib --features agent-automation replayed_approval_reconciles_unknown_and_uses_only_the_replayed_request
cargo test --locked -p hermes-native --lib --features agent-automation replayed_clarify_restores_answers_without_replaying_the_old_response
```

This is mock Gateway evidence; live and packaged recovery remain unverified.


Run the focused round-trip and regressions with:

```powershell
cargo fmt --all -- --check
cargo test --locked -p hermes-native --lib --features agent-automation inbound_approval_and_clarification_ui_responses_reach_the_same_mock_gateway_socket
cargo test --locked -p hermes-native --lib --features agent-automation inbound_approval_ui_response_reaches_the_same_mock_gateway_socket
cargo test --locked -p hermes-native --lib --features agent-automation clarify_lock_rpc_preserves_question_order_and_accepts_the_receipt
```


### Packaged approval and clarification round trip

`package-approval-clarification.mjs` launches the package's own `hermes-automation.exe` with `--stdio-live-gateway` and a newly created `%TEMP%\HermesNative-Approval-Acceptance-*` profile. A temporary compiled `hermes.exe` shim returns a synthetic attach receipt, and `mock-approval-gateway.py` serves a WebSocket fixture bound only to `127.0.0.1`. The runner uses accessible controls to open a synthetic session, allow a one-time tool approval, select and confirm a batch clarification answer, and verifies the original approval request ID, `clarify.lock` question/answer, receipt, and cleared UI card. Credential-like environment variables are removed from both child environments; no installed Hermes executable, profile, provider, or actual Gateway is used.

Set `HERMES_TEST_PROMPT_RECOVERY=1` to extend this package acceptance with two controlled WebSocket disconnects. The fixture uses the pinned Hermes CLI attach modes (`--start` followed by implicit no-flag discovery), continues answering concurrent RPCs while prompts are pending, and sends a sequenced session event so `session.events.since` can replay open requests. The runner verifies that approval waits for a fresh choice, clarification remains staged and confirmable, and both prompt IDs return after reconnect. This is local packaged recovery evidence, not authenticated-Gateway acceptance.

Build a fresh portable package into `%TEMP%\HermesNative-Package-Acceptance-*`, then run:

```powershell
$env:HERMES_PACKAGE_DIR = "$env:TEMP\HermesNative-Package-Acceptance-<source-commit>-<timestamp>"
$env:HERMES_TEST_SCRIPTS = "$env:TEMP\hermes-native-pinned-test-venv\Scripts"
node apps/hermes-native/agent/acceptance/package-approval-clarification.mjs
```

The runner verifies the exact source commit, pinned Hermes and DoofusDock revisions, and every declared package payload before launching. It writes a redacted receipt to `apps/hermes-native/artifacts/agent-ui/` and always removes its dedicated temporary profile and attach shim. This is packaged headless UI evidence against a mock Gateway; authenticated Gateway and provider-backed workflow acceptance remain separate gates.

### Portable package MCP add, test, remove, and restart

`package-mcp-lifecycle.mjs` launches the exact portable package through its native UI with a fresh `%TEMP%` profile and a synthetic stdio MCP server. It waits for the Gateway to register `probe_ping`, exercises the explicit connection test, confirms removal, stops the exact disposable Gateway, relaunches and verifies the removed server remains absent. It validates the package commit, pinned Hermes/DoofusDock revisions, every payload hash, and records five stage-specific screenshots plus a JSON receipt. It makes no provider request and never touches the installed Hermes profile.

The test runtime must include the MCP extra pinned by the downloaded Hermes source (`mcp==2.3.0`, `httpx2==2.15.1`, `starlette==1.9.0`) in the disposable test venv. Install only into that venv with `uv pip install --python "$env:TEMP\hermes-native-pinned-test-venv\Scripts\python.exe" "mcp==2.3.0" "httpx2==2.15.1" "starlette==1.9.0"` when it is absent.

Build a fresh portable package into `%TEMP%`, then run:

```powershell
$env:HERMES_PACKAGE_DIR = "$env:TEMP\HermesNative-Package-Acceptance-<source-commit>-<timestamp>"
$env:HERMES_TEST_SCRIPTS = "$env:TEMP\hermes-native-pinned-test-venv\Scripts"
node apps/hermes-native/agent/acceptance/package-mcp-lifecycle.mjs
```

Receipt: `apps/hermes-native/artifacts/agent-ui/portable-mcp-lifecycle-42a3ac89-2026-12-01T19-29-38-304Z.json`. This verifies local stdio behavior only; HTTP, OAuth, remote authentication, child-process shutdown, profile-secret cleanup and provider-backed invocation remain separate acceptance work.

#### Cold MCP inventory failure and retest status

The exact-main package from 1fd55ed73702cddd072def1c8e066ee07a958a6c failed before the MCP lifecycle could begin: the Gateway log showed ClientDisconnect while the pinned Hermes profile-scope middleware attempted to read the body of GET /api/mcp/servers. The failure receipt and unique screenshot are retained beside the lifecycle artifacts. Hermes source was not changed. Hermes Native now sends an explicit zero-length body on its Gateway JSON GET helper; its focused request-wire regression and formatting checks pass. This failure was resolved and the full runner now passes from exact Hermes main 9856a5e / DoofusDock 766febc. Receipt: `portable-mcp-lifecycle-9856a5ea-2026-12-02T00-05-06-644Z.json`; five distinct stage screenshots are listed in the receipt. HTTP/OAuth/remote MCP and provider-backed invocation remain separate acceptance work.


### Offscreen approval control handling

The live approval runner requires the exact command row and enabled decision controls to have bounds fully inside the 1440×900 viewport. Approval command labels include the exact Gateway prompt ID and command so semantic automation can match the visible request to its decision buttons. If the card is below the transcript viewport, the runner scrolls, refreshes the UI tree and rechecks the exact label before choosing. It waits up to 65 seconds for the Gateway's approval response; otherwise it records `approval_action_not_acknowledged` and preserves the attached app. This hardens the harness; it does not establish live provider-backed approval success.

## Chat Edition P0 widget and visual checks

The live widget runner requires a disposable TEMP HermesNative-Delivery-Test profile, an explicitly selected provider credential in the child environment, and the built automation executable. Set HERMES_TEST_WIDGET_LIFECYCLE=1 to exercise a saved slider value, Dock placement, model-generated update, rollback, reopen and a second independent widget. The runner verifies the profile SQLite registry and records UI-to-registry elapsed times. Credentials are never written to the receipt.

The streaming edit runner records elapsed time to the visible marker, preview, apply and stop acknowledgement. These measurements include polling and automation overhead. Both runners require HERMES_TEST_PROFILE, HERMES_TEST_EXE and HERMES_TEST_SCRIPTS. The streaming runner also requires CHEAPERINFERENCE_API_KEY in the process environment.

Run the offline diagnostic with cargo run --locked -p hermes-native --features agent-automation --example chat_edition_p0_bench. The visual comparison tool in tools/compare-chat-edition-visual.ps1 measures same-size image regions and emits a JSON report and difference image. Its thresholds describe pixel differences and do not establish user-approved visual tolerances.

### Scoped live approval and recovery

Run the isolated acceptance tools with HERMES_TEST_SCRIPTS pointing to the pinned temporary Hermes installation, HERMES_TEST_EXE pointing to the native automation executable, and CHEAPERINFERENCE_API_KEY supplied only in the child process environment. Run python apps/hermes-native/tools/live_scoped_approval.py for denial followed by approval in the same session. The script verifies the persisted tool results and fixture hashes. Run python apps/hermes-native/tools/live_error_recovery.py for a controlled HTTP 503 followed by a real provider response. Each tool writes a redacted receipt under apps/hermes-native/artifacts/agent-ui/ and stops only its own Gateway. Both use isolated off-screen native UI and require an available provider. The recovery tool also supports --self-check without provider access.

### Native task panel and isolated host

The `live-doofus-task-panel.mjs` runner drives the native task panel using a scoped temporary bridge credential. `tools/test_live_doofus_planning.py` accepts `--native-exe` alongside the pinned `--hermes-root` and `--gateway-root`. Supply `CHEAPERINFERENCE_API_KEY` in the process environment. The fixture redirects the fixed host route in-process, admits only a read of its temporary README, and verifies the host read and unchanged file. The receipt does not establish managed tunnel availability.
