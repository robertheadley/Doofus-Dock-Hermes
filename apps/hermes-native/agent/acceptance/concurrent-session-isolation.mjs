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
  kind: "hermes_native_live_concurrent_session_isolation",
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
  row_count: 0,
  unique_row_count: 0,
  opened_sessions: [],
  switch_sequence: [],
  no_prompt_submitted: true,
  pending_work_clear: false,
  screenshot: null,
  limitations: ["One disposable Gateway profile and one Hermes Native client; no parallel model generation, multi-profile overlap, physical display, or prompt-content comparison was performed."],
};
const sleep = (ms) => new Promise((resolveSleep) => setTimeout(resolveSleep, ms));
const page = await HermesPage.launch({
  command: executable,
  args: ["--stdio-live-gateway"],
  cwd: project,
  env: { ...process.env, HERMES_HOME: profile, PATH: `${scripts};${process.env.PATH ?? ""}` },
  readyTimeoutMs: 60_000,
  requestTimeoutMs: 15_000,
});
let errorText;
try {
  let state = await page.state();
  if (state.gateway?.state !== "connected") {
    await page.getByRole("Button", { name: "Settings" }).click();
    await sleep(2_500);
    await page.getByRole("Button", { name: "Close" }).click();
    const deadline = Date.now() + 60_000;
    do {
      state = await page.state();
      if (state.gateway?.state === "connected") break;
      await sleep(500);
    } while (Date.now() < deadline);
  }
  assert.equal(state.gateway?.state, "connected", `Gateway connection failed: ${state.gateway?.state ?? "missing"}`);

  receipt.gateway_session_count_before = state.gateway.session_count;
  const rawTree = await page.request("ui.tree");
  const nodes = [];
  const walk = (node) => {
    if (!node || typeof node !== "object") return;
    if (Array.isArray(node)) { node.forEach(walk); return; }
    nodes.push(node);
    walk(node.children);
  };
  walk(rawTree);
  const visibleRowIds = nodes
    .filter((node) => node.test_id?.startsWith("session.row.") && node.visible && node.enabled)
    .map((node) => node.test_id.slice("session.row.".length));
  const rows = [...new Set(visibleRowIds)];
  assert.ok(rows.length >= 2, `Expected at least two live session rows, found ${rows.length}.`);
  assert.equal(rows.length, visibleRowIds.length, "Visible session row identities are not unique.");
  receipt.visible_row_node_count = visibleRowIds.length;
  receipt.row_count = rows.length;
  receipt.unique_row_count = rows.length;

  const readSession = async (id) => {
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
    assert.equal(chat.active_runtime_session_id, id, `Active runtime session crossed owner boundary for ${id}.`);
    assert.ok(!chat.transcript_page_error, `Transcript load failed for ${id}: ${chat.transcript_page_error}`);
    assert.equal(await realpath(chat.active_profile), profile, `Active transcript resolved to another Hermes profile for ${id}.`);
    const count = chat.transcript_total_message_count;
    assert.ok(Number.isSafeInteger(count) && count > 0, `Session ${id} did not restore transcript messages.`);
    const route = typeof current.route === "string" ? current.route : current.route?.path;
    assert.ok(route === `/${id}` || route === id, `Route does not match the selected session ${id}: ${route ?? "missing"}`);
    return {
      session_id: id,
      route,
      runtime_session_id: chat.active_runtime_session_id,
      profile_owner_matches: true,
      transcript_message_count: count,
      submission_pending: chat.submission_pending,
      submission_uncertain: chat.submission_uncertain,
      approval_pending_count: chat.approval_pending_count,
      clarify_pending_count: chat.clarify_pending_count,
    };
  };

  const loaded = [];
  for (const id of rows) {
    const record = await readSession(id);
    if (record.transcript_message_count >= 2) loaded.push(record);
    if (loaded.length >= 2) break;
  }
  assert.ok(loaded.length >= 2, `Only ${loaded.length} sessions with two or more transcript messages were available.`);
  const [first, second] = loaded;
  assert.notEqual(first.session_id, second.session_id);
  assert.equal(first.profile_owner_matches && second.profile_owner_matches, true);
  const secondReturn = await readSession(second.session_id);
  const firstReturn = await readSession(first.session_id);
  assert.equal(secondReturn.transcript_message_count, second.transcript_message_count, "Second session transcript changed while switching back.");
  assert.equal(firstReturn.transcript_message_count, first.transcript_message_count, "First session transcript changed while switching back.");
  const records = [first, second, secondReturn, firstReturn];
  const pendingClear = records.every((item) => item.submission_pending === false
    && item.submission_uncertain === false
    && item.approval_pending_count === 0
    && item.clarify_pending_count === 0);
  assert.equal(pendingClear, true, "Switching sessions left pending or uncertain agent work.");
  receipt.opened_sessions = [first, second];
  receipt.switch_sequence = [first.session_id, second.session_id, first.session_id];
  receipt.pending_work_clear = pendingClear;
  const finalState = await page.state();
  receipt.gateway_session_count_after = finalState.gateway?.session_count ?? null;
  assert.equal(receipt.gateway_session_count_after, receipt.gateway_session_count_before, "Read-only session switching changed the Gateway session count.");
  receipt.status = "passed";
} catch (error) {
  receipt.status = "failed";
  errorText = error instanceof Error ? `${error.name}: ${error.message}` : String(error);
  receipt.error = errorText;
} finally {
  try { await page.close(); } catch (error) {
    receipt.status = "failed";
    const closeError = error instanceof Error ? error.message : String(error);
    receipt.error = [receipt.error, `close: ${closeError}`].filter(Boolean).join("; ");
    errorText = receipt.error;
  }
}

const artifacts = join(repo, "apps", "hermes-native", "artifacts", "agent-ui");
await mkdir(artifacts, { recursive: true });
const stamp = receipt.captured_at_utc.replace(/[:.]/g, "-");
const finalPath = join(artifacts, `concurrent-session-isolation-${stamp}.json`);
const stagedPath = `${finalPath}.tmp-${process.pid}`;
await writeFile(stagedPath, `${JSON.stringify(receipt, null, 2)}\n`, { flag: "wx" });
JSON.parse(await readFile(stagedPath, "utf8"));
await rename(stagedPath, finalPath);
process.stdout.write(`${JSON.stringify({ status: receipt.status, receipt: relative(repo, finalPath).replaceAll("\\", "/"), row_count: receipt.row_count, opened_sessions: receipt.opened_sessions.length, switch_count: receipt.switch_sequence.length, no_prompt_submitted: receipt.no_prompt_submitted, pending_work_clear: receipt.pending_work_clear })}\n`);
if (errorText) throw new Error(`Concurrent session acceptance failed; see ${relative(repo, finalPath)}: ${errorText}`);
