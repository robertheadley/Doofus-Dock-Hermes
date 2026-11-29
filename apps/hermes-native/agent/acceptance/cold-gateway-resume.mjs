import { execFileSync } from "node:child_process";
import { mkdir, readFile, realpath, rename, writeFile } from "node:fs/promises";
import path from "node:path";
import { HermesPage } from "../hermes-page.mjs";

const env = process.env;
for (const key of ["HERMES_TEST_PROFILE", "HERMES_TEST_EXE", "HERMES_TEST_SCRIPTS", "HERMES_TEST_SESSION_ID", "HERMES_TEST_PHASE"]) {
  if (!env[key]) throw new Error(key + " is required");
}
const workspace = await realpath(process.cwd());
const temp = await realpath(env.TEMP || env.TMP || "");
const profile = await realpath(env.HERMES_TEST_PROFILE);
const executable = await realpath(env.HERMES_TEST_EXE);
const scripts = await realpath(env.HERMES_TEST_SCRIPTS);
const profileRoot = path.dirname(profile);
const sessionId = env.HERMES_TEST_SESSION_ID;
const phase = env.HERMES_TEST_PHASE;
if (path.dirname(profileRoot).toLowerCase() !== temp.toLowerCase()
  || !/^HermesNative-Delivery-Test-[0-9-]+$/i.test(path.basename(profileRoot))
  || path.basename(profile).toLowerCase() !== "gateway-profile") throw new Error("Profile must be a disposable HermesNative-Delivery-Test under TEMP");
if (executable.toLowerCase() !== path.join(workspace, "target", "debug", "hermes-automation.exe").toLowerCase()) throw new Error("Automation binary must come from this checkout");
if (scripts.toLowerCase() !== path.join(temp, "hermes-native-pinned-test-venv", "Scripts").toLowerCase()) throw new Error("Hermes CLI venv must be pinned under TEMP");
if (!/^local-[a-f0-9]{64}$/i.test(sessionId)) throw new Error("Session ID must be a local runtime ID");
if (!/^(before|after)_gateway_restart$/.test(phase)) throw new Error("Invalid restart phase");

const gateway = JSON.parse(await readFile(path.join(profile, "gateway_state.json"), "utf8"));
if (gateway.gateway_state !== "running" || gateway.hermes_home.toLowerCase() !== profile.toLowerCase()
  || !Number.isInteger(gateway.pid) || gateway.active_agents !== 0) throw new Error("Gateway is not idle and owned by the exact disposable profile");

const page = await HermesPage.launch({
  command: executable,
  args: ["--stdio-live-gateway"],
  cwd: workspace,
  env: { ...env, HERMES_HOME: profile, PATH: scripts + ";" + (env.PATH || "") },
  readyTimeoutMs: 60000,
  requestTimeoutMs: 15000,
});
const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const rows = async () => {
  const tree = await page.tree();
  const found = [];
  const walk = (node) => {
    if (!node) return;
    if (typeof node.test_id === "string" && node.test_id.startsWith("session.row.")) found.push({
      id: node.test_id.slice("session.row.".length), enabled: node.enabled === true,
    });
    for (const child of node.children || []) walk(child);
  };
  walk(tree);
  return found;
};
let result;
try {
  let connected;
  const deadline = Date.now() + 60000;
  do {
    connected = await page.state();
    if (connected.gateway && connected.gateway.state === "connected") break;
    await delay(500);
  } while (Date.now() < deadline);

  const beforeRows = await rows();
  const duplicatesBefore = beforeRows.map((row) => row.id).filter((id, i, all) => all.indexOf(id) !== i);
  const target = beforeRows.filter((row) => row.id === sessionId);
  if (!connected.gateway || connected.gateway.state !== "connected") throw new Error("Fresh app did not connect to the isolated Gateway");
  if (duplicatesBefore.length) throw new Error("Duplicate session IDs appeared before resume");
  if (target.length !== 1 || !target[0].enabled) throw new Error("Expected exactly one enabled target session row");

  await page.getByTestId("session.row." + sessionId).click();
  let resumed;
  const resumeDeadline = Date.now() + 30000;
  do {
    resumed = await page.state();
    if (resumed.chat && resumed.chat.active_runtime_session_id === sessionId
      && Number.isSafeInteger(resumed.chat.transcript_total_message_count)
      && resumed.chat.transcript_total_message_count >= 2
      && resumed.chat.transcript_page_loading !== true) break;
    await delay(250);
  } while (Date.now() < resumeDeadline);

  const afterRows = await rows();
  const duplicatesAfter = afterRows.map((row) => row.id).filter((id, i, all) => all.indexOf(id) !== i);
  const checks = {
    gateway_connected: resumed.gateway && resumed.gateway.state === "connected",
    profile_identity_matches: resumed.chat && resumed.chat.gateway_identity && resumed.chat.gateway_identity.matches === true,
    target_session_active: resumed.chat && resumed.chat.active_runtime_session_id === sessionId,
    transcript_restored: resumed.chat && Number.isSafeInteger(resumed.chat.transcript_total_message_count) && resumed.chat.transcript_total_message_count >= 2,
    no_pending_submission: resumed.chat && resumed.chat.submission_pending === false && resumed.chat.submission_pending_count === 0,
    no_uncertain_submission: resumed.chat && resumed.chat.submission_uncertain === false,
    no_pending_approval: resumed.chat && resumed.chat.approval_pending_count === 0,
    no_pending_clarification: resumed.chat && resumed.chat.clarify_pending_count === 0,
    session_rows_unique: duplicatesAfter.length === 0 && afterRows.filter((row) => row.id === sessionId).length === 1,
    prompt_not_submitted: true,
  };
  result = {
    schema: "hermes-native-cold-gateway-resume/1", phase,
    outcome: Object.values(checks).every(Boolean) ? "pass" : "fail",
    observed_at: new Date().toISOString(),
    source_commit: execFileSync("git", ["rev-parse", "HEAD"], { cwd: workspace, encoding: "utf8" }).trim(),
    gateway_pid: gateway.pid, session_id: sessionId,
    session_count: resumed.gateway ? resumed.gateway.session_count : null,
    transcript_message_count: resumed.chat ? resumed.chat.transcript_total_message_count : null,
    visible_session_rows: afterRows.length, duplicate_session_ids: Array.from(new Set(duplicatesAfter)),
    checks,
  };
} catch (error) {
  result = {
    schema: "hermes-native-cold-gateway-resume/1", phase, outcome: "error",
    observed_at: new Date().toISOString(), error_type: error.name || "Error",
    error: String(error.message || "unknown").replace(/(?:Bearer\s+|api[_ -]?key\s*[=:]\s*)\S+/gi, "[redacted]").slice(0, 300),
    gateway_pid: gateway.pid, session_id: sessionId, prompt_submitted: false,
  };
} finally {
  await page.close();
}
const dir = path.join(workspace, "apps", "hermes-native", "artifacts", "agent-ui");
await mkdir(dir, { recursive: true });
const name = "cold-gateway-resume-" + phase + "-" + result.observed_at.replaceAll(":", "-").replaceAll(".", "-") + ".json";
const output = path.join(dir, name);
const tempPath = output + ".tmp";
await writeFile(tempPath, JSON.stringify(result, null, 2) + "\n", { flag: "wx" });
await rename(tempPath, output);
console.log(JSON.stringify({ ...result, artifact: path.relative(workspace, output).replaceAll("\\", "/") }));
if (result.outcome !== "pass") process.exitCode = 1;