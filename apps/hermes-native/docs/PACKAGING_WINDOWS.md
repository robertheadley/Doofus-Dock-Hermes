# Portable Windows package

Build a portable Windows x64 bundle from the current Hermes Native source:

```powershell
pwsh -NoProfile -File apps/hermes-native/tools/package-windows-portable.ps1
```

The script performs a locked release build of `hermes-native.exe` and the `agent-automation` feature binary, verifies the bundled PDFium DLL against the pinned asset, includes PDFium/Fira Code/JetBrains Mono and DoofusDock core/presentation/renderer/UCM notices, hashes package files, and publishes the completed folder by an atomic same-volume rename. It refuses to replace an existing output folder. The default result is `artifacts/releases/hermes-native-windows-x64-<source-commit>/`.

The bundle is a portable application folder, not an installer. Keep `hermes-native.exe`, `hermes-automation.exe`, and `pdfium-8125.dll` together. It contains no Hermes profile, credential, Gateway database, session history, or app preferences. Hermes' Python runtime is not bundled: connecting to a local Gateway requires the Hermes CLI installed separately and discoverable as `hermes` on `PATH`. The original Hermes Desktop window is not required. The HTML preview depends on the Microsoft Edge WebView2 Runtime on the host.

For headless agent-operated UI interaction, the bundle includes `hermes-automation.exe` and `agent/hermes-page.mjs`. The native helper can be launched off-screen without the Gateway:

```js
import { HermesPage } from './agent/hermes-page.mjs';
const page = await HermesPage.launchNative({
  command: './hermes-automation.exe',
  cwd: process.cwd(),
});
try {
  console.log(await page.state());
} finally {
  await page.close();
}
```

Node.js is validated for the client; Bun compatibility has not been release-validated. The offline UI helper is not evidence of live Gateway behavior. Full release acceptance still requires cold-launching the package and completing a provider-backed coding task.

## Package-backed cold Gateway resume acceptance

The agent acceptance procedure in `agent/acceptance/README.md` includes `package-cold-gateway-resume.mjs`. It launches the packaged helper with `--stdio-live-gateway` against an already-running idle Gateway in a disposable TEMP profile, verifies `PACKAGE.json` source pins and every payload hash, then selects one completed session and checks transcript restoration, profile identity, unique rows, and pending-work state. It requires `HERMES_TEST_PACKAGE`, `HERMES_TEST_PROFILE`, `HERMES_TEST_SCRIPTS`, `HERMES_TEST_SESSION_ID`, and `HERMES_TEST_PHASE`. It never starts/stops the Gateway, submits a prompt, or calls a model. The runner atomically records a receipt under `artifacts/agent-ui/`; its bounded path/provenance self-check is `node --test apps/hermes-native/agent/acceptance/package-cold-gateway-resume.test.mjs`.

### 2026-11-30 candidate package acceptance

Package source commit `31caf024a60d20fa83964bce4cbcf1e44252ff7e` uses Hermes snapshot `8783054ef6cbafd86f10892241436862c1171a66` and DoofusDock `7db517938841b55216a5f4fab669d21667cf7c48`. Its offline package smoke navigated all 11 supported routes/tabs. The package-backed cold-resume runner passed both phases for the same 9-message session: 13 visible rows with unique IDs, correct profile identity, no pending or uncertain submission, and no approval or clarification in flight. The Gateway restart was limited to the dedicated TEMP test profile and was stopped after the checks. No prompt or model call was made. See `artifacts/agent-ui/portable-package-ui-smoke-31caf024-2026-11-30T09-51-04-139Z.json` and the before/after receipts `portable-cold-gateway-resume-before_gateway_restart-2026-11-30T09-53-28-038Z.json` and `portable-cold-gateway-resume-after_gateway_restart-2026-11-30T09-55-35-209Z.json`.


## Verification record

On 2026-11-25, the script built source commit `1765d78f01a97c7a48be90bd8414acc1e36d4bca` into `artifacts/releases/hermes-native-windows-x64-1765d78f01a9`. PDFium SHA-256 matched the pinned source asset. The package manifest's paths, lengths, hashes, source pin, and credential-exclusion field were checked. The packaged headless native helper exposed the New session route and Settings control through `HermesPage`, then closed cleanly. The main executable rejected a malformed child-window identity before opening a window. No screenshot was taken.

This is package construction and offline UI smoke evidence only. It does not prove a cold visible launch, Gateway connection from the package, provider-backed tool execution, or completion of the coding workflow. The package carries a notice stating that the Hermes Native Cargo manifest declares MIT while this source checkout lacks a standalone app license text; resolve that repository-level license file gap before external redistribution.


On 2026-11-25, after publishing `e6b2653c351f01fee133dcaf7b6ca5a2bbd019ae`, rebuilt `artifacts/releases/hermes-native-windows-x64-e6b2653c351f`. The new `PACKAGE.json` records that exact Hermes source commit and the pinned Hermes/DoofusDock SHAs; all four listed files passed byte-length and SHA-256 verification, and the package excludes user profiles/credentials. The packaged headless UI reports protocol `hermes-native-window/1`, route `/`, and visible Settings and Terminal controls; it closed cleanly. This remains offline smoke evidence, not a visible cold launch, live Gateway connection or provider-backed coding acceptance.


## Previous package evidence (2026-11-29)

A fresh Windows x64 portable folder was built from published Hermes Native commit `8a686365cb7c50d5a46aca6430773daeb1999e8b` at `artifacts/releases/hermes-native-windows-x64-8a686365cb7c/`. The source pins are Hermes `8783054ef6cbafd86f10892241436862c1171a66` and DoofusDock `905f9a64b5c909753e9c4798a2fe6831bbe6fa84`. All four manifest payloads matched their recorded byte lengths and SHA-256 hashes.

The packaged `HermesPage` helper spoke `hermes-native-window/1`, found Settings, opened the Settings view (accessible controls increased from 26 to 29), and closed cleanly with Gateway disabled. Screenshot: `artifacts/agent-ui/portable-settings-8a686365cb7c.png`; structured receipt: `artifacts/agent-ui/portable-package-smoke-8a68636.json`. This is offline helper evidence only, not a visible cold launch or live workflow.

A package-backed live coding retry on 2026-11-29 did not reach the model: OpenRouter returned HTTP 401 because the process-bound value was not an OpenRouter credential. The transcript stayed empty, no fixture files changed, and the isolated Gateway was stopped. The runner now treats generic Hermes turn failures as terminal and reports an unknown outcome after its bounded deadline when no work remains, rather than waiting indefinitely. Do not repeat the provider-backed gate until an accepted OpenRouter credential is available; keep the prior successful live coding runs as separate evidence.


## DoofusDock 197d1ff candidate package (2026-11-29)

A fresh x64 portable package was built from Hermes candidate commit `73ff2c2694e5c3dfc03354e307ca1597b01d79c2`, with Hermes source `8783054ef6cbafd86f10892241436862c1171a66` and DoofusDock `197d1ffdcc18b8667aafbf64718fdc1b94276253`. The package output is in the isolated candidate worktree at `artifacts/releases/hermes-native-windows-x64-73ff2c2694e5/`; structured receipt and distinct home/settings screenshots are committed at the repository-root `artifacts/agent-ui/portable-package-smoke-73ff2c2.json`, `portable-home-73ff2c2694e5.png`, and `portable-settings-73ff2c2694e5.png`. Four package payload lengths and SHA-256 hashes match `PACKAGE.json`.

The headless packaged helper opened Settings with Gateway disabled. Accessible labels include Workspace, Chat behavior, Main model, Model fallbacks, Security, and Keybindings; the control count changed from 34 to 38, and the home/settings screenshots have distinct hashes. This remains offline UI smoke evidence, not visible cold launch, Gateway/provider-backed agent work, or session recovery. Clean-worktree packaging now verifies the tracked PDFium DLL against `PROVENANCE.json`, stages it into the release folder atomically when absent, and verifies its final hash.
