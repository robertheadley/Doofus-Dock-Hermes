# Hermes Native live coding acceptance

`live-coding-assignment.mjs` uses the semantic Hermes Native control API and the isolated local Hermes Gateway to run one deterministic file-edit assignment. It requires the prepared test profile and fixture under `%TEMP%\HermesNative-Delivery-Test-*`; it refuses paths outside that temp-only profile/project pair. It writes uniquely named screenshots and a JSON result artifact, records file hashes, and runs `python -m unittest -q` only after the agent turn settles and `calc.py` changed.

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

The runner reports provider/model failures, approval or clarification waits, unknown outcomes, file changes, and test results separately. A provider error is a failed workflow; session creation or prompt submission alone never counts as coding acceptance. It does not auto-approve server requests. A successful release gate requires an actual tool result, changed file, and passing fixture test; the live provider must also be able to execute the request.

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
## Portable package headless UI smoke

`package-ui-smoke.mjs` verifies the hashes and pinned sources in a freshly built Windows portable package, then launches that package's own `hermes-automation.exe` and bundled `agent/hermes-page.mjs` through the off-screen native window interface. It checks New session, Settings, Capabilities, Skills, Plugins, Connectors, Toolsets, Messaging, Artifacts, and Scheduled jobs through semantic controls and reads every resulting route/tab state back without requesting a full accessibility tree after each navigation. It requires an isolated, credential-free package directory directly under `%TEMP%` named `HermesNative-Package-Acceptance-*`; it confirms the Gateway remains isolated with zero sessions and writes a JSON receipt without a screenshot.

```powershell
$commit = (git rev-parse --short HEAD).Trim()
$stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$env:HERMES_PACKAGE_DIR = Join-Path $env:TEMP "HermesNative-Package-Acceptance-$commit-$stamp"
.\apps\hermes-native\tools\package-windows-portable.ps1 -OutputDirectory $env:HERMES_PACKAGE_DIR
node apps/hermes-native/agent/acceptance/package-ui-smoke.mjs
Remove-Item Env:HERMES_PACKAGE_DIR
```

Build the package first with `apps/hermes-native/tools/package-windows-portable.ps1 -OutputDirectory $env:HERMES_PACKAGE_DIR`. This verifies packaged offline UI navigation only. It does not verify Gateway attachment, provider calls, prompt approval/recovery, or physical display behavior.