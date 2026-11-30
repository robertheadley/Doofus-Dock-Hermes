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
await mkdir(profile, { recursive: false });
await mkdir(shimDirectory, { recursive: false });

let serverProcess;
let page;
let receipt;
let failure;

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

async function writeFinalReceipt(status, result, error = null) {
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
    error_class: error ? error.name : null,
    limitations: ["Packaged headless acceptance with a local mock Gateway; this does not verify an authenticated Hermes Gateway or provider-backed model turn."],
  };
  const bytes = `${JSON.stringify(receipt, null, 2)}\n`;
  await writeFile(temporary, bytes, { flag: "wx" });
  JSON.parse(await readFile(temporary, "utf8"));
  await rename(temporary, destination);
  return path.relative(repo, destination).replaceAll("\\", "/");
}

try {
  const rustSource = path.join(runRoot, "hermes-fixture-shim.rs");
  const shim = path.join(shimDirectory, "hermes.exe");
  const source = String.raw`
use std::env;
use std::process;
fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.len() != 5
        || args[0] != "gateway"
        || args[1] != "attach"
        || args[2] != "--json"
        || args[3] != "--timeout"
        || args[4] != "60"
    {
        eprintln!("fixture invocation rejected");
        process::exit(64);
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

  const serverEnv = {
    ...safeBaseEnv,
    HERMES_MOCK_PROFILE_ID: "approval-fixture-profile",
    HERMES_MOCK_RECORD_PATH: recordPath,
  };
  serverProcess = spawn(python, [mockGateway], { cwd: repo, env: serverEnv, stdio: ["ignore", "pipe", "pipe"], windowsHide: true });
  let serverStderr = "";
  serverProcess.stderr.setEncoding("utf8");
  serverProcess.stderr.on("data", (chunk) => { serverStderr = (serverStderr + chunk).slice(-2048); });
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
      supervisor: "test",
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
    HERMES_MOCK_ATTACH_RECEIPT: JSON.stringify(attachReceipt),
    PATH: `${shimDirectory};${path.join(process.env.SystemRoot ?? "C:\\Windows", "System32")}`,
  };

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

  const connected = await waitFor(async () => {
    const state = await page.state();
    return state.gateway?.state === "connected" ? state : null;
  }, { timeoutMs: 20_000, message: "Packaged app did not attach to the local fixture Gateway" });
  assert.equal(connected.gateway.state, "connected", "Package must remain attached to the mock profile.");

  const sessionControl = await waitFor(async () => {
    const nodes = flattenTree(await page.tree());
    return nodes.find((node) => typeof node.name === "string"
      && node.name.includes("Approval Fixture")
      && node.name.includes("stored-session")
      && node.visible === true
      && node.enabled === true);
  }, { timeoutMs: 10_000, message: "Packaged app did not expose the fixture session row" });
  await page.getByRole(sessionControl.role, { name: sessionControl.name }).click();

  await waitFor(async () => (await readRecord())?.session_resumed === true, {
    timeoutMs: 10_000,
    message: "Fixture session did not resume",
  });
  await clickNamedControl("Allow once approval approval-fixture");
  await waitFor(async () => (await readRecord())?.approval_choice === "once", {
    timeoutMs: 10_000,
    message: "Approval choice did not reach the fixture Gateway",
  });

  await clickNamedControl("Clarify choice Desktop for target-interface");
  await clickNamedControl("Confirm and continue clarify answers clarify-fixture-wire");
  await waitFor(async () => (await readRecord())?.clarify_lock_acknowledged === true, {
    timeoutMs: 10_000,
    message: "Clarification answer was not acknowledged by the fixture Gateway",
  });
  await waitFor(async () => {
    const tree = flattenTree(await page.tree());
    return !tree.some((node) => node.name === "Confirm and continue clarify answers clarify-fixture-wire");
  }, { timeoutMs: 10_000, message: "Clarification card did not clear after the lock receipt" });

  const finalRecord = await readRecord();
  assert.equal(finalRecord.ticket_offered, true, "Synthetic Gateway attach ticket was not offered.");
  assert.equal(finalRecord.websocket_protocol, "hermes-gateway-v1", "Gateway protocol negotiation failed.");
  assert.equal(finalRecord.approval_choice, "once", "Approval did not return the expected choice.");
  assert.equal(finalRecord.clarify_lock_question, "target-interface", "Clarification question ID mismatch.");
  assert.equal(finalRecord.clarify_lock_answer, "Desktop", "Clarification answer mismatch.");
  assert.equal(finalRecord.clarify_lock_acknowledged, true, "Clarification lock was not acknowledged.");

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
    methods_observed: finalRecord.methods,
  });
  process.stdout.write(`${JSON.stringify({ status: "passed", receipt: receiptPath, source_commit: sourceCommit, package_files: packageFiles.length, provider_calls: false })}\n`);
} catch (error) {
  failure = error;
} finally {
  if (page) {
    try { await page.close(); } catch { /* child is forcibly closed below if needed */ }
  }
  if (serverProcess && serverProcess.exitCode === null) {
    serverProcess.kill();
    await Promise.race([
      new Promise((resolve) => serverProcess.once("exit", resolve)),
      new Promise((resolve) => setTimeout(resolve, 2_000)),
    ]);
  }
  const verifiedRunRoot = await realpath(runRoot);
  const relativeRunRoot = path.relative(tempRoot, verifiedRunRoot);
  assert.ok(relativeRunRoot && relativeRunRoot !== ".." && !relativeRunRoot.startsWith(`..${path.sep}`) && path.basename(verifiedRunRoot).startsWith("HermesNative-Approval-Acceptance-"), "Refusing to remove a path outside this test's disposable TEMP directory.");
  await rm(verifiedRunRoot, { recursive: true, force: true });
}

if (failure) {
  await writeFinalReceipt("failed", { checks_completed: false }, failure);
  throw new Error(`Packaged approval/clarification acceptance failed (${failure.name}); diagnostic detail is suppressed.`);
}
