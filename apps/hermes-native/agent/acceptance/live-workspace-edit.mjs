import { mkdir, realpath, rename, writeFile } from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";

// The live test may start only an explicitly isolated Hermes profile.
for (const key of ["HERMES_TEST_PROFILE", "HERMES_TEST_EXE", "HERMES_TEST_SCRIPTS", "CHEAPERINFERENCE_API_KEY"]) {
  if (!process.env[key]) throw new Error(`${key} is required`);
}
const temp = await realpath(process.env.TEMP);
const profile = await realpath(process.env.HERMES_TEST_PROFILE);
const scripts = await realpath(process.env.HERMES_TEST_SCRIPTS);
const profileRoot = path.dirname(profile);
if (path.dirname(profileRoot).toLowerCase() !== temp.toLowerCase()
  || !/^HermesNative-Delivery-Test-[A-Za-z0-9-]+$/i.test(path.basename(profileRoot))
  || path.basename(profile).toLowerCase() !== "gateway-profile"
  || !scripts.toLowerCase().startsWith(`${temp.toLowerCase()}${path.sep}`)) throw new Error("An isolated TEMP test profile is required");
const { HermesPage } = await import(pathToFileURL(path.resolve("apps/hermes-native/agent/hermes-page.mjs")));
const env = Object.fromEntries(["PATH", "SystemRoot", "WINDIR", "TEMP", "TMP", "USERPROFILE", "LOCALAPPDATA", "APPDATA", "HOMEDRIVE", "HOMEPATH", "ProgramFiles", "ProgramW6432"]
  .filter((key) => process.env[key]).map((key) => [key, process.env[key]]));
env.HERMES_HOME = profile;
env.PATH = `${scripts}${path.delimiter}${env.PATH ?? ""}`;
env.CHEAPERINFERENCE_API_KEY = process.env.CHEAPERINFERENCE_API_KEY;
if (process.env.HERMES_RUNTIME_DIR) {
  const runtime = await realpath(process.env.HERMES_RUNTIME_DIR);
  if (!runtime.toLowerCase().startsWith(`${temp.toLowerCase()}${path.sep}`)) throw new Error("Runtime must be under TEMP");
  env.HERMES_RUNTIME_DIR = runtime;
}
const page = await HermesPage.launch({ command: await realpath(process.env.HERMES_TEST_EXE), args: ["--stdio-live-gateway"], env, readyTimeoutMs: 60_000 });
const out = path.resolve("apps/hermes-native/artifacts/agent-ui");
await mkdir(out, { recursive: true });
const stamp = new Date().toISOString().replaceAll(":", "-").replaceAll(".", "-");
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const flatten = (node) => [node, ...(node.children ?? []).flatMap(flatten)];
const controls = async (name, role) => flatten(await page.tree({ filter: { name, role } }))
  .filter((node) => node.name === name && node.role === role);
const wait = async (check, label, timeout = 60_000) => {
  const deadline = Date.now() + timeout;
  do {
    const state = await page.state();
    if (await check(state)) return state;
    await sleep(500);
  } while (Date.now() < deadline);
  throw new Error(`Timed out waiting for ${label}`);
};
const activate = async (name) => {
  await wait(async () => { const found = await controls(name, "Button"); return found.length === 1 && found[0].enabled; }, name);
  await page.getByRole("Button", { name }).activate();
};
const shots = [];
const screenshot = async (stage) => {
  const file = `live-workspace-edit-${stage}-${stamp}.png`;
  await page.screenshot(file);
  shots.push(`apps/hermes-native/artifacts/agent-ui/${file}`);
};
const receipt = { schema_version: 1, kind: "hermes_native_live_workspace_edit", started_at: stamp,
  outcome: "failed", stages: [], screenshots: shots };
try {
  const ready = await wait((s) => s.gateway?.state === "connected" && s.chat?.new_chat_model_selection?.status === "ready", "isolated Gateway");
  if (ready.route_title !== "New session" || ready.chat?.transcript_total_message_count !== 0) throw new Error("Expected an untouched New session");
  receipt.model = ready.chat.new_chat_model_selection.model;
  await page.getByRole("DisclosureTriangle", { name: "Workspace UI editing" }).activate();
  await page.getByRole("MultilineTextInput", { name: "Workspace UI edit request" })
    .fill("Use compact spacing of 6 pixels and widget radius of 8 pixels. Keep the Task Manager visible. Prepare a reviewable appearance proposal.");
  await activate("Prepare workspace UI edit");
  await wait((s) => /Workspace UI edit added to the chat draft/.test(s.status ?? ""), "prepared draft");
  await activate("Run Agent (F5)");
  const offered = await wait(async (s) => (s.chat?.transcript_total_message_count ?? 0) >= 2
    && (await controls("Preview UI patch", "Button")).length === 1, "model UI proposal", 180_000);
  receipt.session_id = offered.chat?.active_runtime_session_id;
  receipt.stages.push("model_proposal");
  await screenshot("proposal");
  await activate("Preview UI patch");
  await wait((s) => /UI patch preview active/.test(s.status ?? ""), "temporary preview");
  receipt.stages.push("preview");
  await screenshot("preview");
  await activate("Apply UI patch");
  await wait((s) => /UI patch applied · revision/.test(s.status ?? ""), "apply receipt");
  receipt.stages.push("apply");
  await activate("Rollback UI patch");
  await wait((s) => /UI patch rolled back · revision/.test(s.status ?? ""), "rollback receipt");
  receipt.stages.push("rollback");
  await screenshot("rollback");
  await activate("Redo UI patch");
  await wait((s) => /UI patch reapplied · revision/.test(s.status ?? ""), "redo receipt");
  receipt.stages.push("redo");
  receipt.outcome = "verified_in_disposable_profile";
} catch (error) {
  receipt.error = error?.message ?? String(error);
} finally {
  try { await page.close(); } catch {}
  receipt.finished_at = new Date().toISOString();
  const file = path.join(out, `live-workspace-edit-${stamp}.json`);
  const tmp = `${file}.tmp`;
  await writeFile(tmp, JSON.stringify(receipt, null, 2) + "\n", { flag: "wx" });
  await rename(tmp, file);
  process.stdout.write(JSON.stringify({ receipt: file, outcome: receipt.outcome, stages: receipt.stages, error: receipt.error }) + "\n");
  if (receipt.outcome !== "verified_in_disposable_profile") process.exitCode = 1;
}
