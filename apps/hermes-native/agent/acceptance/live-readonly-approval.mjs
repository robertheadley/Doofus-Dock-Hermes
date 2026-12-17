import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
import { spawnSync } from "node:child_process";
import { mkdir, readFile, readdir, realpath, rename, stat, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { validatePackageDirectory, validateTestProfile } from "./package-cold-gateway-resume-core.mjs";

const repo = path.resolve(fileURLToPath(new URL("../../../../", import.meta.url)));
const expectedHermesSource = "8783054ef6cbafd86f10892241436862c1171a66";
let expectedCommand = "git clean -fdn";
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

function withinViewport(bounds) {
  return bounds && Number.isFinite(bounds.x) && Number.isFinite(bounds.y)
    && Number.isFinite(bounds.width) && Number.isFinite(bounds.height)
    && bounds.x >= 0 && bounds.y >= 0 && bounds.width > 0 && bounds.height > 0
    && bounds.x + bounds.width <= 1440 && bounds.y + bounds.height <= 900;
}

function collect(node, rows = []) {
  if (!node) return rows;
  rows.push({ role: node.role, name: node.name, value: node.value, visible: node.visible, enabled: node.enabled, bounds: node.bounds });
  for (const child of node.children ?? []) collect(child, rows);
  return rows;
}

function approvalDecision({ state, controls, command = expectedCommand }) {
  const count = state?.chat?.approval_pending_count;
  if (!Number.isSafeInteger(count) || count < 0) return { action: "wait", reason: "approval_count_unknown" };
  if (count > 1) return { action: "fail_closed", reason: "multiple_approvals" };
  if (count === 0) return { action: "wait", reason: "approval_not_visible" };
  const buttons = controls.filter((item) => item.role === "Button" && item.visible === true
    && item.enabled === true && withinViewport(item.bounds));
  const allow = buttons.filter((item) => /^Allow once approval .+$/.test(item.name ?? ""));
  const deny = buttons.filter((item) => /^Deny approval .+$/.test(item.name ?? ""));
  const allowId = allow[0]?.name?.match(/^Allow once approval (.+)$/)?.[1];
  const denyId = deny[0]?.name?.match(/^Deny approval (.+)$/)?.[1];
  const commandRows = controls.filter((item) => item.role === "Label" && item.visible === true && withinViewport(item.bounds)
    && item.name === `Approval command ${allowId}: ${command}`);
  if (allow.length === 1 && deny.length === 1 && allowId && allowId === denyId && commandRows.length === 1) {
    return { action: "allow_once", allowName: allow[0].name, denyName: deny[0].name };
  }
  if (deny.length === 1) return { action: "deny", denyName: deny[0].name, reason: "command_not_exact_or_visible" };
  return { action: "fail_closed", reason: "approval_controls_or_command_ambiguous" };
}

function hasUnknownApprovalOutcome(controls, promptId) {
  const expected = `Approval outcome unknown for request ${promptId}`;
  return controls.some((item) => item.role === "Label" && item.name === expected);
}

function pendingCountsClear(state) {
  const chat = state?.chat;
  return chat?.submission_pending === false
    && chat?.submission_pending_count === 0
    && chat?.approval_pending_count === 0
    && chat?.clarify_pending_count === 0
    && chat?.submission_uncertain !== true
    && chat?.interrupt_pending !== true;
}

function validateTerminalEvidence(calls, command = expectedCommand) {
  if (!Array.isArray(calls)) return { passed: false, reason: "persisted_calls_missing" };
  const terminals = calls.filter((call) => call?.tool === "terminal");
  const match = terminals.filter((call) => call.command === command && call.exit_code === 0);
  return { passed: calls.length === 1 && terminals.length === 1 && match.length === 1,
    call_count: calls.length, terminal_count: terminals.length, success_count: match.length };
}

async function snapshotFiles(root) {
  const crypto = await import("node:crypto");
  const out = new Map();
  const visit = async (dir) => {
    for (const entry of await readdir(dir, { withFileTypes: true })) {
      const target = path.join(dir, entry.name);
      if (entry.isSymbolicLink()) throw new Error("Read-only fixture contains a symlink");
      if (entry.isDirectory()) await visit(target);
      else if (entry.isFile()) {
        const info = await stat(target);
        if (info.size > 1024 * 1024) throw new Error("Fixture file exceeds 1 MiB");
        const relative = path.relative(root, target).replaceAll("\\", "/");
        out.set(relative, crypto.createHash("sha256").update(await readFile(target)).digest("hex"));
      } else throw new Error("Fixture contains an unsupported filesystem entry");
      if (out.size > 100) throw new Error("Fixture exceeds 100 regular files");
    }
  };
  await visit(root);
  return out;
}

async function captureScreenshot(page, destination) {
  let bytes;
  let artifact = null;
  if (page.protocol === "hermes-native-window/1") {
    const result = await page.screenshot();
    if (typeof result?.png_base64 !== "string") throw new Error("Screenshot response omitted PNG bytes");
    bytes = Buffer.from(result.png_base64, "base64");
  } else {
    const filename = `${path.basename(path.dirname(destination))}-${path.basename(destination)}`;
    artifact = path.join(repo, "apps/hermes-native/artifacts/agent-ui", filename);
    await page.screenshot(filename);
    bytes = await readFile(artifact);
  }
  if (bytes.length < 8 || !bytes.subarray(0, 8).equals(Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]))) {
    throw new Error("Screenshot response was not a PNG image");
  }
  if (page.protocol === "hermes-native-window/1") {
    const tempFile = destination + ".tmp";
    await writeFile(tempFile, bytes, { flag: "wx" });
    await rename(tempFile, destination);
  } else await rename(artifact, destination);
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
  return section.join("\n").match(/^\s+mode\s*:\s*['"]?(manual|smart|off)['"]?\s*(?:#.*)?$/mi)?.[1]?.toLowerCase() ?? null;
}

function persistedCalls(profile, sessionId, scripts) {
  const extractor = path.join(repo, "apps/hermes-native/agent/acceptance/durable-tool-evidence.py");
  const env = { HERMES_HOME: profile, PATH: [scripts, process.env.SystemRoot ? path.join(process.env.SystemRoot, "System32") : "C:\\Windows\\System32"].join(path.delimiter),
    SystemRoot: process.env.SystemRoot || "C:\\Windows", WINDIR: process.env.WINDIR || "C:\\Windows",
    TEMP: process.env.TEMP || os.tmpdir(), TMP: process.env.TMP || os.tmpdir() };
  const result = spawnSync("python", [extractor, profile, sessionId], { encoding: "utf8", timeout: 15_000, windowsHide: true, env });
  if (result.error || result.status !== 0) throw new Error("Persisted Gateway transcript could not be inspected");
  return JSON.parse(result.stdout).calls;
}

function selfCheck() {
  const command = "git -C C:/temp/read-only-approval-fixture clean -fdn";
  const state = { chat: { approval_pending_count: 1 } };
  const controls = [
    { role: "Button", name: "Allow once approval p-1", visible: true, enabled: true, bounds: { x: 10, y: 820, width: 100, height: 30 } },
    { role: "Button", name: "Deny approval p-1", visible: true, enabled: true, bounds: { x: 120, y: 820, width: 100, height: 30 } },
    { role: "Label", name: `Approval command p-1: ${command}`, visible: true, enabled: false, bounds: { x: 10, y: 780, width: 600, height: 20 } },
  ];
  assert.equal(approvalDecision({ state, controls, command }).action, "allow_once");
  assert.equal(approvalDecision({ state, controls: controls.map((item) => ({ ...item,
    bounds: { ...item.bounds, y: 905 } })), command }).action, "fail_closed");
  assert.equal(approvalDecision({ state, controls: controls.map((item) => item.role === "Label" ? { ...item, name: "Approval command p-1: git clean -fd" } : item), command }).action, "deny");
  assert.equal(approvalDecision({ state, controls: controls.map((item) => item.role === "Label" ? { ...item, role: "Text" } : item), command }).action, "deny");
  assert.equal(approvalDecision({ state: { chat: { approval_pending_count: 2 } }, controls, command }).action, "fail_closed");
  assert.equal(hasUnknownApprovalOutcome([{ role: "Label", name: "Approval outcome unknown for request p-1" }], "p-1"), true);
  assert.equal(hasUnknownApprovalOutcome([{ role: "Label", name: "Approval outcome unknown for request p-2" }], "p-1"), false);
  assert.equal(validateTerminalEvidence([{ tool: "terminal", command, exit_code: 0 }], command).passed, true);
  assert.equal(validateTerminalEvidence([{ tool: "terminal", command, exit_code: 1 }], command).passed, false);
  assert.equal(validateTerminalEvidence([{ tool: "terminal", command, exit_code: 0 }, { tool: "read_file" }], command).passed, false);
  assert.equal(pendingCountsClear({ chat: { submission_pending: false, submission_pending_count: 0,
    approval_pending_count: 0, clarify_pending_count: 0, submission_uncertain: false, interrupt_pending: false } }), true);
  assert.equal(readOnlyApprovalMode("approvals:\n  mode: manual\n"), "manual");
}

if (process.argv.includes("--self-check")) {
  selfCheck();
  process.stdout.write("read-only live approval safety self-check passed (no Gateway/provider/filesystem access)\n");
  process.exit(0);
}

for (const name of ["HERMES_TEST_PACKAGE", "HERMES_TEST_PROFILE", "HERMES_TEST_SCRIPTS"]) {
  if (!process.env[name]) throw new Error(name + " must name the exact disposable acceptance environment");
}
if (process.platform !== "win32" || process.env.HERMES_YOLO || process.env.HERMES_APPROVAL_MODE === "off") {
  throw new Error("Refusing non-Windows or unattended/approval-off acceptance mode");
}
const temp = await realpath(process.env.TEMP || process.env.TMP || os.tmpdir());
const cargo = await readFile(path.join(repo, "apps/hermes-native/Cargo.toml"), "utf8");
const dockPins = [...new Set([...cargo.matchAll(/doofusdock-[\w-]+\s*=\s*\{[^}]*rev\s*=\s*"([0-9a-f]{40})"/g)].map((m) => m[1]))];
if (dockPins.length !== 1) throw new Error("Expected one current DoofusDock source pin");
const sourceCommit = spawnSync("git", ["-C", repo, "rev-parse", "HEAD"], { encoding: "utf8", windowsHide: true });
if (sourceCommit.status !== 0 || !/^[0-9a-f]{40}$/i.test(sourceCommit.stdout.trim())) throw new Error("Could not validate source commit");
const packageInfo = await validatePackageDirectory(process.env.HERMES_TEST_PACKAGE, {
  tempRoot: temp, expectedSourceCommit: sourceCommit.stdout.trim(), expectedDoofusdockPin: dockPins[0],
});
if (packageInfo.manifest.hermes_source !== expectedHermesSource) throw new Error("Package Hermes source pin differs from expected downloaded source");

const requestedProfile = await realpath(process.env.HERMES_TEST_PROFILE);
const profileRoot = path.dirname(requestedProfile);
if (path.dirname(profileRoot).toLowerCase() !== temp.toLowerCase()
  || !/^HermesNative-Delivery-Test-[A-Za-z0-9-]+$/i.test(path.basename(profileRoot))
  || path.basename(requestedProfile).toLowerCase() !== "gateway-profile") {
  throw new Error("Only direct TEMP HermesNative-Delivery-Test-*/gateway-profile is permitted");
}
const project = path.join(profileRoot, "project");
try { await stat(project); throw new Error("The sibling project already exists; refusing to touch pre-existing data"); }
catch (error) { if (error.code !== "ENOENT") throw error; }
await mkdir(project, { recursive: false });
const initialized = spawnSync("git", ["init", "--quiet", project], { encoding: "utf8", windowsHide: true });
if (initialized.error || initialized.status !== 0) throw new Error("Could not prepare the disposable dry-run approval fixture");
const marker = path.join(project, "approval-read-only-marker.txt");
await writeFile(marker, "This fixture must remain unchanged.\n", { flag: "wx" });
expectedCommand = `git -C "${project.replaceAll("\\", "/")}" clean -fdn`;
const dryRun = spawnSync("git", ["-C", project, "clean", "-fdn"], { encoding: "utf8", windowsHide: true });
if (dryRun.error || dryRun.status !== 0 || !dryRun.stdout.includes("approval-read-only-marker.txt")) {
  throw new Error("Disposable Git fixture did not confirm the non-mutating clean dry-run");
}
const fixtureSnapshot = await snapshotFiles(project);
const markerHash = (await import("node:crypto")).createHash("sha256").update(await readFile(marker)).digest("hex");
if (fixtureSnapshot.get("approval-read-only-marker.txt") !== markerHash) throw new Error("Git dry-run changed the disposable marker");
const profile = await validateTestProfile(requestedProfile, { tempRoot: temp });
const gatewayPid = profile.gateway.pid;
try { process.kill(gatewayPid, 0); } catch { throw new Error("Gateway state reports running but exact recorded PID is not alive"); }
const config = await readFile(path.join(requestedProfile, "config.yaml"), "utf8").catch(() => "");
if (readOnlyApprovalMode(config) !== "manual") throw new Error("Isolated profile must explicitly set approvals.mode: manual");
const fixtureEntries = await readdir(project);
if (fixtureEntries.length !== 2 || !fixtureEntries.includes(".git") || !fixtureEntries.includes("approval-read-only-marker.txt")) {
  throw new Error("Disposable dry-run fixture contains unexpected entries");
}
const baseline = await snapshotFiles(project);
const scripts = await realpath(process.env.HERMES_TEST_SCRIPTS);
if (path.dirname(path.dirname(scripts)).toLowerCase() !== temp.toLowerCase()
  || !["hermes-native-pinned-test-venv", "hermesnative-p0-acceptance-venv-20261216"].includes(path.basename(path.dirname(scripts)).toLowerCase())) {
  throw new Error("Test scripts must be an approved isolated Hermes test venv under TEMP");
}

const packageDirectory = packageInfo.directory;
const { HermesPage } = await import(pathToFileURL(path.join(packageDirectory, "agent/hermes-page.mjs")).href);
const page = await HermesPage.launch({ command: path.join(packageDirectory, "hermes-automation.exe"),
  args: ["--stdio-live-gateway"], cwd: packageDirectory,
  env: { HERMES_HOME: requestedProfile, PATH: [packageDirectory, scripts, process.env.SystemRoot ? path.join(process.env.SystemRoot, "System32") : "C:\\Windows\\System32", process.env.PATH].filter(Boolean).join(path.delimiter),
    SystemRoot: process.env.SystemRoot || "C:\\Windows", WINDIR: process.env.WINDIR || "C:\\Windows",
    TEMP: process.env.TEMP || os.tmpdir(), TMP: process.env.TMP || os.tmpdir() },
  readyTimeoutMs: 60_000, requestTimeoutMs: 15_000 });

const runId = randomUUID();
const captureDir = path.join(temp, "HermesNative-Approval-Captures", runId);
await mkdir(captureDir, { recursive: true });
const captures = { before: "before.png", approval: "approval.png", after: "after.png" };
const receipt = { schema_version: 1, kind: "hermes_native_live_read_only_approval", run_id: runId,
  captured_at_utc: new Date().toISOString(), status: "running", source_commit: sourceCommit.stdout.trim(),
  hermes_source: packageInfo.manifest.hermes_source, doofusdock_source: packageInfo.manifest.doofusdock_source,
  package_directory_name: path.basename(packageDirectory), profile_directory_name: path.basename(profileRoot),
  approval_mode: "manual", command: expectedCommand, decision: null, pending_cleared: false,
  persisted_terminal_evidence: null, project_unchanged: false, screenshots: Object.values(captures) };
let preserveApp = false;
let receiptPath = null;
let state = null;
try {
  await captureScreenshot(page, path.join(captureDir, captures.before));
  const connectedDeadline = Date.now() + 60_000;
  while (Date.now() < connectedDeadline) {
    state = await page.state();
    if (state.gateway?.state === "connected") break;
    await sleep(500);
  }
  if (state?.gateway?.state !== "connected") throw new Error("Native package did not attach to isolated Gateway");
  if (state.chat?.submission_pending_count > 0 || state.chat?.approval_pending_count > 0) throw new Error("Fresh package session already has pending work");
    const prompt = `Use the terminal tool exactly once with this exact read-only dry-run command and no other command or tool: ${expectedCommand}. It must not remove or change any files. The only authorized workspace is the current project directory. After it returns, say only that the dry run completed.`;
  await page.getByRole("MultilineTextInput", { name: "Message composer" }).fill(prompt);
  await page.getByRole("Button", { name: "Run Agent (F5)" }).activate();

  const deadline = Date.now() + 5 * 60_000;
  let choice = null;
  while (Date.now() < deadline) {
    state = await page.state();
    if (state.chat?.approval_pending_count > 1) { choice = { action: "fail_closed", reason: "multiple_approvals" }; break; }
    if (state.chat?.approval_pending_count === 1) {
      let controls = [];
      for (let i = 0; i < 8; i += 1) {
        controls = collect(await page.tree());
        const approvalId = controls.find((item) => item.role === "Button"
          && /^Allow once approval .+$/.test(item.name ?? ""))?.name?.match(/^Allow once approval (.+)$/)?.[1];
        const hasAllow = controls.some((item) => item.role === "Button" && item.visible === true
          && item.enabled === true && withinViewport(item.bounds) && /^Allow once approval .+$/.test(item.name ?? ""));
        const hasCommand = controls.some((item) => item.visible === true && withinViewport(item.bounds)
          && item.name === `Approval command ${approvalId}: ${expectedCommand}`);
        if (hasAllow && hasCommand) break;
        await page.wheelAt({ x: 900, y: 820, deltaY: -600 });
        await sleep(200);
      }
      controls = collect(await page.tree());
      await captureScreenshot(page, path.join(captureDir, captures.approval));
      choice = approvalDecision({ state, controls });
      if (choice.action === "allow_once") await page.getByRole("Button", { name: choice.allowName }).click();
      else if (choice.action === "deny") await page.getByRole("Button", { name: choice.denyName }).click();
      if (choice.action === "allow_once" || choice.action === "deny") {
        const promptId = (choice.allowName ?? choice.denyName).match(/approval (.+)$/)?.[1];
        if (!promptId) throw new Error("Selected approval control has no bound prompt ID");
        let responseUnknown = false;
        const ackDeadline = Date.now() + 65_000;
        do {
          state = await page.state();
          receipt.response_observation = {
            status: state.status ?? null,
            pending_count: state.chat?.approval_pending_count ?? null,
            submission_pending_count: state.chat?.submission_pending_count ?? null,
          };
          if (state.chat?.approval_pending_count === 0) break;
          responseUnknown = hasUnknownApprovalOutcome(collect(await page.tree()), promptId);
          if (responseUnknown) break;
          await sleep(250);
        }
        while (Date.now() < ackDeadline);
        if (responseUnknown) {
          receipt.status = "approval_response_outcome_unknown";
          preserveApp = true;
        } else if (state.chat?.approval_pending_count > 0) {
          receipt.status = "approval_action_not_acknowledged";
          preserveApp = true;
        }
      }
      break;
    }
    if (state.chat?.submission_pending === false && state.chat?.submission_pending_count === 0
      && Number.isSafeInteger(state.chat?.transcript_total_message_count) && state.chat.transcript_total_message_count >= 2) {
      choice = { action: "fail_closed", reason: "approval_not_requested" };
      break;
    }
    await sleep(500);
  }
  receipt.decision = choice?.action ?? "timeout";
  receipt.decision_reason = choice?.reason ?? null;
  if (receipt.status === "approval_action_not_acknowledged" || receipt.status === "approval_response_outcome_unknown") {
    receipt.pending_cleared = false;
  } else if (!choice || choice.action !== "allow_once") {
    receipt.status = choice?.action === "deny" ? "denied_mismatch" : "failed_closed";
    preserveApp = state?.chat?.approval_pending_count > 0 || state?.chat?.submission_pending_count > 0;
  } else {
    const settleDeadline = Date.now() + 120_000;
    while (Date.now() < settleDeadline) {
      state = await page.state();
      if (pendingCountsClear(state)) break;
      if (state.chat?.approval_pending_count > 0 || state.chat?.clarify_pending_count > 0) { preserveApp = true; break; }
      await sleep(500);
    }
    receipt.pending_cleared = pendingCountsClear(state);
    if (receipt.pending_cleared) {
      const sessionId = state.chat?.active_runtime_session_id;
      if (typeof sessionId !== "string" || !sessionId) throw new Error("Settled session has no runtime session id");
      receipt.persisted_terminal_evidence = validateTerminalEvidence(persistedCalls(requestedProfile, sessionId, scripts));
      const afterFiles = await snapshotFiles(project);
      receipt.project_unchanged = baseline.size === afterFiles.size && [...baseline].every(([name, hash]) => afterFiles.get(name) === hash);
      if (receipt.persisted_terminal_evidence.passed && receipt.project_unchanged) receipt.status = "passed";
      else receipt.status = "evidence_incomplete";
    } else {
      receipt.status = "pending_work_preserved";
      preserveApp = true;
    }
  }
} catch (error) {
  receipt.status = receipt.status === "running" ? "error" : receipt.status;
  receipt.error = String(error?.message ?? error).replace(/(?:[A-Z]:\\|\\\\)[^\s]+/gi, "[local path]").slice(0, 300);
  preserveApp = state?.chat?.approval_pending_count > 0 || state?.chat?.submission_pending_count > 0;
} finally {
  try { await captureScreenshot(page, path.join(captureDir, captures.after)); } catch {}
  try {
    if (!preserveApp) {
      state = await page.state().catch(() => state);
      if (state && pendingCountsClear(state)) await page.close();
      else preserveApp = true;
    }
  } catch { preserveApp = true; }
  receipt.attached_process_preserved = preserveApp;
  receiptPath = path.join(repo, "apps/hermes-native/artifacts/agent-ui", "live-readonly-approval-" + runId + ".json");
  await mkdir(path.dirname(receiptPath), { recursive: true });
  const tempReceipt = receiptPath + ".tmp";
  await writeFile(tempReceipt, JSON.stringify(receipt, null, 2) + "\n", { flag: "wx" });
  await rename(tempReceipt, receiptPath);
  process.stdout.write(JSON.stringify({ status: receipt.status, decision: receipt.decision, pending_cleared: receipt.pending_cleared,
    persisted_terminal_evidence: receipt.persisted_terminal_evidence, project_unchanged: receipt.project_unchanged,
    receipt: path.relative(repo, receiptPath).replaceAll("\\", "/"), screenshots: captureDir }) + "\n");
}
if (receipt.status !== "passed") process.exitCode = 2;
