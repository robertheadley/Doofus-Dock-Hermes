import { mkdir, realpath, rename, writeFile } from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";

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
const safeEnv = Object.fromEntries(["PATH", "SystemRoot", "WINDIR", "TEMP", "TMP", "USERPROFILE", "LOCALAPPDATA", "APPDATA", "HOMEDRIVE", "HOMEPATH"]
  .filter((key) => process.env[key]).map((key) => [key, process.env[key]]));
safeEnv.HERMES_HOME = profile;
safeEnv.PATH = `${scripts}${path.delimiter}${safeEnv.PATH ?? ""}`;
safeEnv.OLLAMA_API_KEY = "ollama-local-no-auth";
const page = await HermesPage.launch({ command: executable, args: ["--stdio-live-gateway"], cwd: repo, env: safeEnv, readyTimeoutMs: 60_000, requestTimeoutMs: 15_000 });
const artifactDir = path.resolve("apps/hermes-native/artifacts/agent-ui");
await mkdir(artifactDir, { recursive: true });
const stamp = new Date().toISOString().replaceAll(":", "-").replaceAll(".", "-");
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const collect = (node, out = []) => {
  if (node?.name || node?.value) out.push({ role: node.role, name: node.name, value: node.value });
  for (const child of node?.children ?? []) collect(child, out);
  return out;
};
let promptSent = false;
let outcome = "failed_before_prompt";
let lastState;
let capture = null;
const shots = [`live-widget-before-${stamp}.png`, `live-widget-candidate-${stamp}.png`, `live-widget-installed-${stamp}.png`];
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
  await page.getByRole("MultilineTextInput", { name: "Message composer" }).fill("");
  try {
    await page.getByRole("DisclosureTriangle", { name: "Reusable widgets" }).click();
  } catch {
    await page.getByRole("Button", { name: "Reusable widgets" }).click();
  }
  await page.getByRole("MultilineTextInput", { name: "Reusable widget request" }).fill("A compact GPU monitor card with current NVIDIA utilization and free/total VRAM, a small utilization sparkline, and a warning threshold slider. Bind readings only to the host telemetry values already described in the request; show unavailable state without fake readings.");
  await page.getByRole("Button", { name: "Prepare widget request" }).click();
  const preparedControls = collect(await page.tree());
  const composerText = preparedControls.map((item) => item.value ?? item.name ?? "").join("\n");
  if (!composerText.includes("doofus-widget-package-json") || !composerText.includes("catalog_sha256")) throw new Error("Widget preparation did not put the catalog-grounded package prompt in the normal composer");
  promptSent = true;
  await page.getByRole("Button", { name: "Run Agent (F5)" }).click();
  const deadline = Date.now() + 180_000;
  while (Date.now() < deadline) {
    lastState = await page.state();
    const count = lastState.chat?.transcript_total_message_count ?? 0;
    const pending = (lastState.chat?.submission_pending_count ?? 0) > 0;
    if (!pending && count >= 2) break;
    await sleep(1000);
  }
  const controls = collect(await page.tree({ filter: { contains: "widget" } }));
  const candidate = controls.find((item) => (item.name ?? item.value ?? "").includes("Generated widget candidate"));
  const packagePreview = controls.some((item) => /Preview generated widget/.test(item.name ?? ""));
  capture = { controls: controls.filter((item) => /widget|candidate|preview|install|validation|error/i.test(`${item.name ?? ""} ${item.value ?? ""}`)).slice(-80), candidate_found: Boolean(candidate), preview_available: packagePreview };
  await captureScreenshot(1);
  if (!candidate || !packagePreview) {
    outcome = "model_response_without_valid_candidate";
  } else {
    await page.getByRole("Button", { name: "Preview generated widget" }).click();
    const previewDeadline = Date.now() + 20_000;
    let installControl = false;
    while (Date.now() < previewDeadline) {
      const tree = collect(await page.tree());
      installControl = tree.some((item) => /Install to this profile/.test(item.name ?? ""));
      if (installControl) break;
      await sleep(500);
    }
    if (!installControl) throw new Error("Validated widget preview did not expose profile install action");
    await page.getByRole("Button", { name: "Install to this profile" }).click();
    await sleep(1500);
    const installedTree = collect(await page.tree({ filter: { contains: "Installed in this profile" } }));
    const installed = installedTree.some((item) => /Installed in this profile/.test(item.name ?? item.value ?? ""));
    outcome = installed ? "model_widget_installed_to_disposable_profile" : "previewed_but_install_unconfirmed";
    await captureScreenshot(2);
    capture.install_confirmed = installed;
  }
} catch (error) {
  outcome = promptSent ? "live_widget_generation_failed" : "failed_before_prompt";
  capture = { error: error?.message ?? String(error), last_state: lastState ?? null };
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
    provider: lastState?.chat?.new_chat_model_selection?.provider ?? null,
    outcome,
    prompt_sent: promptSent,
    gateway_state: lastState?.gateway?.state ?? null,
    runtime_session_id: lastState?.chat?.active_runtime_session_id ?? null,
    transcript_message_count: lastState?.chat?.transcript_total_message_count ?? null,
    app_status: lastState?.status ?? null,
    submission_pending_count: lastState?.chat?.submission_pending_count ?? null,
    capture,
    screenshots: capturedShots,
  };
  const result = path.join(artifactDir, `live-widget-result-${stamp}.json`);
  const tmp = `${result}.tmp`;
  await writeFile(tmp, `${JSON.stringify(receipt, null, 2)}\n`, { flag: "wx" });
  await rename(tmp, result);
  process.stdout.write(`${JSON.stringify({ ...receipt, result_file: result })}\n`);
  if (outcome !== "model_widget_installed_to_disposable_profile") process.exitCode = 1;
}
