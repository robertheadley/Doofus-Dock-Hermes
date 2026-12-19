import assert from "node:assert/strict";
import { mkdir, readFile, realpath, rename, writeFile } from "node:fs/promises";
import { DatabaseSync } from "node:sqlite";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { performance } from "node:perf_hooks";

const required = ["HERMES_TEST_PROFILE", "HERMES_TEST_EXE", "HERMES_TEST_SCRIPTS"];
for (const name of required) if (!process.env[name]) throw new Error(`${name} must name the isolated live widget acceptance profile`);
const repo = path.resolve(".");
const temp = await realpath(process.env.TEMP ?? process.env.TMP ?? "");
const profile = await realpath(process.env.HERMES_TEST_PROFILE);
const profileRoot = path.dirname(profile);
if (path.dirname(profileRoot).toLowerCase() !== temp.toLowerCase()
  || !/^HermesNative-Delivery-Test-[A-Za-z0-9-]+$/i.test(path.basename(profileRoot))
  || path.basename(profile).toLowerCase() !== "gateway-profile") {
  throw new Error("Refusing live widget generation outside a direct TEMP HermesNative-Delivery-Test-*/gateway-profile");
}
const scripts = await realpath(process.env.HERMES_TEST_SCRIPTS);
if (!scripts.toLowerCase().startsWith(`${temp.toLowerCase()}${path.sep}`)) throw new Error("Hermes scripts must be under TEMP");
const executable = await realpath(process.env.HERMES_TEST_EXE);
const { HermesPage } = await import(pathToFileURL(path.resolve("apps/hermes-native/agent/hermes-page.mjs")));
const safeEnv = Object.fromEntries(["PATH", "SystemRoot", "WINDIR", "TEMP", "TMP", "USERPROFILE", "LOCALAPPDATA", "APPDATA", "HOMEDRIVE", "HOMEPATH", "ProgramFiles", "ProgramW6432"]
  .filter((key) => process.env[key]).map((key) => [key, process.env[key]]));
safeEnv.HERMES_HOME = profile;
// Keep the test from selecting another installation's PM store.
if (process.env.HERMES_RUNTIME_DIR) {
  const runtime = await realpath(process.env.HERMES_RUNTIME_DIR);
  if (!runtime.toLowerCase().startsWith((temp + path.sep).toLowerCase())) {
    throw new Error("Hermes runtime must be inside TEMP");
  }
  safeEnv.HERMES_RUNTIME_DIR = runtime;
}
safeEnv.PATH = `${scripts}${path.delimiter}${safeEnv.PATH ?? ""}`;
// Only the explicitly selected provider receives its credential. Never write it
// into the profile, output, or receipt.
const providerRoute = process.env.HERMES_TEST_PROVIDER ?? "ollama-local";
if (providerRoute === "ollama-local") {
  safeEnv.OLLAMA_API_KEY = "ollama-local-no-auth";
} else if (providerRoute === "deepseek") {
  if (!process.env.DEEPSEEK_API_KEY?.trim()) throw new Error("DeepSeek credential is unavailable");
  safeEnv.DEEPSEEK_API_KEY = process.env.DEEPSEEK_API_KEY;
} else if (providerRoute === "cheaperinference") {
  if (!process.env.CHEAPERINFERENCE_API_KEY?.trim()) throw new Error("CheaperInference credential is unavailable");
  safeEnv.CHEAPERINFERENCE_API_KEY = process.env.CHEAPERINFERENCE_API_KEY;
} else {
  throw new Error("Unsupported isolated widget acceptance provider");
}
const launchOptions = { command: executable, args: ["--stdio-live-gateway"], cwd: repo, env: safeEnv, readyTimeoutMs: 60_000, requestTimeoutMs: 60_000 };
let page = await HermesPage.launch(launchOptions);
const artifactDir = path.resolve("apps/hermes-native/artifacts/agent-ui");
await mkdir(artifactDir, { recursive: true });
const stamp = new Date().toISOString().replaceAll(":", "-").replaceAll(".", "-");
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
// A timed-out mutation can already have committed. Observe the registry below
// before deciding its outcome, and never send the mutation a second time.
const activateInstallOnce = async (name) => {
  try {
    await page.getByRole("Button", { name }).activate();
  } catch (error) {
    if (error?.code !== "request_timeout_outcome_unknown") throw error;
    lifecycle.mutation_timeouts = (lifecycle.mutation_timeouts ?? 0) + 1;
  }
};
const collect = (node, out = []) => {
  if (node?.name || node?.value) out.push({ role: node.role, name: node.name, value: node.value, enabled: node.enabled, visible: node.visible, bounds: node.bounds });
  for (const child of node?.children ?? []) collect(child, out);
  return out;
};
let promptSent = false;
let outcome = "failed_before_prompt";
let lastState;
let capture = null;
const timings = [];
const chatCommands = process.env.HERMES_TEST_CHAT_UI_COMMANDS === "1";
const lifecycle = { requested: process.env.HERMES_TEST_WIDGET_LIFECYCLE === "1", update: null, rollback: null, second_widget: null, discovery: [], chat_commands: [] };
const waitForStatus = async (pattern) => {
  const until = Date.now() + 20_000;
  do {
    lastState = await page.state();
    if (pattern.test(lastState.status ?? "")) return lastState.status;
    await sleep(500);
  } while (Date.now() < until);
  throw new Error("Expected widget registry status was not confirmed");
};
const namedControls = async (name, role) => collect(await page.tree({ filter: { name, ...(role ? { role } : {}) } }))
  .filter((node) => node.name === name && (!role || node.role === role));
const waitForEnabled = async (name, timeoutMs = 20_000) => {
  const until = Date.now() + timeoutMs;
  do {
    const matches = await namedControls(name, "Button");
    if (matches.length === 1 && matches[0].enabled) return;
    await sleep(250);
  } while (Date.now() < until);
  throw new Error(`UI action ${name} did not become uniquely enabled`);
};
const generateAndApply = async ({ request, update, previousId, previousVersion }) => {
  if (chatCommands) {
    const command = update ? "/doofus-widget edit " + previousId + " " + request : "/doofus-widget create " + request;
    await page.getByRole("MultilineTextInput", { name: "Message composer" }).fill(command);
  } else {
    await page.getByRole("MultilineTextInput", { name: "Message composer" }).fill("");
    await page.getByRole("MultilineTextInput", { name: "Reusable widget request" }).fill(request);
    const prepareName = update ? "Prepare update for selected widget" : "Prepare widget request";
    let prepared = false;
    for (let attempt = 0; attempt < 3 && !prepared; attempt += 1) {
      await waitForEnabled(prepareName);
      await page.getByRole("Button", { name: prepareName }).activate();
      for (let poll = 0; poll < 8; poll += 1) {
        await sleep(200);
        lastState = await page.state();
        if (/Widget request added to the chat draft/.test(lastState.status ?? "")) {
          prepared = true;
          break;
        }
      }
    }
    if (!prepared) throw new Error("Widget request could not be prepared through the visible task panel");
  }
  // The headless wait primitive checks presence, so check enabled state separately.
  const send = page.getByRole("Button", { name: "Send" });
  await waitForEnabled("Send");
  // Transcript state may be unavailable while its visible candidate is rendered.
  // Compare the visible identities with the pre-submit set instead.
  const priorLabels = collect(await page.tree({ filter: { contains: " · version " } }));
  const priorIdentities = new Set(priorLabels
    .map((node) => node.value ?? node.name ?? "")
    .map((value) => /^(user[.]widget[.][A-Za-z0-9_.:\/-]+) · version ([0-9.]+)$/.exec(value))
    .filter(Boolean).map((identity) => identity[1] + "@" + identity[2]));
  await send.activate();
  const until = Date.now() + 240_000;
  let candidateId;
  do {
    await sleep(2000);
    lastState = await page.state();
    if (lastState.status === "Hermes turn failed") throw new Error("Hermes reported a failed widget turn");
    if ((lastState.chat?.submission_pending_count ?? 0) > 0) continue;
    const rejected = collect(await page.tree({ filter: { contains: "Rejected ·" } }))
      .map(node => node.value ?? node.name ?? "").find(value => value.includes("Rejected · Invalid generated widget package")
        || value.includes("Rejected · Generated widget"));
    if (rejected) throw new Error(rejected.slice(0, 300));
    const nodes = [
      ...await namedControls("Preview generated widget", "Button"),
      ...collect(await page.tree({ filter: { contains: " · version " } })),
    ];
    const action = update ? "Update validated widget in active profile" : "Install validated widget to active profile";
    const preview = nodes.some((node) => node.role === "Button" && node.name === "Preview generated widget");
    if (!preview) continue;
    const identities = nodes.map((node) => node.value ?? node.name ?? "")
      .map((value) => /^(user[.]widget[.][A-Za-z0-9_.:\/-]+) · version ([0-9.]+)$/.exec(value))
      .filter((identity) => identity && (update ? identity[1] === previousId : identity[1] !== previousId));
    const identity = identities.filter((item) => !update ||
      item[2].localeCompare(previousVersion, undefined, { numeric: true }) > 0).at(-1);
    if (!identity || priorIdentities.has(identity[1] + "@" + identity[2])) continue;
    candidateId = identity[1];
    if (update ? candidateId !== previousId : candidateId === previousId) throw new Error("Candidate identity does not match the requested operation");
    await page.getByRole("Button", { name: "Preview generated widget" }).activate();
    await page.getByRole("Button", { name: action }).waitFor({ timeoutMs: 5000 });
    const commitStarted = performance.now();
    await activateInstallOnce(action);
    // Gateway refreshes can replace the transient status before the next poll.
    // The profile registry and rendered widget are the authoritative receipts.
    const receiptDeadline = Date.now() + 20_000;
    let installed;
    do {
      lastState = await page.state();
      installed = await registrySnapshot(candidateId);
      if (installed?.version === identity[2]) break;
      const review = await namedControls("Approve widget state reset and update", "Button");
      if (review.length) throw new Error("Update requires incompatible-state migration review; no reset was approved");
      await sleep(500);
    } while (Date.now() < receiptDeadline);
    if (installed?.version !== identity[2]) throw new Error("The validated widget version was not committed to the isolated registry");
    timings.push({ operation: update ? "update_ui_to_registry" : "install_ui_to_registry", duration_ms: performance.now() - commitStarted });
    return { capability_id: candidateId, version: identity[2], registry_revision: installed.revision,
      observed_status: lastState.status ?? null };
  } while (Date.now() < until);
  throw new Error("No validated widget candidate arrived before the deadline");
};
const shots = [`live-widget-before-${stamp}.png`, `live-widget-candidate-${stamp}.png`, `live-widget-installed-${stamp}.png`];
// Read only the profile belonging to this automation process. The screenshot
// metadata supplies its path and the registry supplies durable version evidence.
const registrySnapshot = async (widgetId) => {
  const metadata = JSON.parse(await readFile(path.join(artifactDir, shots[0].replace(".png", ".json")), "utf8"));
  const directory = await realpath(metadata.profile.path);
  if (path.dirname(directory).toLowerCase() !== temp.toLowerCase()
    || !/^HermesNative-Agent-[0-9]+-[0-9]+$/.test(path.basename(directory))) {
    throw new Error("Refusing to inspect a registry outside the isolated automation profile");
  }
  const db = new DatabaseSync(path.join(directory, "widget-packages.sqlite3"), { readOnly: true });
  try {
    const row = db.prepare("SELECT p.version, p.surface_json, m.revision, s.data_model_json FROM widget_packages p CROSS JOIN widget_registry_meta m LEFT JOIN widget_interaction_state s ON s.capability_id=p.capability_id AND s.package_sha256=p.package_sha256 WHERE p.capability_id=? AND m.singleton=1").get(widgetId);
    return row ? { version: row.version, revision: row.revision,
      defaults: JSON.parse(Buffer.from(row.surface_json).toString("utf8")).data_model,
      data_model: row.data_model_json ? JSON.parse(Buffer.from(row.data_model_json).toString("utf8")) : null } : null;
  } finally { db.close(); }
};
// Read the shared catalog exposed to automation clients. Saved interaction
// values remain private and the inspected package retains declared defaults.
const verifyDiscovery = async (widgetId, expectedVersion, phase) => {
  let after;
  let revision;
  let entry;
  for (let pageNumber = 0; pageNumber < 100; pageNumber += 1) {
    const result = await page.request("widgets.list", {
      limit: 50, ...(after ? { after } : {}), ...(revision === undefined ? {} : { registry_revision: revision }),
    });
    revision ??= result.registry_revision;
    assert.equal(result.registry_revision, revision);
    entry = result.entries.find(item => item.capability_id === widgetId);
    if (entry || !result.next) break;
    after = result.next;
  }
  assert.ok(entry, "Installed widget was not discoverable: " + widgetId);
  assert.equal(entry.version, expectedVersion);
  assert.ok(entry.a2ui_components.length > 0 && entry.urne_node_id && entry.catalog_sha256);
  const inspection = await page.request("widgets.inspect", { capability_id: widgetId });
  assert.equal(inspection.capability_id, widgetId);
  assert.equal(inspection.version, expectedVersion);
  assert.deepEqual(inspection.a2ui_components, entry.a2ui_components);
  assert.equal(inspection.package.capability.id, widgetId);
  const stored = await registrySnapshot(widgetId);
  assert.deepEqual(inspection.package.surface.data_model, stored.defaults);
  lifecycle.discovery.push({ phase, capability_id: widgetId, version: expectedVersion,
    registry_revision: revision, catalog_sha256: entry.catalog_sha256, urne_node_id: entry.urne_node_id,
    a2ui_components: entry.a2ui_components, declared_defaults_verified: true });
};
const capturedShots = [];
const captureScreenshot = async (index) => {
  await page.screenshot(shots[index]);
  capturedShots.push(`apps/hermes-native/artifacts/agent-ui/${shots[index]}`);
};
try {
  const readyUntil = Date.now() + 60_000;
  do {
    lastState = await page.state();
    if (lastState.gateway?.state === "connected" && lastState.chat?.new_chat_model_selection?.status === "ready") break;
    await sleep(500);
  } while (Date.now() < readyUntil);
  if (lastState?.gateway?.state !== "connected" || lastState.chat?.new_chat_model_selection?.status !== "ready") throw new Error("Isolated Gateway/model selection did not become ready");
  if (lastState.route_title !== "New session" || lastState.chat?.active_runtime_session_id || lastState.chat?.transcript_total_message_count !== 0) throw new Error("Expected an untouched New session");
  await captureScreenshot(0);
  const initialRequest = "A compact GPU monitor card with current NVIDIA utilization and free/total VRAM, a small utilization sparkline bound to /_host/gpu/utilization_history, and a warning threshold slider bound through its value property to a numeric local data_model path so user changes persist. Bind readings only to the host telemetry values already described in the request; show unavailable state without fake readings. Keep the example anatomy dimension, values and mutually_exclusive fields exactly as supplied. Do not add a name field to anatomy.";
  if (chatCommands) {
    await page.getByRole("MultilineTextInput", { name: "Message composer" }).fill("/doofus-widget create " + initialRequest);
  } else {
    await page.getByRole("MultilineTextInput", { name: "Message composer" }).fill("");
    try {
      await page.getByRole("DisclosureTriangle", { name: "Reusable widgets" }).click();
    } catch {
      await page.getByRole("Button", { name: "Reusable widgets" }).click();
    }
    await page.getByRole("MultilineTextInput", { name: "Reusable widget request" }).fill(initialRequest);
    await page.getByRole("Button", { name: "Prepare widget request" }).click();
    const preparedControls = collect(await page.tree());
    const composerText = preparedControls.map((item) => item.value ?? item.name ?? "").join("\n");
    if (!composerText.includes("doofus-widget-package-json") || !composerText.includes("GeneratedWidgetPackage")) throw new Error("Widget preparation did not put the catalog-grounded package prompt in the normal composer");
  }
  promptSent = true;
  await page.getByRole("Button", { name: "Run Agent (F5)" }).click();
  const deadline = Date.now() + 180_000;
  let turnFailed = false;
  while (Date.now() < deadline) {
    lastState = await page.state();
    const pending = (lastState.chat?.submission_pending_count ?? 0) > 0;
    if (lastState.status === "Hermes turn failed") {
      turnFailed = true;
      break;
    }
    if (!pending) {
      const preview = await namedControls("Preview generated widget", "Button");
      const labels = collect(await page.tree({ filter: { contains: " · version " } }));
      if (preview.length === 1 && labels.some(node => /^(user[.]widget[.][A-Za-z0-9_.:\/-]+) · version ([0-9.]+)$/.test(node.value ?? node.name ?? ""))) break;
    }
    await sleep(1000);
  }
  const controls = collect(await page.tree({ filter: { contains: "widget" } }));
  const candidate = controls.find((item) => (item.name ?? item.value ?? "").includes("Generated widget candidate"));
  const packagePreview = controls.some((item) => /Preview generated widget/.test(item.name ?? ""));
  capture = { controls: controls.filter((item) => /widget|candidate|preview|install|validation|error/i.test(`${item.name ?? ""} ${item.value ?? ""}`)).slice(-80), candidate_found: Boolean(candidate), preview_available: packagePreview };
  await captureScreenshot(1);
  if (turnFailed) {
    outcome = "provider_turn_failed";
  } else if (Date.now() >= deadline && !candidate) {
    outcome = "model_turn_timed_out";
  } else if (!candidate || !packagePreview) {
    outcome = "model_response_without_valid_candidate";
  } else {
    // Use the native accessibility action for an off-screen preview control.
    await page.getByRole("Button", { name: "Preview generated widget" }).activate();
    const previewDeadline = Date.now() + 20_000;
    let installControl = false;
    while (Date.now() < previewDeadline) {
    const tree = await namedControls("Install validated widget to active profile", "Button");
      installControl = tree.some((item) => item.role === "Button"
        && item.name === "Install validated widget to active profile" && item.enabled !== false);
      if (installControl) break;
      await sleep(500);
    }
    if (!installControl) throw new Error("Validated widget preview did not expose profile install action");
    const initialIdentities = [...new Set((capture.controls ?? []).map(node => node.value ?? node.name ?? "")
      .map(value => /^(user[.]widget[.][A-Za-z0-9_.:\/-]+) · version ([0-9.]+)$/.exec(value))
      .filter(Boolean).map(match => match[1] + "@" + match[2]))];
    if (initialIdentities.length !== 1) throw new Error("Initial candidate identity is ambiguous");
    const [initialId, initialVersion] = initialIdentities[0].split("@");
    const installStarted = performance.now();
    await activateInstallOnce("Install validated widget to active profile");
    const installDeadline = Date.now() + 20000;
    let installed = false;
    do {
      lastState = await page.state();
      const registry = await registrySnapshot(initialId);
      installed = registry?.version === initialVersion && registry.revision > 0;
      if (installed) break;
      await sleep(500);
    } while (Date.now() < installDeadline);
    if (installed) {
      timings.push({ operation: "install_ui_to_registry", duration_ms: performance.now() - installStarted });
      await verifyDiscovery(initialId, initialVersion, "install");
    }
    outcome = installed ? "model_widget_installed_to_disposable_profile" : "previewed_but_install_unconfirmed";
    await captureScreenshot(2);
    capture.install_confirmed = installed;
    const installedText = collect(await page.tree({ filter: { contains: "NVIDIA driver sample" } })).map((node) => node.value ?? node.name ?? "");
    capture.live_gpu_sample_visible = installedText.some((value) => value.includes("Live NVIDIA driver sample"));
    capture.gpu_unavailable_visible = installedText.some((value) => value.includes("GPU telemetry unavailable"));
    if (installed && lifecycle.requested) {
      // Composer commands install directly without opening the inspector.
      // Expand the existing widget panel before inspecting its controls.
      if (chatCommands && (await namedControls("Reusable widgets", "DisclosureTriangle")).length === 1) {
        await page.getByRole("DisclosureTriangle", { name: "Reusable widgets" }).activate();
        await waitForEnabled("Focus docked widget", 1500).catch(() => {});
        await page.state();
      }
      const installedNodes = collect(await page.tree({ filter: { role: "Button", contains: "Rollback user.widget." } }));
      const rollback = installedNodes.find((node) => node.role === "Button"
        && /^Rollback user[.]widget[.].* to last known-good version$/.test(node.name ?? ""));
      const rollbackId = rollback?.name?.match(/^Rollback (.+) to last known-good version$/)?.[1];
      if (rollbackId !== initialId) throw new Error("Installed widget identity was not exposed for lifecycle validation");
      // The transcript candidate can leave the accessibility viewport after installation.
      // Use the version captured from the validated candidate before opening its surface.
      const versionLabel = (capture.controls ?? [])
        .map((node) => node.value ?? node.name ?? "").find((value) => value.startsWith(`${initialId} · version `));
      if (versionLabel?.split(" · version ")[1] !== initialVersion) throw new Error("Installed widget version was not exposed for lifecycle validation");
      // Exercise the generated control before updating the disposable profile.
      // The Task Manager scrolls independently from the transcript. Bring the
      // slider fully into view before sending pointer events to its bounds.
      let slider;
      const sliderDiagnostics = [];
      for (let scroll = 0; scroll <= 8; scroll += 1) {
        await page.state();
        const sliders = collect(await page.tree({ filter: { role: "Slider" } }))
          .filter((node) => node.role === "Slider" && node.enabled && node.bounds
            && node.bounds.x >= 1152 && node.bounds.x < 1425);
        if (sliders.length > 1) throw new Error("Widget slider is ambiguous");
        const candidate = sliders[0];
        const b = candidate?.bounds;
        sliderDiagnostics.push({ name: candidate?.name, bounds: b, visible: candidate?.visible });
        lifecycle.slider_diagnostics = sliderDiagnostics;
        if (candidate?.name && b && b.width >= 20 && b.height >= 5
          && b.y >= 160 && b.y + b.height <= 820) {
          slider = candidate;
          break;
        }
        if (scroll < 8) {
          await page.wheelAt({ x: 1320, y: 700, deltaY: -350 });
          await sleep(250);
        }
      }
      if (!slider) throw new Error("Threshold slider did not enter the visible Task Manager viewport");
      // Allow the scroll animation to settle before a pointer click. The track
      // can extend past the panel's right edge, so its accessible center is
      // used only once the vertical position has remained stable.
      let stable = 0;
      for (let poll = 0; poll < 12 && stable < 3; poll += 1) {
        await sleep(250);
        // Tree queries do not advance the headless renderer. Pump frames before
        // comparing bounds so an animated scroll cannot appear stable.
        await page.state();
        const found = collect(await page.tree({ filter: { role: "Slider", name: slider.name } }))
          .filter(node => node.role === "Slider" && node.name === slider.name);
        if (found.length !== 1) throw new Error("Threshold slider became ambiguous");
        const next = found[0].bounds;
        stable = next && Math.abs(next.y - slider.bounds.y) < 1 ? stable + 1 : 0;
        slider = found[0];
      }
      if (stable < 3) throw new Error("Threshold slider did not settle");
      const initialRegistry = await registrySnapshot(initialId);
      if (!initialRegistry) throw new Error("Installed widget is missing from the isolated registry");
      const beforeSlider = await page.tree({ filter: { role: "Slider", name: slider.name } });
      await page.getByRole("Slider", { name: slider.name }).click();
      const afterSliderState = await page.state();
      const afterSlider = await page.tree({ filter: { role: "Slider", name: slider.name } });
      lifecycle.slider_interaction = {
        before: collect(beforeSlider).filter(n => n.role === "Slider").map(n => n.value),
        after: collect(afterSlider).filter(n => n.role === "Slider").map(n => n.value),
        status: afterSliderState.status,
      };
      // The accessible slider may omit its numeric value. Verify the durable
      // model directly, and use keyboard adjustment if the click hit its default.
      let initialSaved = await registrySnapshot(initialId);
      const baseline = initialRegistry.data_model ?? initialRegistry.defaults;
      if (!initialSaved?.data_model || JSON.stringify(initialSaved.data_model) === JSON.stringify(baseline)) {
        await page.press("ArrowLeft");
        await page.state();
        initialSaved = await registrySnapshot(initialId);
      }
      if (!initialSaved?.data_model || JSON.stringify(initialSaved.data_model) === JSON.stringify(baseline)) {
        await page.press("ArrowRight");
        await page.state();
        initialSaved = await registrySnapshot(initialId);
      }
      if (!initialSaved?.data_model || JSON.stringify(initialSaved.data_model) === JSON.stringify(baseline)) {
        throw new Error("The generated slider did not persist a changed value");
      }
      lifecycle.interaction = "threshold_value_changed_and_persisted";
      await page.getByRole("Button", { name: "Open widget in Dock" }).activate();
      await waitForStatus(/Live widget opened in Dock/);
      const docked = await registrySnapshot(initialId);
      if (JSON.stringify(docked) !== JSON.stringify(initialSaved)) {
        throw new Error("Docking changed the installed widget or its saved values");
      }
      await waitForEnabled("Focus docked widget");
      const dockShot = "live-widget-docked-" + stamp + ".png";
      await page.screenshot(dockShot);
      capturedShots.push("apps/hermes-native/artifacts/agent-ui/" + dockShot);
      lifecycle.docked = true;
      if (chatCommands) {
        for (const command of ["/doofus-widget list", "/doofus-widget inspect " + initialId]) {
          const visibleCount = state => Math.max(state.chat?.transcript_visible_message_count ?? 0,
            state.chat?.transcript_total_message_count ?? 0);
          const before = visibleCount(await page.state());
          await page.getByRole("MultilineTextInput", { name: "Message composer" }).fill(command);
          await waitForEnabled("Send");
          await page.getByRole("Button", { name: "Send" }).activate();
          const limit = Date.now() + 180_000;
          let completed = false;
          do {
            await sleep(1000);
            const state = await page.state();
            if (state.status === "Hermes turn failed") throw new Error("Workspace command provider turn failed");
            const after = visibleCount(state);
            lifecycle.chat_command_observation = { command, before, after,
              can_stop: state.chat?.can_stop ?? null, status: String(state.status ?? "").slice(0,160) };
            completed = after >= before + 2
              && !state.chat?.can_stop && (state.chat?.submission_pending_count ?? 0) === 0;
          } while (!completed && Date.now() < limit);
          if (!completed) throw new Error("Workspace command did not complete");
          lifecycle.chat_commands.push({ command, completed: true });
        }
      }
      lifecycle.update = await generateAndApply({
        request: "Update the selected GPU monitor widget. Keep surface.data_model exactly unchanged, including /warning_threshold and its numeric type. Keep the warning threshold slider value bound to /warning_threshold with its existing component and keep every host GPU binding. Add only a compact text label for the GPU name bound to /_host/gpu/name. Keep the real utilization history sparkline. Increment the widget version.",
        update: true, previousId: initialId, previousVersion: initialVersion,
      });
      const beforeRollback = await registrySnapshot(initialId);
      if (beforeRollback?.version !== lifecycle.update.version || !beforeRollback.data_model) {
        throw new Error("Updated widget and its persisted value were not found in the isolated registry");
      }
      if (JSON.stringify(beforeRollback.data_model) !== JSON.stringify(initialSaved.data_model)) {
        throw new Error("Widget update did not preserve the exercised threshold value");
      }
      lifecycle.update.persisted_values_preserved = true;
      await verifyDiscovery(initialId, lifecycle.update.version, "update");
      const rollbackStarted = performance.now();
      await page.getByRole("Button", { name: `Rollback ${initialId} to last known-good version` }).activate();
      const rollbackDeadline = Date.now() + 20_000;
      let rolledBack;
      do {
        await page.state();
        rolledBack = await registrySnapshot(initialId);
        if (rolledBack?.version === initialVersion && rolledBack.revision > beforeRollback.revision) break;
        await sleep(500);
      } while (Date.now() < rollbackDeadline);
      if (rolledBack?.version !== initialVersion || rolledBack.revision <= beforeRollback.revision
        || JSON.stringify(rolledBack.data_model) !== JSON.stringify(initialSaved.data_model)) {
        throw new Error("Rollback version and persisted compatible values were not confirmed");
      }
      timings.push({ operation: "rollback_ui_to_registry", duration_ms: performance.now() - rollbackStarted });
      lifecycle.rollback = { version: rolledBack.version, registry_revision: rolledBack.revision, persisted_values_preserved: true };
      await verifyDiscovery(initialId, initialVersion, "rollback");
      await page.getByRole("Button", { name: "Open live widget" }).activate();
      await waitForStatus(/Opened transient widget instance/);
      const reopened = await registrySnapshot(initialId);
      if (JSON.stringify(reopened) !== JSON.stringify(rolledBack)) throw new Error("Reopening changed persisted widget state");
      lifecycle.reopened = true;
      // Open a separate chat so earlier candidates cannot share the preview action.
      const previousSession = lastState.chat?.active_runtime_session_id;
      await page.getByRole("Button", { name: "Sessions" }).activate();
      await waitForEnabled("+  New session");
      await page.getByRole("Button", { name: "+  New session" }).activate();
      const newChatDeadline = Date.now() + 30_000;
      do {
        lastState = await page.state();
        const currentSession = lastState.chat?.active_runtime_session_id;
        if (currentSession && currentSession !== previousSession && (await namedControls("Preview generated widget", "Button")).length === 0) break;
        await sleep(500);
      } while (Date.now() < newChatDeadline);
      if (!lastState.chat?.active_runtime_session_id || lastState.chat.active_runtime_session_id === previousSession
        || (await namedControls("Preview generated widget", "Button")).length !== 0) {
        throw new Error("A separate chat did not open for the second widget");
      }
      lifecycle.second_widget = await generateAndApply({
        request: "Create a separate reusable focus timer settings card with a slider for session duration in minutes, a toggle for sound enabled, and a text label bound to the selected duration. Use only declarative local data and no external calls. Choose a new widget identity.",
        update: false, previousId: initialId,
      });
      await verifyDiscovery(lifecycle.second_widget.capability_id, lifecycle.second_widget.version, "second_widget");
      outcome = "model_widget_lifecycle_verified_in_disposable_profile";
    }
  }
} catch (error) {
  outcome = promptSent ? "live_widget_generation_failed" : "failed_before_prompt";
  capture = { ...(capture ?? {}), error: error?.message ?? String(error), last_state: lastState ?? null };
  try {
    const diagnostics = [
      ...await namedControls("Prepare update for selected widget", "Button"),
      ...await namedControls("Prepare widget request", "Button"),
      ...await namedControls("Reusable widget request", "MultilineTextInput"),
      ...await namedControls("Send", "Button"),
    ];
    capture.action_diagnostics = diagnostics;
    const failureShot = `live-widget-failure-${stamp}.png`;
    await page.screenshot(failureShot);
    capturedShots.push(`apps/hermes-native/artifacts/agent-ui/${failureShot}`);
  } catch {}
  if (!capturedShots.some((file) => file.endsWith(shots[1]))) {
    try { await captureScreenshot(1); } catch {}
  }
} finally {
  try { await page.close(); } catch {}
  const receipt = {
    schema_version: 1,
    kind: "hermes_native_live_widget_generation",
    started_at: stamp,
    finished_at: new Date().toISOString(),
    model: lastState?.chat?.new_chat_model_selection?.model ?? null,
    provider_route: providerRoute,
    provider: lastState?.chat?.new_chat_model_selection?.provider ?? null,
    outcome,
    prompt_sent: promptSent,
    gateway_state: lastState?.gateway?.state ?? null,
    runtime_session_id: lastState?.chat?.active_runtime_session_id ?? null,
    transcript_message_count: lastState?.chat?.transcript_total_message_count ?? null,
    app_status: lastState?.status ?? null,
    submission_pending_count: lastState?.chat?.submission_pending_count ?? null,
    capture,
    lifecycle,
    timings,
    timing_method: "Elapsed time from UI activation to observed durable registry revision in an off-screen native app.",
    screenshots: capturedShots,
  };
  const result = path.join(artifactDir, `live-widget-result-${stamp}.json`);
  const tmp = `${result}.tmp`;
  await writeFile(tmp, `${JSON.stringify(receipt, null, 2)}\n`, { flag: "wx" });
  await rename(tmp, result);
  process.stdout.write(`${JSON.stringify({ ...receipt, result_file: result })}\n`);
  if (outcome !== (lifecycle.requested ? "model_widget_lifecycle_verified_in_disposable_profile" : "model_widget_installed_to_disposable_profile")) process.exitCode = 1;
}
