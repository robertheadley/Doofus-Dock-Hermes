import { execFileSync } from "node:child_process";
import { mkdir, realpath, rename, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { redactError, validatePackageDirectory, validateTestProfile } from "./package-cold-gateway-resume-core.mjs";

const env = process.env;
const required = ["HERMES_TEST_PACKAGE", "HERMES_TEST_PROFILE", "HERMES_TEST_SCRIPTS", "HERMES_TEST_SESSION_ID", "HERMES_TEST_PHASE"];
for (const key of required) if (!env[key]) throw new Error(`${key} is required`);
if (process.platform !== "win32") throw new Error("Portable Hermes package acceptance requires Windows");
if (!/^local-[a-f0-9]{64}$/i.test(env.HERMES_TEST_SESSION_ID)) throw new Error("Session ID must be a local runtime ID");
if (!/^(before|after)_gateway_restart$/.test(env.HERMES_TEST_PHASE)) throw new Error("HERMES_TEST_PHASE must be before_gateway_restart or after_gateway_restart");

const repo = await realpath(fileURLToPath(new URL("../../../../", import.meta.url)));
const temp = await realpath(env.TEMP || env.TMP);
const sourceCommit = execFileSync("git", ["-C", repo, "rev-parse", "HEAD"], { encoding: "utf8" }).trim();
const cargoManifest = await (await import("node:fs/promises")).readFile(path.join(repo, "apps", "hermes-native", "Cargo.toml"), "utf8");
const dockPins = [...new Set([...cargoManifest.matchAll(/doofusdock-[\w-]+\s*=\s*\{[^}]*rev\s*=\s*"([0-9a-f]{40})"/g)].map((match) => match[1]))];
if (dockPins.length !== 1) throw new Error(`Expected one DoofusDock pin in Cargo.toml, found ${dockPins.length}`);
const packageInfo = await validatePackageDirectory(env.HERMES_TEST_PACKAGE, {
  tempRoot: temp,
  expectedSourceCommit: sourceCommit,
  expectedDoofusdockPin: dockPins[0],
});
if (packageInfo.manifest.hermes_source !== "8783054ef6cbafd86f10892241436862c1171a66") {
  throw new Error("Package Hermes source pin does not match the accepted source snapshot");
}
const profileInfo = await validateTestProfile(env.HERMES_TEST_PROFILE, { tempRoot: temp });
try { process.kill(profileInfo.gateway.pid, 0); }
catch { throw new Error("Gateway state reports running but its recorded process is not alive"); }
const scripts = await realpath(env.HERMES_TEST_SCRIPTS);
if (path.dirname(scripts).toLowerCase() !== path.join(temp, "hermes-native-pinned-test-venv").toLowerCase()
  || path.basename(scripts).toLowerCase() !== "scripts") throw new Error("HERMES_TEST_SCRIPTS must be the pinned CLI Scripts directory under TEMP");

const helper = path.join(packageInfo.directory, "hermes-automation.exe");
const helperModule = path.join(packageInfo.directory, "agent", "hermes-page.mjs");
const { HermesPage } = await import(pathToFileURL(helperModule).href);
const childEnv = {
  HERMES_HOME: profileInfo.profile,
  PATH: `${scripts};${env.PATH || ""}`,
  ...(env.SystemRoot ? { SystemRoot: env.SystemRoot } : {}),
  ...(env.WINDIR ? { WINDIR: env.WINDIR } : {}),
  ...(env.TEMP ? { TEMP: env.TEMP } : {}),
  ...(env.TMP ? { TMP: env.TMP } : {}),
};
let page;
const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const rows = async () => {
  const tree = await page.tree();
  const result = [];
  const walk = (node) => {
    if (!node) return;
    if (typeof node.test_id === "string" && node.test_id.startsWith("session.row.")) {
      result.push({ id: node.test_id.slice("session.row.".length), enabled: node.enabled === true });
    }
    for (const child of node.children || []) walk(child);
  };
  walk(tree);
  return result;
};
let result;
try {
  page = await HermesPage.launch({
    command: helper,
    args: ["--stdio-live-gateway"],
    cwd: packageInfo.directory,
    env: childEnv,
    readyTimeoutMs: 60000,
    requestTimeoutMs: 15000,
  });
  let connected;
  const deadline = Date.now() + 60000;
  do {
    connected = await page.state();
    if (connected.gateway?.state === "connected") break;
    await delay(500);
  } while (Date.now() < deadline);
  const initialRows = await rows();
  const duplicateIds = (values) => values.map((row) => row.id).filter((id, index, all) => all.indexOf(id) !== index);
  if (connected.gateway?.state !== "connected") throw new Error("Packaged app did not connect to the isolated Gateway");
  if (duplicateIds(initialRows).length) throw new Error("Duplicate session row IDs appeared before resume");
  const target = initialRows.filter((row) => row.id === env.HERMES_TEST_SESSION_ID);
  if (target.length !== 1 || !target[0].enabled) throw new Error("Expected exactly one enabled target session row");

  await page.getByTestId(`session.row.${env.HERMES_TEST_SESSION_ID}`).click();
  let resumed;
  const resumeDeadline = Date.now() + 30000;
  do {
    resumed = await page.state();
    if (resumed.chat?.active_runtime_session_id === env.HERMES_TEST_SESSION_ID
      && Number.isSafeInteger(resumed.chat.transcript_total_message_count)
      && resumed.chat.transcript_total_message_count >= 2
      && resumed.chat.transcript_page_loading !== true) break;
    await delay(250);
  } while (Date.now() < resumeDeadline);
  const finalRows = await rows();
  const duplicates = duplicateIds(finalRows);
  const checks = {
    gateway_connected: resumed.gateway?.state === "connected",
    profile_identity_matches: resumed.chat?.gateway_identity?.matches === true,
    target_session_active: resumed.chat?.active_runtime_session_id === env.HERMES_TEST_SESSION_ID,
    transcript_restored: Number.isSafeInteger(resumed.chat?.transcript_total_message_count) && resumed.chat.transcript_total_message_count >= 2,
    no_pending_submission: resumed.chat?.submission_pending === false && resumed.chat?.submission_pending_count === 0,
    no_uncertain_submission: resumed.chat?.submission_uncertain === false,
    no_pending_approval: resumed.chat?.approval_pending_count === 0,
    no_pending_clarification: resumed.chat?.clarify_pending_count === 0,
    session_rows_unique: duplicates.length === 0 && finalRows.filter((row) => row.id === env.HERMES_TEST_SESSION_ID).length === 1,
    prompt_not_submitted: true,
  };
  result = {
    schema: "hermes-native-portable-cold-gateway-resume/1",
    phase: env.HERMES_TEST_PHASE,
    outcome: Object.values(checks).every(Boolean) ? "pass" : "fail",
    observed_at: new Date().toISOString(),
    package: {
      directory_name: path.basename(packageInfo.directory),
      source_commit: packageInfo.manifest.source_commit,
      hermes_source: packageInfo.manifest.hermes_source,
      doofusdock_source: packageInfo.manifest.doofusdock_source,
      files: packageInfo.files,
    },
    gateway_pid: profileInfo.gateway.pid,
    session_id: env.HERMES_TEST_SESSION_ID,
    session_count: resumed.gateway?.session_count ?? null,
    transcript_message_count: resumed.chat?.transcript_total_message_count ?? null,
    visible_session_rows: finalRows.length,
    duplicate_session_ids: [...new Set(duplicates)],
    checks,
  };
} catch (error) {
  result = {
    schema: "hermes-native-portable-cold-gateway-resume/1",
    phase: env.HERMES_TEST_PHASE,
    outcome: "error",
    observed_at: new Date().toISOString(),
    error_type: error?.name || "Error",
    error: redactError(error?.message),
    package: {
      directory_name: path.basename(packageInfo.directory),
      source_commit: packageInfo.manifest.source_commit,
      hermes_source: packageInfo.manifest.hermes_source,
      doofusdock_source: packageInfo.manifest.doofusdock_source,
    },
    gateway_pid: profileInfo.gateway.pid,
    session_id: env.HERMES_TEST_SESSION_ID,
    prompt_submitted: false,
  };
} finally {
  if (page && !page.closed) await page.close();
}

const artifacts = path.join(repo, "apps", "hermes-native", "artifacts", "agent-ui");
await mkdir(artifacts, { recursive: true });
const timestamp = result.observed_at.replaceAll(":", "-").replaceAll(".", "-");
const output = path.join(artifacts, `portable-cold-gateway-resume-${env.HERMES_TEST_PHASE}-${timestamp}.json`);
const tempOutput = `${output}.${process.pid}.tmp`;
await writeFile(tempOutput, `${JSON.stringify(result, null, 2)}\n`, { flag: "wx" });
await rename(tempOutput, output);
console.log(JSON.stringify({ ...result, artifact: path.relative(repo, output).replaceAll("\\", "/") }));
if (result.outcome !== "pass") process.exitCode = 1;
