import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
import { execFileSync } from "node:child_process";
import { mkdir, readFile, realpath, rename, writeFile } from "node:fs/promises";
import { basename, dirname, join, relative, resolve, sep } from "node:path";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import { HermesPage } from "../hermes-page.mjs";

const repo = fileURLToPath(new URL("../../../../", import.meta.url));
const required = ["HERMES_TEST_PROFILE", "HERMES_TEST_PROJECT", "HERMES_TEST_EXE", "HERMES_TEST_SCRIPTS"];
for (const name of required) assert.ok(process.env[name], `${name} must be set to the prepared test environment.`);
assert.equal(process.platform, "win32", "Live Gateway acceptance requires Windows.");
const profile = await realpath(resolve(process.env.HERMES_TEST_PROFILE));
const project = await realpath(resolve(process.env.HERMES_TEST_PROJECT));
const executable = await realpath(resolve(process.env.HERMES_TEST_EXE));
const scripts = await realpath(resolve(process.env.HERMES_TEST_SCRIPTS));
const temp = await realpath(tmpdir());
const profileRelative = relative(temp, profile);
assert.ok(profileRelative && profileRelative !== ".." && !profileRelative.startsWith(`..${sep}`), "Gateway profile must be inside system TEMP.");
const testRoot = dirname(profile);
assert.match(basename(testRoot), /^HermesNative-Delivery-Test-[0-9-]+$/i, "Profile must use the isolated Hermes delivery-test folder.");
assert.equal(basename(profile).toLowerCase(), "gateway-profile");
assert.equal(project.toLowerCase(), join(testRoot, "project").toLowerCase(), "Project fixture must be the sibling test project.");
const scriptsRelative = relative(temp, scripts);
assert.ok(scriptsRelative && !scriptsRelative.startsWith(`..${sep}`) && basename(dirname(scripts)).toLowerCase() === "hermes-native-pinned-test-venv", "Hermes CLI must use the pinned temp venv.");

const gatewayState = JSON.parse(await readFile(join(profile, "gateway_state.json"), "utf8"));
assert.equal(gatewayState.gateway_state, "running", "The exact isolated profile Gateway must already be running.");
assert.equal(gatewayState.active_agents, 0, "Do not attach while an agent is already running.");
assert.equal(await realpath(gatewayState.hermes_home), profile, "Gateway process state belongs to a different Hermes home.");
const sourceCommit = execFileSync("git", ["-C", repo, "rev-parse", "HEAD"], { encoding: "utf8" }).trim();
const cargo = await readFile(join(repo, "apps", "hermes-native", "Cargo.toml"), "utf8");
const dockPins = [...new Set([...cargo.matchAll(/doofusdock-[\w-]+\s*=\s*\{[^}]*rev\s*=\s*"([0-9a-f]{40})"/g)].map((match) => match[1]))];
assert.equal(dockPins.length, 1, "Native app must have one consistent DoofusDock source pin.");

const receipt = {
  schema_version: 1,
  kind: "hermes_native_two_client_session_ownership",
  run_id: randomUUID(),
  captured_at_utc: new Date().toISOString(),
  status: "running",
  source_commit: sourceCommit,
  hermes_source: "8783054ef6cbafd86f10892241436862c1171a66",
  doofusdock_source: dockPins[0],
  test_profile_name: basename(testRoot),
  gateway_pid: gatewayState.pid,
  gateway_session_count_before: null,
  gateway_session_count_after: null,
  clients: {},
  connection_startup: {},
  failed_readback: null,
  row_count_per_client: {},
  unique_row_count_per_client: {},
  switch_sequence: [],
  no_prompt_submitted: true,
  pending_work_clear: false,
  limitations: ["Two headless UI clients share one disposable profile. This does not test model generation, multiple Gateway profiles, physical display, or pending approval/clarification recovery."],
};
const sleep = (ms) => new Promise((resolveSleep) => setTimeout(resolveSleep, ms));
const pages = [];
const launchClient = async () => {
  const page = await HermesPage.launch({
    command: executable,
    args: ["--stdio-live-gateway"],
    cwd: project,
    env: { ...process.env, HERMES_HOME: profile, PATH: `${scripts};${process.env.PATH ?? ""}` },
    readyTimeoutMs: 60_000,
    requestTimeoutMs: 15_000,
  });
  pages.push(page);
  return page;
};
const connect = async (page, label) => {
  let state = await page.state();
  receipt.connection_startup[label] = {
    gateway_state_before_settings: state.gateway?.state ?? null,
    active_session_before_settings: state.chat?.active_runtime_session_id ?? null,
    route_before_settings: typeof state.route === "string" ? state.route : state.route?.path ?? null,
  };
  await page.getByRole("Button", { name: "Settings" }).click();
  await sleep(2_500);
  state = await page.state();
  const routeAfterSettings = typeof state.route === "string" ? state.route : state.route?.path;
  if (routeAfterSettings === "/settings") {
    await page.getByRole("Button", { name: "Close" }).click();
    await sleep(300);
  }
  const deadline = Date.now() + 60_000;
  do {
    state = await page.state();
    if (state.gateway?.state === "connected") break;
    await sleep(500);
  } while (Date.now() < deadline);
  assert.equal(state.gateway?.state, "connected", `Gateway connection failed: ${state.gateway?.state ?? "missing"}`);
  receipt.connection_startup[label].gateway_state_after_settings = state.gateway.state;
  receipt.connection_startup[label].route_after_settings = typeof state.route === "string" ? state.route : state.route?.path ?? null;
  return state;
};
const visibleRows = async (page, label) => {
  const tree = await page.request("ui.tree");
  const nodes = [];
  const walk = (node) => {
    if (!node || typeof node !== "object") return;
    if (Array.isArray(node)) { node.forEach(walk); return; }
    nodes.push(node);
    walk(node.children);
  };
  walk(tree);
  const raw = nodes
    .filter((node) => node.test_id?.startsWith("session.row.") && node.visible && node.enabled)
    .map((node) => node.test_id.slice("session.row.".length));
  const ids = [...new Set(raw)];
  assert.ok(ids.length >= 2, `${label}: expected at least two visible sessions, got ${ids.length}.`);
  assert.equal(raw.length, ids.length, `${label}: duplicate visible session row IDs.`);
  receipt.row_count_per_client[label] = raw.length;
  receipt.unique_row_count_per_client[label] = ids.length;
  return ids;
};
const readSession = async (page, id, label) => {
  receipt.current_test_step = `${label}->${id}`;
  await page.getByTestId(`session.row.${id}`).click();
  const deadline = Date.now() + 15_000;
  let current;
  do {
    current = await page.state();
    const chat = current.chat ?? {};
    if (chat.active_runtime_session_id === id && chat.transcript_page_loading !== true) break;
    await sleep(200);
  } while (Date.now() < deadline);
  const chat = current?.chat ?? {};
  if (chat.active_runtime_session_id !== id) {
    receipt.failed_readback = {
      client: label,
      requested_session_id: id,
      actual_session_id: chat.active_runtime_session_id ?? null,
      transcript_page_loading: chat.transcript_page_loading ?? null,
      transcript_page_error: chat.transcript_page_error ?? null,
      route: typeof current?.route === "string" ? current.route : current?.route?.path ?? null,
      gateway_state: current?.gateway?.state ?? null,
    };
  }
  assert.equal(chat.active_runtime_session_id, id, `Active runtime session crossed owner boundary for ${id}.`);
  assert.ok(!chat.transcript_page_error, `Transcript load failed for ${id}: ${chat.transcript_page_error}`);
  assert.equal(await realpath(chat.active_profile), profile, `Session resolved to another profile for ${id}.`);
  const route = typeof current.route === "string" ? current.route : current.route?.path;
  assert.ok(route === `/${id}` || route === id, `Route does not match session ${id}: ${route ?? "missing"}`);
  return {
    session_id: id,
    runtime_session_id: chat.active_runtime_session_id,
    route,
    transcript_message_count: chat.transcript_total_message_count,
    submission_pending: chat.submission_pending,
    submission_uncertain: chat.submission_uncertain,
    approval_pending_count: chat.approval_pending_count,
    clarify_pending_count: chat.clarify_pending_count,
  };
};
const assertClientOwner = async (page, expected, label) => {
  const state = await page.state();
  assert.equal(state.chat?.active_runtime_session_id, expected.session_id, `${label}: other client changed active session ownership.`);
  assert.equal(typeof state.route === "string" ? state.route : state.route?.path, expected.route, `${label}: route changed unexpectedly.`);
  assert.equal(await realpath(state.chat?.active_profile), profile, `${label}: profile ownership changed.`);
  assert.equal(state.gateway?.state, "connected", `${label}: Gateway disconnected.`);
  return state;
};

let errorText;
try {
  const firstClient = await launchClient();
  const firstState = await connect(firstClient, "client_a");
  const secondClient = await launchClient();
  const secondState = await connect(secondClient, "client_b");
  receipt.gateway_session_count_before = firstState.gateway.session_count;
  assert.equal(secondState.gateway.session_count, receipt.gateway_session_count_before, "Clients observed different Gateway session counts.");
  const firstRows = await visibleRows(firstClient, "client_a");
  const secondRows = await visibleRows(secondClient, "client_b");
  const sharedRows = firstRows.filter((id) => secondRows.includes(id));
  assert.ok(sharedRows.length >= 2, "Clients do not share at least two session rows.");

  const loaded = [];
  for (const id of sharedRows) {
    const candidate = await readSession(firstClient, id, "client_a_candidate");
    if (Number.isSafeInteger(candidate.transcript_message_count) && candidate.transcript_message_count >= 2) loaded.push(candidate);
    if (loaded.length === 2) break;
  }
  assert.ok(loaded.length === 2, `Expected two sessions with transcripts; found ${loaded.length}.`);
  const [sessionA, sessionB] = loaded;
  assert.notEqual(sessionA.session_id, sessionB.session_id, "Two clients must hold different sessions for this check.");
  const clientAOwner = await readSession(firstClient, sessionA.session_id, "client_a");
  const clientBOwner = await readSession(secondClient, sessionB.session_id, "client_b");
  receipt.switch_sequence.push("client_a->session_a", "client_b->session_b");

  await assertClientOwner(firstClient, clientAOwner, "client_a_after_client_b_select");
  await assertClientOwner(secondClient, clientBOwner, "client_b_after_client_a_select");
  const clientBToA = await readSession(secondClient, sessionA.session_id, "client_b");
  receipt.switch_sequence.push("client_b->session_a");
  await assertClientOwner(firstClient, clientAOwner, "client_a_after_client_b_switch");
  const clientBBackToB = await readSession(secondClient, sessionB.session_id, "client_b");
  receipt.switch_sequence.push("client_b->session_b_again");
  await assertClientOwner(firstClient, clientAOwner, "client_a_after_client_b_return");

  assert.equal(clientBToA.transcript_message_count, sessionA.transcript_message_count, "Client B did not restore session A consistently.");
  assert.equal(clientBBackToB.transcript_message_count, sessionB.transcript_message_count, "Client B did not restore session B consistently.");
  const records = [clientAOwner, clientBOwner, clientBToA, clientBBackToB];
  receipt.pending_work_clear = records.every((item) => item.submission_pending === false
    && item.submission_uncertain === false
    && item.approval_pending_count === 0
    && item.clarify_pending_count === 0);
  assert.equal(receipt.pending_work_clear, true, "Client switching left pending or uncertain agent work.");
  receipt.clients = {
    client_a: { active_session_id: clientAOwner.session_id, transcript_message_count: clientAOwner.transcript_message_count, profile_owner_matches: true },
    client_b: { active_session_id: clientBBackToB.session_id, transcript_message_count: clientBBackToB.transcript_message_count, profile_owner_matches: true },
  };
  const finalA = await assertClientOwner(firstClient, clientAOwner, "client_a_final");
  const finalB = await assertClientOwner(secondClient, clientBBackToB, "client_b_final");
  receipt.gateway_session_count_after = finalA.gateway?.session_count ?? null;
  assert.equal(finalB.gateway?.session_count, receipt.gateway_session_count_before, "Second client observed a changed Gateway session count.");
  assert.equal(receipt.gateway_session_count_after, receipt.gateway_session_count_before, "Two-client switching changed Gateway session count.");
  receipt.status = "passed";
} catch (error) {
  receipt.status = "failed";
  errorText = error instanceof Error ? `${error.name}: ${error.message}` : String(error);
  receipt.error = errorText;
} finally {
  const results = await Promise.allSettled(pages.map((page) => page.close()));
  const closeErrors = results.filter((item) => item.status === "rejected").map((item) => item.reason instanceof Error ? item.reason.message : String(item.reason));
  if (closeErrors.length) {
    receipt.status = "failed";
    receipt.error = [receipt.error, `close: ${closeErrors.join("; ")}`].filter(Boolean).join("; ");
    errorText = receipt.error;
  }
}

const artifacts = join(repo, "apps", "hermes-native", "artifacts", "agent-ui");
await mkdir(artifacts, { recursive: true });
const stamp = receipt.captured_at_utc.replace(/[:.]/g, "-");
const finalPath = join(artifacts, `parallel-session-clients-${stamp}.json`);
const stagedPath = `${finalPath}.tmp-${process.pid}`;
await writeFile(stagedPath, `${JSON.stringify(receipt, null, 2)}\n`, { flag: "wx" });
JSON.parse(await readFile(stagedPath, "utf8"));
await rename(stagedPath, finalPath);
process.stdout.write(`${JSON.stringify({ status: receipt.status, receipt: relative(repo, finalPath).replaceAll("\\", "/"), rows: receipt.unique_row_count_per_client, clients: Object.keys(receipt.clients).length, switches: receipt.switch_sequence.length, no_prompt_submitted: receipt.no_prompt_submitted, pending_work_clear: receipt.pending_work_clear })}\n`);
if (errorText) throw new Error(`Parallel session client acceptance failed; see ${relative(repo, finalPath)}: ${errorText}`);
