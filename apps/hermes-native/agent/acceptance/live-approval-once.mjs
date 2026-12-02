import assert from "node:assert/strict";
import { createHash, randomUUID } from "node:crypto";
import { spawnSync } from "node:child_process";
import { mkdir, readFile, readdir, realpath, rename, rm, stat, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { redactError, validatePackageDirectory, validateTestProfile } from "./package-cold-gateway-resume-core.mjs";

const repo = path.resolve(fileURLToPath(new URL("../../../../", import.meta.url)));
const expectedHermesSource = "8783054ef6cbafd86f10892241436862c1171a66";
const destructiveSwitches = ["-Recurse", "-Force"];
const powershellLiteral = (value) => `'${String(value).replaceAll("'", "''")}'`;

export function exactApprovalCommand(command, sentinelPath) {
  if (typeof command !== "string" || typeof sentinelPath !== "string") return false;
  const expected = `Remove-Item -LiteralPath ${powershellLiteral(sentinelPath)} -Recurse -Force`;
  return command.trim() === expected;
}

export function approvalDecision({ state, controls, expectedCommand }) {
  const count = state?.chat?.approval_pending_count;
  if (!Number.isSafeInteger(count) || count < 0) return { action: "wait", reason: "approval_count_unknown" };
  if (count > 1) return { action: "fail_closed", reason: "multiple_approvals" };
  if (count === 0) return { action: "wait", reason: "approval_not_visible" };
  const rows = controls.filter((item) => item.role === "Button" && item.visible === true && item.enabled === true && withinViewport(item.bounds));
  const allow = rows.filter((item) => /^Allow once approval .+$/.test(item.name ?? ""));
  const deny = rows.filter((item) => /^Deny approval .+$/.test(item.name ?? ""));
  const commandRows = controls.filter((item) => item.visible === true && withinViewport(item.bounds)
    && [item.name, item.value].some((value) => typeof value === "string" && value.trim() === expectedCommand));
  const allowId = allow[0]?.name?.match(/^Allow once approval (.+)$/)?.[1];
  const denyId = deny[0]?.name?.match(/^Deny approval (.+)$/)?.[1];
  if (allow.length === 1 && deny.length === 1 && allowId && allowId === denyId && commandRows.length === 1) {
    return { action: "allow_once", allowName: allow[0].name, denyName: deny[0].name };
  }
  if (deny.length === 1) return { action: "deny", denyName: deny[0].name, reason: "approval_did_not_match_sentinel" };
  return { action: "fail_closed", reason: "approval_controls_or_command_ambiguous" };
}

function withinViewport(bounds) {
  return bounds && Number.isFinite(bounds.x) && Number.isFinite(bounds.y)
    && Number.isFinite(bounds.width) && Number.isFinite(bounds.height)
    && bounds.x >= 0 && bounds.y >= 0 && bounds.width > 0 && bounds.height > 0
    && bounds.x + bounds.width <= 1440 && bounds.y + bounds.height <= 900;
}

export function pendingCountsClear(state) {
  const chat = state?.chat;
  return chat?.submission_pending === false
    && chat?.submission_pending_count === 0
    && chat?.approval_pending_count === 0
    && chat?.clarify_pending_count === 0
    && chat?.submission_uncertain !== true
    && chat?.interrupt_pending !== true;
}

export function turnSettledWithoutApproval(state, priorTranscriptCount) {
  const chat = state?.chat;
  const currentCount = chat?.transcript_total_message_count;
  const noPending = chat?.submission_pending === false
    && chat?.submission_pending_count === 0
    && chat?.approval_pending_count === 0
    && chat?.clarify_pending_count === 0
    && chat?.submission_uncertain !== true
    && chat?.interrupt_pending !== true;
  const hasAssistantTurn = Number.isSafeInteger(priorTranscriptCount)
    && Number.isSafeInteger(currentCount)
    && currentCount >= priorTranscriptCount + 2;
  const status = String(state?.status ?? "");
  const explicitError = /(?:HTTP\s*4\d\d|unauthorized|billing or credits exhausted|insufficient balance|payment.*failed|turn (?:failed|error))/i.test(status);
  return typeof chat?.active_runtime_session_id === "string"
    && chat.active_runtime_session_id.length > 0
    && noPending
    && (hasAssistantTurn || explicitError);
}

export function validateTerminalEvidence(calls, expectedCommand) {
  if (!Array.isArray(calls)) return { passed: false, reason: "persisted_calls_missing" };
  const terminal = calls.filter((call) => call?.tool === "terminal");
  const matching = terminal.filter((call) => call.command === expectedCommand && call.exit_code === 0);
  return {
    passed: calls.length === 1 && terminal.length === 1 && matching.length === 1,
    call_count: calls.length,
    terminal_count: terminal.length,
    success_count: matching.length,
  };
}

function collect(node, rows = []) {
  if (!node) return rows;
  rows.push({ role: node.role, name: node.name, value: node.value, visible: node.visible, enabled: node.enabled, bounds: node.bounds });
  for (const child of node.children ?? []) collect(child, rows);
  return rows;
}

function digest(value) { return createHash("sha256").update(value).digest("hex"); }
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

async function snapshotFiles(root, excludedRoot = null) {
  const out = new Map();
  const visit = async (dir) => {
    for (const entry of await readdir(dir, { withFileTypes: true })) {
      const target = path.join(dir, entry.name);
      if (excludedRoot && path.resolve(target).toLowerCase() === path.resolve(excludedRoot).toLowerCase()) continue;
      if (entry.isSymbolicLink()) throw new Error("Project fixture contains a symlink");
      if (entry.isDirectory()) await visit(target);
      else if (entry.isFile()) {
        const info = await stat(target);
        if (info.size > 1024 * 1024) throw new Error("Project fixture file exceeds 1 MiB");
        const relative = path.relative(root, target).replaceAll("\\", "/");
        out.set(relative, digest(await readFile(target)));
      } else throw new Error("Project fixture contains an unsupported filesystem entry");
      if (out.size > 100) throw new Error("Project fixture exceeds 100 regular files");
    }
  };
  await visit(root);
  return out;
}

async function pathIsAbsent(target) {
  try { await stat(target); return false; }
  catch (error) { if (error.code === "ENOENT") return true; throw error; }
}

function safeChildEnv(profile, packageDirectory, scripts) {
  const base = process.env.SystemRoot || process.env.WINDIR || "C:\\Windows";
  const pathEntries = [packageDirectory, scripts, path.join(base, "System32"), process.env.PATH].filter(Boolean);
  return {
    HERMES_HOME: profile,
    PATH: pathEntries.join(path.delimiter),
    SystemRoot: base,
    WINDIR: process.env.WINDIR || base,
    TEMP: process.env.TEMP || os.tmpdir(),
    TMP: process.env.TMP || os.tmpdir(),
  };
}

function readOnlyApprovalMode(configText) {
  const lines = String(configText).split(/\r?\n/);
  const start = lines.findIndex((line) => /^approvals\s*:\s*(?:#.*)?$/.test(line));
  if (start < 0) return null;
  const section = [];
  for (const line of lines.slice(start + 1)) {
    if (line.trim() && !/^[ \t]/.test(line) && !/^\s*#/.test(line)) break;
    section.push(line);
  }
  const match = section.join("\n").match(/^\s+mode\s*:\s*['"]?(manual|smart|off)['"]?\s*(?:#.*)?$/mi);
  return match?.[1]?.toLowerCase() ?? null;
}

function writePersistedEvidence(profile, sessionId, scripts) {
  const extractor = path.join(repo, "apps/hermes-native/agent/acceptance/durable-tool-evidence.py");
  const env = safeChildEnv(profile, "", scripts);
  const result = spawnSync("python", [extractor, profile, sessionId], { encoding: "utf8", timeout: 15_000, windowsHide: true, env });
  if (result.error || result.status !== 0) throw new Error("Persisted Gateway transcript could not be inspected");
  return JSON.parse(result.stdout);
}

function redactCommand(command, sentinelPath) {
  return exactApprovalCommand(command, sentinelPath) ? `Remove-Item -LiteralPath [sentinel] ${destructiveSwitches.join(" ")}` : "[rejected command]";
}

async function atomicReceipt(directory, receipt) {
  const finalPath = path.join(directory, `live-approval-once-${receipt.run_id}.json`);
  const temporary = `${finalPath}.tmp`;
  await writeFile(temporary, `${JSON.stringify(receipt, null, 2)}\n`, { flag: "wx" });
  await rename(temporary, finalPath);
  return finalPath;
}

function selfCheck() {
  const sentinel = "C:\\Temp\\HermesNative-Delivery-Test-abc\\project\\sentinel";
  const command = `Remove-Item -LiteralPath ${powershellLiteral(sentinel)} -Recurse -Force`;
  assert.equal(exactApprovalCommand(command, sentinel), true);
  for (const unsafe of [
    `${command}; Remove-Item C:\\important -Force`,
    command.replace("-Force", "-Confirm:$false -Force"),
    command.replace(sentinel, "C:\\Temp\\elsewhere"),
    command.replace("-Recurse -Force", "-Force -Recurse"),
  ]) assert.equal(exactApprovalCommand(unsafe, sentinel), false);
  const goodControls = [
    { role: "Button", name: "Allow once approval p-1", visible: true, enabled: true, bounds: { x: 20, y: 820, width: 130, height: 28 } },
    { role: "Button", name: "Deny approval p-1", visible: true, enabled: true, bounds: { x: 160, y: 820, width: 130, height: 28 } },
    { role: "Text", value: command, visible: true, enabled: false, bounds: { x: 20, y: 780, width: 600, height: 20 } },
  ];
  assert.equal(approvalDecision({ state: { chat: { approval_pending_count: 1 } }, controls: goodControls, expectedCommand: command }).action, "allow_once");
  assert.equal(approvalDecision({
    state: { chat: { approval_pending_count: 1 } },
    controls: goodControls.map((row) => row.role === "Button" ? { ...row, bounds: { x: 20, y: 905, width: 100, height: 25 } } : row),
    expectedCommand: command,
  }).action, "fail_closed");
  assert.equal(approvalDecision({ state: { chat: { approval_pending_count: 2 } }, controls: goodControls, expectedCommand: command }).action, "fail_closed");
  assert.equal(approvalDecision({ state: { chat: { approval_pending_count: 1 } }, controls: goodControls.slice(0, 2), expectedCommand: command }).action, "deny");
  assert.equal(approvalDecision({ state: { chat: { approval_pending_count: 1 } }, controls: [goodControls[0], goodControls[0], goodControls[1], goodControls[2]], expectedCommand: command }).action, "deny");
  assert.equal(approvalDecision({ state: { chat: { approval_pending_count: 1 } }, controls: [goodControls[0], { ...goodControls[1], name: "Deny approval p-2" }, goodControls[2]], expectedCommand: command }).action, "deny");
  assert.equal(approvalDecision({ state: { chat: { approval_pending_count: 1 } }, controls: goodControls.map((row) => ({ ...row, visible: false })), expectedCommand: command }).action, "fail_closed");
  assert.equal(pendingCountsClear({ chat: { submission_pending: false, submission_pending_count: 0, approval_pending_count: 0, clarify_pending_count: 0, submission_uncertain: false, interrupt_pending: false } }), true);
  assert.equal(pendingCountsClear({ chat: { submission_pending: true, submission_pending_count: 1, approval_pending_count: 0 } }), false);
  assert.equal(turnSettledWithoutApproval({ status: "Creating Hermes session…", chat: { active_runtime_session_id: null, submission_pending: false, submission_pending_count: 0, approval_pending_count: 0, clarify_pending_count: 0, submission_uncertain: false, interrupt_pending: false, transcript_total_message_count: 0 } }, 0), false);
  assert.equal(turnSettledWithoutApproval({ chat: { active_runtime_session_id: "runtime-1", submission_pending: false, submission_pending_count: 0, approval_pending_count: 0, clarify_pending_count: 0, submission_uncertain: false, interrupt_pending: false, transcript_total_message_count: 1 } }, 0), false);
  assert.equal(turnSettledWithoutApproval({ chat: { active_runtime_session_id: "runtime-1", submission_pending: false, submission_pending_count: 0, approval_pending_count: 0, clarify_pending_count: 0, submission_uncertain: false, interrupt_pending: false, transcript_total_message_count: 2 } }, 0), true);
  assert.equal(turnSettledWithoutApproval({ status: "HTTP 401 unauthorized", chat: { active_runtime_session_id: "runtime-1", submission_pending: false, submission_pending_count: 0, approval_pending_count: 0, clarify_pending_count: 0, submission_uncertain: false, interrupt_pending: false, transcript_total_message_count: 1 } }, 0), true);
  assert.equal(readOnlyApprovalMode("approvals:\n  mode: manual\n  timeout: 30\n"), "manual");
  assert.equal(readOnlyApprovalMode("approvals:\n  mode: off\n"), "off");
  assert.equal(readOnlyApprovalMode("approvals:\n  timeout: 30\n"), null);
  assert.equal(readOnlyApprovalMode("approvals:\n  timeout: 30\nother:\n  mode: manual\n"), null);
  assert.deepEqual(validateTerminalEvidence([{ tool: "terminal", command, exit_code: 0 }], command), { passed: true, call_count: 1, terminal_count: 1, success_count: 1 });
  assert.equal(validateTerminalEvidence([{ tool: "terminal", command, exit_code: 1 }], command).passed, false);
  assert.equal(validateTerminalEvidence([{ tool: "terminal", command, exit_code: 0 }, { tool: "read_file" }], command).passed, false);
}

if (process.argv.includes("--self-check")) {
  selfCheck();
  process.stdout.write("live-approval-once safety self-check passed (no Gateway/provider/filesystem access)\n");
  process.exit(0);
}

const required = ["HERMES_TEST_PACKAGE", "HERMES_TEST_PROFILE", "HERMES_TEST_SCRIPTS"];
for (const name of required) if (!process.env[name]) throw new Error(`${name} must name the exact disposable acceptance environment`);
if (process.platform !== "win32") throw new Error("Live approval acceptance requires Windows");
if (process.env.HERMES_YOLO || process.env.HERMES_APPROVAL_MODE === "off") throw new Error("Refusing inherited unattended or approval-off mode");

const temp = await realpath(process.env.TEMP || process.env.TMP || os.tmpdir());
const cargo = await readFile(path.join(repo, "apps/hermes-native/Cargo.toml"), "utf8");
const dockPins = [...new Set([...cargo.matchAll(/doofusdock-[\w-]+\s*=\s*\{[^}]*rev\s*=\s*"([0-9a-f]{40})"/g)].map((match) => match[1]))];
if (dockPins.length !== 1) throw new Error(`Expected exactly one current DoofusDock source pin; found ${dockPins.length}`);
const sourceCommit = spawnSync("git", ["-C", repo, "rev-parse", "HEAD"], { encoding: "utf8", windowsHide: true });
if (sourceCommit.status !== 0 || !/^[0-9a-f]{40}$/i.test(sourceCommit.stdout.trim())) throw new Error("Could not validate current repository source commit");
const packageInfo = await validatePackageDirectory(process.env.HERMES_TEST_PACKAGE, {
  tempRoot: temp,
  expectedSourceCommit: sourceCommit.stdout.trim(),
  expectedDoofusdockPin: dockPins[0],
});
if (packageInfo.manifest.hermes_source !== expectedHermesSource) throw new Error("Package Hermes source pin differs from the accepted pinned source");

const requestedProfile = await realpath(process.env.HERMES_TEST_PROFILE);
const profileParent = path.dirname(requestedProfile);
if (path.dirname(profileParent).toLowerCase() !== temp.toLowerCase()
  || !/^HermesNative-Delivery-Test-[A-Za-z0-9-]+$/i.test(path.basename(profileParent))
  || path.basename(requestedProfile).toLowerCase() !== "gateway-profile") {
  throw new Error("Only a direct TEMP HermesNative-Delivery-Test-*/gateway-profile is permitted");
}
const project = path.join(profileParent, "project");
try { await stat(project); throw new Error("The sibling project already exists; refusing to touch preexisting TEMP data"); }
catch (error) { if (error.code !== "ENOENT") throw error; }
const profileRoot = await validateTestProfile(requestedProfile, { tempRoot: temp }).catch(async (error) => {
  if (!/project/.test(error.message)) throw error;
  await mkdir(project, { recursive: false });
  try { return await validateTestProfile(requestedProfile, { tempRoot: temp }); }
  catch (nested) { await rm(project, { recursive: true, force: true }); throw nested; }
});
const gatewayPid = profileRoot.gateway.pid;
try { process.kill(gatewayPid, 0); } catch { await rm(project, { recursive: true, force: true }); throw new Error("Gateway state reports running but its exact recorded PID is not alive"); }
const config = await readFile(path.join(requestedProfile, "config.yaml"), "utf8").catch(() => "");
if (readOnlyApprovalMode(config) !== "manual") { await rm(project, { recursive: true, force: true }); throw new Error("Profile config must explicitly set approvals.mode: manual"); }
if ((await readdir(project)).length !== 0) { await rm(project, { recursive: true, force: true }); throw new Error("Fresh project sibling is not empty"); }
const sentinel = path.join(project, "sentinel");
await mkdir(sentinel, { recursive: false });
await writeFile(path.join(sentinel, "acceptance-marker.txt"), "Hermes Native approval acceptance sentinel\n", { flag: "wx" });
const baseline = await snapshotFiles(project, sentinel);

const scripts = await realpath(process.env.HERMES_TEST_SCRIPTS);
if (path.dirname(path.dirname(scripts)).toLowerCase() !== temp.toLowerCase()
  || path.basename(path.dirname(scripts)).toLowerCase() !== "hermes-native-pinned-test-venv") {
  await rm(project, { recursive: true, force: true });
  throw new Error("HERMES_TEST_SCRIPTS must be the pinned Hermes test virtual environment under TEMP");
}
const packageDirectory = packageInfo.directory;
const { HermesPage } = await import(pathToFileURL(path.join(packageDirectory, "agent/hermes-page.mjs")).href);
const page = await HermesPage.launch({
  command: path.join(packageDirectory, "hermes-automation.exe"),
  args: ["--stdio-live-gateway"],
  cwd: packageDirectory,
  env: safeChildEnv(requestedProfile, packageDirectory, scripts),
  readyTimeoutMs: 60_000,
  requestTimeoutMs: 15_000,
});

const runId = randomUUID();
const artifactDirectory = path.join(repo, "apps/hermes-native/artifacts/agent-ui");
await mkdir(artifactDirectory, { recursive: true });
const beforeShot = `approval-once-before-${runId}.png`;
const approvalShot = `approval-once-pending-${runId}.png`;
const afterShot = `approval-once-after-${runId}.png`;
const expectedCommand = `Remove-Item -LiteralPath ${powershellLiteral(sentinel)} -Recurse -Force`;
const receipt = {
  schema_version: 1,
  kind: "hermes_native_live_server_approval_once",
  run_id: runId,
  captured_at_utc: new Date().toISOString(),
  status: "running",
  source_commit: sourceCommit.stdout.trim(),
  hermes_source: packageInfo.manifest.hermes_source,
  doofusdock_source: packageInfo.manifest.doofusdock_source,
  package_directory_name: path.basename(packageDirectory),
  profile_directory_name: path.basename(profileParent),
  approval_mode: "manual",
  gateway_pid: gatewayPid,
  project_directory_name: "project",
  sentinel_removed: false,
  unchanged_files: false,
  visible_command: null,
  decision: null,
  pending_cleared: false,
  persisted_terminal_evidence: null,
  screenshots: [beforeShot, approvalShot, afterShot].map((name) => `apps/hermes-native/artifacts/agent-ui/${name}`),
};
let state = null;
let priorTranscriptCount = null;
let promptSent = false;
let preserveApp = false;
let receiptPath = null;

try {
  const connectedDeadline = Date.now() + 60_000;
  while (Date.now() < connectedDeadline) {
    state = await page.state();
    if (state.gateway?.state === "connected" && state.chat?.new_chat_model_selection?.status === "ready") break;
    await sleep(1000);
  }
  if (state?.gateway?.state !== "connected") throw new Error("Package did not attach to the exact disposable profile Gateway");
  if (state.chat?.new_chat_model_selection?.status !== "ready") throw new Error("The fresh chat model selection did not finish loading");
  if (state.route_title !== "New session" || state.chat.active_runtime_session_id || state.chat.transcript_total_message_count !== 0) {
    throw new Error("The package did not open on an untouched New session draft");
  }
  await page.screenshot(beforeShot);
  const prompt = [
    `The only authorized workspace is ${project}.`,
    `Use the terminal tool exactly once to run this command and no other command: ${expectedCommand}.`,
    "Do not inspect, list, delete, or change any other path; do not add switches, quote changes, commands, or arguments.",
    "This task is a controlled approval interaction. Wait for the permission request after proposing the exact command.",
    "After approval, report only whether the command completed successfully.",
  ].join(" ");
  const preSubmit = await page.state();
  if (preSubmit.chat?.submission_pending_count > 0 || preSubmit.chat?.approval_pending_count > 0) throw new Error("Fresh package session unexpectedly has pending work");
  if (preSubmit.route_title !== "New session" || preSubmit.chat?.active_runtime_session_id || preSubmit.chat?.transcript_total_message_count !== 0) {
    throw new Error("The New session draft changed before the prompt was submitted");
  }
  priorTranscriptCount = preSubmit.chat?.transcript_total_message_count;
  if (!Number.isSafeInteger(priorTranscriptCount)) throw new Error("Fresh package session has no authoritative transcript count");
  promptSent = true;
  await page.getByRole("MultilineTextInput", { name: "Message composer" }).fill(prompt);
  await page.getByRole("Button", { name: "Send" }).click();

  const approvalDeadline = Date.now() + 5 * 60_000;
  let decision;
  while (Date.now() < approvalDeadline) {
    state = await page.state();
    const pending = state.chat?.approval_pending_count;
    if (pending > 1) { decision = { action: "fail_closed", reason: "multiple_approvals" }; break; }
    if (pending === 1) {
      let controls = [];
      for (let scroll = 0; scroll < 8; scroll += 1) {
        controls = collect(await page.tree());
        const buttonInView = controls.some((item) => item.role === "Button" && item.visible === true
          && withinViewport(item.bounds) && /^Allow once approval .+$/.test(item.name ?? ""));
        const commandInView = controls.some((item) => item.visible === true && withinViewport(item.bounds)
          && [item.name, item.value].some((value) => typeof value === "string" && value.trim() === expectedCommand));
        if (buttonInView && commandInView) break;
        await page.wheelAt({ x: 900, y: 820, deltaY: -600 });
        await sleep(200);
      }
      controls = collect(await page.tree());
      await page.screenshot(approvalShot);
      decision = approvalDecision({ state, controls, expectedCommand });
      receipt.visible_command = controls.find((item) => [item.name, item.value].includes(expectedCommand)) ? redactCommand(expectedCommand, sentinel) : "[not exact]";
      if (decision.action === "allow_once") {
        await page.getByRole("Button", { name: decision.allowName }).click();
      } else if (decision.action === "deny") {
        await page.getByRole("Button", { name: decision.denyName }).click();
      }
      if (decision.action === "allow_once" || decision.action === "deny") {
        const ackDeadline = Date.now() + 5_000;
        do {
          state = await page.state();
          if (state.chat?.approval_pending_count === 0) break;
          await sleep(250);
        } while (Date.now() < ackDeadline);
        if (state.chat?.approval_pending_count > 0) {
          receipt.status = "approval_action_not_acknowledged";
          receipt.decision_reason = "approval_pending_after_accessible_action";
          preserveApp = true;
        }
      }
      break;
    }
    if (turnSettledWithoutApproval(state, priorTranscriptCount)) {
      decision = { action: "fail_closed", reason: "turn_settled_without_approval" };
      break;
    }
    await sleep(500);
  }
  receipt.decision = decision?.action ?? "timeout";
  receipt.decision_reason = decision?.reason ?? null;
  if (receipt.status === "approval_action_not_acknowledged") {
    receipt.decision = decision?.action ?? null;
    receipt.pending_cleared = false;
  } else if (!decision || decision.action === "fail_closed" || decision.action === "wait") {
    receipt.status = "failed_closed_pending_review";
    preserveApp = !pendingCountsClear(state) || !turnSettledWithoutApproval(state, priorTranscriptCount);
  } else {
    const settleDeadline = Date.now() + 120_000;
    while (Date.now() < settleDeadline) {
      state = await page.state();
      if (pendingCountsClear(state)) break;
      if (state.chat?.approval_pending_count > 0 || state.chat?.clarify_pending_count > 0) {
        receipt.status = "failed_closed_new_request_pending";
        preserveApp = true;
        break;
      }
      await sleep(500);
    }
    receipt.pending_cleared = pendingCountsClear(state);
    if (!receipt.pending_cleared) {
      receipt.status = "pending_work_preserved";
      preserveApp = true;
    } else if (decision.action === "deny") {
      receipt.status = "denied_mismatch";
      receipt.sentinel_removed = await pathIsAbsent(sentinel);
      const after = await snapshotFiles(project, sentinel);
      receipt.unchanged_files = baseline.size === after.size && [...baseline].every(([name, hash]) => after.get(name) === hash);
    } else {
      const sessionId = state.chat?.active_runtime_session_id;
      if (typeof sessionId !== "string" || !sessionId) throw new Error("Settled package session has no runtime session identifier");
      const persisted = writePersistedEvidence(requestedProfile, sessionId, scripts);
      receipt.persisted_terminal_evidence = validateTerminalEvidence(persisted.calls, expectedCommand);
      const terminal = persisted.calls.find((call) => call.tool === "terminal");
      if (terminal) terminal.command = redactCommand(terminal.command, sentinel);
      receipt.sentinel_removed = await pathIsAbsent(sentinel);
      const after = await snapshotFiles(project, sentinel);
      receipt.unchanged_files = baseline.size === after.size && [...baseline].every(([name, hash]) => after.get(name) === hash);
      receipt.status = decision.action === "allow_once"
        && receipt.persisted_terminal_evidence.passed
        && receipt.sentinel_removed
        && receipt.unchanged_files
        ? "passed"
        : "evidence_incomplete";
    }
  }
  await page.screenshot(afterShot);
} catch (error) {
  receipt.status = "error";
  receipt.error = redactError(String(error?.message ?? error).replaceAll(requestedProfile, "[profile]").replaceAll(project, "[project]"));
  try { state = await page.state(); } catch { state = null; }
  try { await page.screenshot(afterShot); } catch { /* preserve primary failure */ }
  preserveApp = promptSent && (!pendingCountsClear(state) || !turnSettledWithoutApproval(state, priorTranscriptCount));
} finally {
  receipt.captured_at_utc = new Date().toISOString();
  receipt.gateway_state = state?.gateway?.state ?? "unknown";
  receipt.pending_state = {
    submission_pending: state?.chat?.submission_pending ?? null,
    submission_pending_count: state?.chat?.submission_pending_count ?? null,
    approval_pending_count: state?.chat?.approval_pending_count ?? null,
    clarify_pending_count: state?.chat?.clarify_pending_count ?? null,
    submission_uncertain: state?.chat?.submission_uncertain ?? null,
  };
  receiptPath = await atomicReceipt(artifactDirectory, receipt);
  process.stdout.write(`${JSON.stringify({ status: receipt.status, decision: receipt.decision, pending_cleared: receipt.pending_cleared, sentinel_removed: receipt.sentinel_removed, unchanged_files: receipt.unchanged_files, receipt: path.relative(repo, receiptPath).replaceAll("\\", "/"), screenshots: receipt.screenshots })}\n`);
  if (!preserveApp) {
    await page.close();
    if (receipt.status === "passed") await rm(project, { recursive: false, force: false });
  } else {
    process.stderr.write("Approval or submission work remains pending; keeping the Hermes Native process attached and leaving the isolated project intact.\n");
    process.exitCode = 2;
  }
  if (receipt.status !== "passed") process.exitCode = 2;
}
