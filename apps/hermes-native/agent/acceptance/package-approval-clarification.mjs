import assert from "node:assert/strict";
import { execFileSync, spawn, spawnSync } from "node:child_process";
import { createInterface } from "node:readline";
import { createHash, randomUUID } from "node:crypto";
import { mkdir, readFile, realpath, rename, rm, writeFile } from "node:fs/promises";
import path from "node:path";
import { tmpdir } from "node:os";
import { fileURLToPath, pathToFileURL } from "node:url";

const repo = fileURLToPath(new URL("../../../../", import.meta.url));
const packageValue = process.env.HERMES_PACKAGE_DIR;
const scriptsValue = process.env.HERMES_TEST_SCRIPTS;
assert.ok(packageValue, "Set HERMES_PACKAGE_DIR to a freshly built temp-only Hermes Native package.");
assert.ok(scriptsValue, "Set HERMES_TEST_SCRIPTS to the pinned Hermes test-venv Scripts directory.");
assert.equal(process.platform, "win32", "Packaged native UI acceptance requires Windows.");
const recoveryMode = process.env.HERMES_TEST_PROMPT_RECOVERY === "1";

const packageDirectory = await realpath(path.resolve(packageValue));
const scripts = await realpath(path.resolve(scriptsValue));
const tempRoot = await realpath(process.env.TEMP || process.env.TMP || tmpdir());
const packageRelative = path.relative(tempRoot, packageDirectory);
assert.ok(packageRelative && packageRelative !== ".." && !packageRelative.startsWith(`..${path.sep}`) && !path.isAbsolute(packageRelative), "Package must be inside TEMP.");
assert.match(path.basename(packageDirectory), /^HermesNative-Package-Acceptance-[A-Za-z0-9-]+$/, "Package folder must use the dedicated acceptance prefix.");
assert.equal(scripts.toLowerCase(), path.join(tempRoot, "hermes-native-pinned-test-venv", "Scripts").toLowerCase(), "Only the pinned Hermes test CLI environment is allowed.");

const packageManifest = JSON.parse(await readFile(path.join(packageDirectory, "PACKAGE.json"), "utf8"));
const sourceCommit = execFileSync("git", ["-C", repo, "rev-parse", "HEAD"], { encoding: "utf8" }).trim();
const sourceManifest = await readFile(path.join(repo, "apps", "hermes-native", "Cargo.toml"), "utf8");
const dockPins = [...new Set([...sourceManifest.matchAll(/doofusdock-[\w-]+\s*=\s*\{[^}]*rev\s*=\s*"([0-9a-f]{40})"/g)].map((match) => match[1]))];
assert.equal(dockPins.length, 1, `Expected one DoofusDock source pin, found ${dockPins.length}.`);
assert.equal(packageManifest.source_commit, sourceCommit, "Package must be built from the checked out source commit.");
assert.equal(packageManifest.hermes_source, "8783054ef6cbafd86f10892241436862c1171a66", "Package Hermes source differs from the pinned task snapshot.");
assert.equal(packageManifest.doofusdock_source, dockPins[0], "Package DoofusDock source differs from this checkout.");
assert.equal(packageManifest.excludes_user_profiles_and_credentials, true, "Package must exclude profiles and credentials.");
assert.ok(Array.isArray(packageManifest.files) && packageManifest.files.length > 0, "Package file manifest is empty.");

const packageFiles = [];
for (const item of packageManifest.files) {
  assert.equal(typeof item.path, "string");
  assert.ok(!path.isAbsolute(item.path) && !item.path.split(/[\\/]/).includes(".."), `Unsafe package path: ${item.path}`);
  const target = path.resolve(packageDirectory, item.path);
  assert.ok(target.startsWith(`${packageDirectory}${path.sep}`), `Package path escaped: ${item.path}`);
  const bytes = await readFile(target);
  const sha256 = createHash("sha256").update(bytes).digest("hex");
  assert.equal(bytes.byteLength, item.length, `Length mismatch for ${item.path}`);
  assert.equal(sha256, item.sha256, `SHA-256 mismatch for ${item.path}`);
  packageFiles.push({ path: item.path, bytes: bytes.byteLength, sha256 });
}

const safeBaseEnv = Object.fromEntries(Object.entries(process.env)
  .filter(([name]) => !/(?:API[_-]?KEY|TOKEN|SECRET|CREDENTIAL)/i.test(name)));

const { HermesPage } = await import(pathToFileURL(path.join(packageDirectory, "agent", "hermes-page.mjs")).href);
const python = path.join(scripts, "python.exe");
const mockGateway = path.join(repo, "apps", "hermes-native", "agent", "acceptance", "mock-approval-gateway.py");
assert.equal((await realpath(python)).toLowerCase(), path.join(scripts, "python.exe").toLowerCase(), "Python must come from the pinned test venv.");
const dependency = spawnSync(python, ["-c", "import websockets"], { encoding: "utf8", windowsHide: true });
assert.equal(dependency.status, 0, "The pinned test venv must provide the WebSocket fixture dependency.");

const runRoot = await import("node:fs/promises").then(({ mkdtemp }) => mkdtemp(path.join(tempRoot, "HermesNative-Approval-Acceptance-")));
const profile = path.join(runRoot, "gateway-profile");
const shimDirectory = path.join(runRoot, "fixture-bin");
const recordPath = path.join(runRoot, "mock-gateway-record.json");
const approvalGatePath = path.join(runRoot, "approval-gate.ready");
const disconnectTargetPath = path.join(runRoot, "disconnect-target.txt");
await mkdir(profile, { recursive: false });
await mkdir(shimDirectory, { recursive: false });

let serverProcess;
let page;
let receipt;
let failure;
let currentStage = "package verification";
let finalGatewayRecord = null;
let lastGatewayState = null;
let mockGatewayStderr = "";
let attachShimInvoked = false;
let attachModes = [];
let lastUiControls = [];
let lastAppSnapshot = null;

async function waitFor(predicate, { timeoutMs = 10_000, intervalMs = 50, message = "Acceptance condition timed out" } = {}) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    const value = await predicate();
    if (value) return value;
    await new Promise((resolve) => setTimeout(resolve, intervalMs));
  }
  throw new Error(message);
}

function flattenTree(root) {
  const nodes = [];
  const visit = (node) => {
    if (!node) return;
    nodes.push(node);
    for (const child of node.children ?? []) visit(child);
  };
  visit(root);
  return nodes;
}

async function clickNamedControl(name, { includes = false } = {}) {
  const matching = await waitFor(async () => {
    const nodes = flattenTree(await page.tree());
    return nodes.find((node) => typeof node.name === "string"
      && (includes ? node.name.includes(name) : node.name === name)
      && node.visible === true
      && node.enabled === true);
  }, { message: `Accessible control not found: ${name}` });
  await page.getByRole(matching.role, { name: matching.name }).click();
  return { role: matching.role, name: matching.name };
}

async function readRecord() {
  try {
    return JSON.parse(await readFile(recordPath, "utf8"));
  } catch {
    return null;
  }
}

async function requestDisconnect(target) {
  const temporary = `${disconnectTargetPath}.${randomUUID()}.tmp`;
  await writeFile(temporary, `${target}\n`, { flag: "wx" });
  await import("node:fs/promises").then(({ rm }) => rm(disconnectTargetPath, { force: true }));
  await rename(temporary, disconnectTargetPath);
}

async function waitForReplay(connectionCount, requestId) {
  await waitFor(async () => {
    const record = await readRecord();
    return record?.connection_count >= connectionCount
      && record?.replayed_open_request_ids?.includes(requestId);
  }, { timeoutMs: 20_000, message: `Gateway did not replay open request ${requestId} on reconnect` });
  return waitFor(async () => {
    lastAppSnapshot = await page.state();
    return lastAppSnapshot.gateway?.state === "connected" ? lastAppSnapshot : null;
  }, { timeoutMs: 20_000, message: "Packaged UI did not reconnect to the fixture Gateway" });
}

function safeErrorMessage(error) {
  return String(error?.message ?? "unknown failure")
    .replace(/\bBearer\s+\S+/gi, "Bearer [redacted]")
    .replace(/\b(?:sk-or-v1|sk-[A-Za-z0-9_-]{8,})[A-Za-z0-9_-]*/g, "[redacted]")
    .replace(/((?:api[_-]?key|token|secret|credential)\s*[:=]\s*)[^\s,;]+/gi, "$1[redacted]")
    .slice(0, 512);
}

async function writeFinalReceipt(status, result, error = null, stage = null) {
  const artifacts = path.join(repo, "apps", "hermes-native", "artifacts", "agent-ui");
  await mkdir(artifacts, { recursive: true });
  const capturedAt = new Date().toISOString().replaceAll(":", "-");
  const destination = path.join(artifacts, `package-approval-clarification-${capturedAt}.json`);
  const temporary = `${destination}.${randomUUID()}.tmp`;
  receipt = {
    schema_version: 1,
    kind: "hermes_native_package_approval_clarification",
    run_id: randomUUID(),
    captured_at_utc: new Date().toISOString(),
    status,
    source_commit: sourceCommit,
    hermes_source: packageManifest.hermes_source,
    doofusdock_source: packageManifest.doofusdock_source,
    package_directory_name: path.basename(packageDirectory),
    package_files: packageFiles,
    gateway_fixture: "loopback_mock_websocket",
    provider_calls: false,
    installed_profile_used: false,
    checks: result,
    failure_context: status === "failed" ? {
      attach_shim_invoked: attachShimInvoked,
      attach_modes: attachModes,
      gateway_state: lastGatewayState,
      app_snapshot: lastAppSnapshot,
      ui_controls: lastUiControls,
      mock_gateway: finalGatewayRecord,
      mock_gateway_stderr: mockGatewayStderr || null,
      automation_stderr: page?.stderr ? safeErrorMessage({ message: page.stderr }) : null,
    } : null,
    error_class: error ? error.name : null,
    failure_stage: stage,
    failure_message: error ? safeErrorMessage(error) : null,
    limitations: ["Packaged headless acceptance with a local mock Gateway; this does not verify an authenticated Hermes Gateway or provider-backed model turn."],
  };
  const bytes = `${JSON.stringify(receipt, null, 2)}\n`;
  await writeFile(temporary, bytes, { flag: "wx" });
  JSON.parse(await readFile(temporary, "utf8"));
  await rename(temporary, destination);
  return path.relative(repo, destination).replaceAll("\\", "/");
}

try {
  currentStage = "compile temporary Hermes CLI shim";
  const rustSource = path.join(runRoot, "hermes-fixture-shim.rs");
  const shim = path.join(shimDirectory, "hermes.exe");
  const source = String.raw`
use std::env;
use std::io::Write;
use std::process;
fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mode = if args.len() == 5
        && args[0] == "gateway"
        && args[1] == "attach"
        && args[2] == "--json"
        && args[3] == "--timeout"
        && args[4] == "60"
    {
        "discover"
    } else if args.len() == 6
        && args[0] == "gateway"
        && args[1] == "attach"
        && args[2] == "--json"
        && matches!(args[3].as_str(), "--start" | "--recover")
        && args[4] == "--timeout"
        && args[5] == "60"
    {
        &args[3][2..]
    } else {
        eprintln!("fixture invocation rejected");
        process::exit(64);
    };
    if let Ok(marker) = env::var("HERMES_MOCK_ATTACH_MARKER") {
        if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(marker) {
            let _ = writeln!(file, "{mode}");
        }
    }
    let receipt = env::var("HERMES_MOCK_ATTACH_RECEIPT").unwrap_or_default();
    if receipt.is_empty() {
        eprintln!("fixture receipt missing");
        process::exit(65);
    }
    println!("{receipt}");
}
`;
  await writeFile(rustSource, source, { flag: "wx" });
  const compileShim = spawnSync("rustc", ["--edition=2021", rustSource, "-o", shim], { encoding: "utf8", windowsHide: true });
  assert.equal(compileShim.status, 0, "Temporary hermes.exe attach shim failed to compile.");

  currentStage = "start loopback mock Gateway";
  const serverEnv = {
    ...safeBaseEnv,
    HERMES_MOCK_PROFILE_ID: "approval-fixture-profile",
    HERMES_MOCK_RECORD_PATH: recordPath,
    HERMES_MOCK_APPROVAL_GATE_PATH: approvalGatePath,
    HERMES_MOCK_ENABLE_RECOVERY: recoveryMode ? "1" : "0",
    HERMES_MOCK_DISCONNECT_TARGET_PATH: disconnectTargetPath,
  };
  serverProcess = spawn(python, [mockGateway], { cwd: repo, env: serverEnv, stdio: ["ignore", "pipe", "pipe"], windowsHide: true });
  let serverStderr = "";
  serverProcess.stderr.setEncoding("utf8");
  serverProcess.stderr.on("data", (chunk) => {
    serverStderr = (serverStderr + chunk).slice(-2048);
    mockGatewayStderr = safeErrorMessage({ message: serverStderr });
  });
  const serverLines = createInterface({ input: serverProcess.stdout });
  const port = await new Promise((resolve, reject) => {
    const timeout = setTimeout(() => reject(new Error("Mock Gateway did not become ready")), 15_000);
    serverLines.once("line", (line) => {
      clearTimeout(timeout);
      const match = /^READY ([0-9]+)$/.exec(line);
      if (!match) reject(new Error("Mock Gateway emitted an invalid readiness receipt"));
      else resolve(Number(match[1]));
    });
    serverProcess.once("exit", () => {
      clearTimeout(timeout);
      reject(new Error(`Mock Gateway exited before readiness (${serverStderr ? "stderr suppressed" : "no stderr"})`));
    });
  });
  assert.ok(Number.isInteger(port) && port > 0 && port <= 65535, "Mock Gateway port is invalid.");

  const apiOrigin = `http://127.0.0.1:${port}`;
  const ticket = "hermes-native-approval-fixture-ticket";
  const attachReceipt = {
    state: "ready",
    reason_code: null,
    detail: null,
    endpoint: {
      profile_id: "approval-fixture-profile",
      instance_id: "approval-fixture-instance",
      authority_epoch: 1,
      runtime_protocol: 1,
      api_origin: apiOrigin,
      capabilities: ["session-authority-v1"],
      control_home: profile,
      code_sha: null,
      supervisor: "external",
    },
    client_code_sha: null,
    start_context: { windows_service_session: false },
    url: `ws://127.0.0.1:${port}/api/ws`,
    protocol: "hermes-gateway-v1",
    protocols: ["hermes-gateway-v1", `hermes-gateway-ticket.${ticket}`],
    ticket,
  };
  const env = {
    ...safeBaseEnv,
    HERMES_HOME: profile,
    HERMES_MOCK_ATTACH_MARKER: path.join(runRoot, "attach-shim-invoked.txt"),
    HERMES_MOCK_ATTACH_RECEIPT: JSON.stringify(attachReceipt),
    HERMES_NATIVE_TEST_RECONNECT_TRACE: "1",
    PATH: `${shimDirectory};${path.join(process.env.SystemRoot ?? "C:\\Windows", "System32")}`,
  };

  currentStage = "launch packaged helper and attach";
  const helper = path.join(packageDirectory, "hermes-automation.exe");
  page = await HermesPage.launch({
    command: helper,
    args: ["--stdio-live-gateway"],
    cwd: packageDirectory,
    env,
    readyTimeoutMs: 60_000,
    requestTimeoutMs: 15_000,
  });
  assert.equal(page.protocol, "hermes-native-agent-ui/1", "Package automation protocol mismatch.");

  currentStage = "verify Gateway connection and locate synthetic session";
  const connected = await waitFor(async () => {
    const state = await page.state();
    lastGatewayState = state.gateway ?? null;
    return state.gateway?.state === "connected" ? state : null;
  }, { timeoutMs: 20_000, message: `Packaged app did not attach to the local fixture Gateway (${JSON.stringify(lastGatewayState)})` });
  assert.equal(connected.gateway.state, "connected", "Package must remain attached to the mock profile.");

  const sessionControl = await waitFor(async () => {
    lastAppSnapshot = await page.state();
    const nodes = flattenTree(await page.tree());
    return nodes.find((node) => typeof node.name === "string"
      && node.name.includes("Approval Fixture")
      && node.name.includes("stored-session")
      && node.visible === true
      && node.enabled === true);
  }, { timeoutMs: 10_000, message: "Packaged app did not expose the fixture session row" });
  currentStage = "open synthetic session";
  await page.getByRole(sessionControl.role, { name: sessionControl.name }).click();

  await waitFor(async () => (await readRecord())?.session_resumed === true, {
    timeoutMs: 10_000,
    message: "Fixture session did not resume",
  });
  const activeSession = await waitFor(async () => {
    const state = await page.state();
    lastAppSnapshot = state;
    return state.chat?.active_runtime_session_id === "runtime-session" ? state : null;
  }, { timeoutMs: 10_000, message: "The resumed runtime session did not become the active conversation owner" });
  await writeFile(`${approvalGatePath}.tmp`, "active-session-ready\n", { flag: "wx" });
  await rename(`${approvalGatePath}.tmp`, approvalGatePath);
  lastGatewayState = activeSession.gateway ?? lastGatewayState;
  currentStage = "answer approval through the package UI";
  await waitFor(async () => {
    lastAppSnapshot = await page.state();
    return lastAppSnapshot.chat?.approval_pending_count === 1;
  }, { timeoutMs: 15_000, message: "The resumed session did not expose its approval prompt" });
  if (recoveryMode) {
    const beforeDrop = await readRecord();
    assert.equal(beforeDrop.approval_choice, null, "Approval must remain unanswered before disconnect recovery.");
    currentStage = "recover the pending approval request after Gateway disconnect";
    await requestDisconnect(1);
    await waitForReplay(2, "approval-fixture-wire");
    lastAppSnapshot = await page.state();
    assert.equal(lastAppSnapshot.chat?.approval_pending_count, 1, "Replayed approval prompt did not return to the package UI.");
    assert.equal((await readRecord()).approval_choice, null, "Replayed approval must wait for a fresh user choice.");
  }
  await clickNamedControl("Allow once approval approval-fixture");
  await waitFor(async () => (await readRecord())?.approval_choice === "once", {
    timeoutMs: 10_000,
    message: "Approval choice did not reach the fixture Gateway",
  });

  currentStage = "answer clarification through the package UI";
  await waitFor(async () => {
    lastAppSnapshot = await page.state();
    return lastAppSnapshot.chat?.clarify_pending_count === 1;
  }, { timeoutMs: 15_000, message: "The approval result did not expose its clarification prompt" });
  await clickNamedControl("Clarify choice Desktop for target-interface");
  if (recoveryMode) {
    currentStage = "recover the staged clarification after Gateway disconnect";
    await requestDisconnect(2);
    await waitForReplay(3, "clarify-fixture-wire");
    lastAppSnapshot = await page.state();
    assert.equal(lastAppSnapshot.chat?.clarify_pending_count, 1, "Replayed clarification prompt did not return to the package UI.");
    const confirmControl = flattenTree(await page.tree()).find((node) =>
      node.name === "Confirm and continue clarify answers clarify-fixture-wire" && node.visible && node.enabled);
    assert.ok(confirmControl, "The staged clarification answer must remain confirmable after reconnect.");
    assert.equal((await readRecord()).clarify_lock_acknowledged, false, "A replayed clarification must not send the staged answer automatically.");
  }
  await clickNamedControl("Confirm and continue clarify answers clarify-fixture-wire");
  await waitFor(async () => (await readRecord())?.clarify_lock_acknowledged === true, {
    timeoutMs: 10_000,
    message: "Clarification answer was not acknowledged by the fixture Gateway",
  });
  currentStage = "verify the clarification card settled";
  await waitFor(async () => {
    lastAppSnapshot = await page.state();
    if (lastAppSnapshot.chat?.clarify_pending_count !== 0) return false;
    const tree = flattenTree(await page.tree());
    return !tree.some((node) => node.name === "Confirm and continue clarify answers clarify-fixture-wire");
  }, { timeoutMs: 10_000, message: "Clarification card did not clear after the lock receipt" });

  const finalRecord = await readRecord();
  const successfulAttachMarker = path.join(runRoot, "attach-shim-invoked.txt");
  attachModes = await readFile(successfulAttachMarker, "utf8").then((text) => text.split(/\r?\n/).filter(Boolean), () => []);
  assert.equal(finalRecord.ticket_offered, true, "Synthetic Gateway attach ticket was not offered.");
  assert.equal(finalRecord.websocket_protocol, "hermes-gateway-v1", "Gateway protocol negotiation failed.");
  assert.equal(finalRecord.approval_choice, "once", "Approval did not return the expected choice.");
  assert.equal(finalRecord.clarify_lock_question, "target-interface", "Clarification question ID mismatch.");
  assert.equal(finalRecord.clarify_lock_answer, "Desktop", "Clarification answer mismatch.");
  assert.equal(finalRecord.clarify_lock_acknowledged, true, "Clarification lock was not acknowledged.");
  if (recoveryMode) {
    assert.deepEqual(attachModes, ["start", "discover", "discover"], "Recovery must use an initial start followed by two non-starting discovery attaches.");
    assert.ok(finalRecord.replay_count >= 2, "Expected two replay snapshots after reconnect.");
    assert.ok(finalRecord.disconnection_count >= 2, "Expected two controlled Gateway disconnects.");
    assert.ok(finalRecord.replayed_open_request_ids.includes("approval-fixture-wire"), "Approval request was not replayed.");
    assert.ok(finalRecord.replayed_open_request_ids.includes("clarify-fixture-wire"), "Clarification request was not replayed.");
  }

  const receiptPath = await writeFinalReceipt("passed", {
    gateway_connected: true,
    synthetic_attach_ticket_used: true,
    session_resumed: true,
    approval_request_id_preserved: true,
    approval_choice: finalRecord.approval_choice,
    clarification_question_id: finalRecord.clarify_lock_question,
    clarification_answer: finalRecord.clarify_lock_answer,
    clarification_lock_acknowledged: finalRecord.clarify_lock_acknowledged,
    clarification_card_cleared: true,
    prompt_recovery: recoveryMode ? {
      controlled_disconnects: finalRecord.disconnection_count,
      reconnects: finalRecord.connection_count - 1,
      replay_count: finalRecord.replay_count,
      replayed_open_request_ids: finalRecord.replayed_open_request_ids,
      approval_waited_for_fresh_user_choice: true,
      staged_clarification_remained_confirmable: true,
    } : null,
    methods_observed: finalRecord.methods,
    attach_modes: attachModes,
  });
  process.stdout.write(`${JSON.stringify({ status: "passed", receipt: receiptPath, source_commit: sourceCommit, package_files: packageFiles.length, provider_calls: false })}\n`);
} catch (error) {
  failure = { error, stage: currentStage };
} finally {
  if (page) {
    try {
      lastAppSnapshot = await page.state();
      lastUiControls = flattenTree(await page.tree())
        .filter((node) => typeof node.name === "string" && node.name.length > 0)
        .map(({ role, name, visible, enabled }) => ({ role, name, visible, enabled }))
        .slice(0, 120);
    } catch { /* preserve the original acceptance failure */ }
    try { await page.close(); } catch { /* child is forcibly closed below if needed */ }
  }
  if (serverProcess && serverProcess.exitCode === null) {
    serverProcess.kill();
    await Promise.race([
      new Promise((resolve) => serverProcess.once("exit", resolve)),
      new Promise((resolve) => setTimeout(resolve, 2_000)),
    ]);
  }
  const attachMarker = path.join(runRoot, "attach-shim-invoked.txt");
  attachModes = await readFile(attachMarker, "utf8").then((text) => text.split(/\r?\n/).filter(Boolean), () => []);
  attachShimInvoked = attachModes.length > 0;
  finalGatewayRecord = await readRecord();
  const verifiedRunRoot = await realpath(runRoot);
  const relativeRunRoot = path.relative(tempRoot, verifiedRunRoot);
  assert.ok(relativeRunRoot && relativeRunRoot !== ".." && !relativeRunRoot.startsWith(`..${path.sep}`) && path.basename(verifiedRunRoot).startsWith("HermesNative-Approval-Acceptance-"), "Refusing to remove a path outside this test's disposable TEMP directory.");
  await rm(verifiedRunRoot, { recursive: true, force: true });
}

if (failure) {
  await writeFinalReceipt("failed", { checks_completed: false, mock_gateway: finalGatewayRecord }, failure.error, failure.stage);
  throw new Error(`Packaged approval/clarification acceptance failed at ${failure.stage}: ${safeErrorMessage(failure.error)}`);
}
