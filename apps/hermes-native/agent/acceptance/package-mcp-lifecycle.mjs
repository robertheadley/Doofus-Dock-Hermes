import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdir, mkdtemp, readFile, realpath, writeFile, rename } from "node:fs/promises";
import path from "node:path";
import { tmpdir } from "node:os";
import { fileURLToPath, pathToFileURL } from "node:url";

const repo = fileURLToPath(new URL("../../../../", import.meta.url));
const packageValue = process.env.HERMES_PACKAGE_DIR;
const scriptsValue = process.env.HERMES_TEST_SCRIPTS;
assert.ok(packageValue, "Set HERMES_PACKAGE_DIR to a fresh TEMP-only package.");
assert.ok(scriptsValue, "Set HERMES_TEST_SCRIPTS to the pinned Hermes test Scripts directory.");
assert.equal(process.platform, "win32", "This acceptance requires Windows.");

const packageDirectory = await realpath(path.resolve(packageValue));
const scripts = await realpath(path.resolve(scriptsValue));
const tempRoot = await realpath(process.env.TEMP || process.env.TMP || tmpdir());
const relativePackage = path.relative(tempRoot, packageDirectory);
assert.ok(relativePackage && relativePackage !== ".." && !relativePackage.startsWith(".." + path.sep) && !path.isAbsolute(relativePackage), "Package must be inside TEMP.");
assert.match(path.basename(packageDirectory), /^HermesNative-Package-Acceptance-[A-Za-z0-9-]+$/, "Package must use the acceptance prefix.");
assert.equal(scripts.toLowerCase(), path.join(tempRoot, "hermes-native-pinned-test-venv", "Scripts").toLowerCase(), "Only the pinned Hermes test CLI may be used.");

const packageManifest = JSON.parse(await readFile(path.join(packageDirectory, "PACKAGE.json"), "utf8"));
const sourceCommit = execFileSync("git", ["-C", repo, "rev-parse", "HEAD"], { encoding: "utf8" }).trim();
const cargo = await readFile(path.join(repo, "apps", "hermes-native", "Cargo.toml"), "utf8");
const pins = [...new Set([...cargo.matchAll(/doofusdock-[\w-]+\s*=\s*\{[^}]*rev\s*=\s*"([0-9a-f]{40})"/g)].map((row) => row[1]))];
assert.equal(pins.length, 1, "Expected exactly one DoofusDock pin.");
assert.equal(packageManifest.source_commit, sourceCommit, "Package commit does not match this checkout.");
assert.equal(packageManifest.hermes_source, "8783054ef6cbafd86f10892241436862c1171a66", "Hermes source pin mismatch.");
assert.equal(packageManifest.doofusdock_source, pins[0], "DoofusDock pin mismatch.");
assert.equal(packageManifest.excludes_user_profiles_and_credentials, true, "Package must exclude profiles and credentials.");

const packageFiles = [];
for (const item of packageManifest.files ?? []) {
  assert.ok(typeof item.path === "string" && !path.isAbsolute(item.path) && !item.path.split(/[\\/]/).includes(".."), "Unsafe package path.");
  const target = path.resolve(packageDirectory, item.path);
  assert.ok(target.startsWith(packageDirectory + path.sep), "Package payload escaped its directory.");
  const bytes = await readFile(target);
  const sha256 = createHash("sha256").update(bytes).digest("hex");
  assert.equal(bytes.byteLength, item.length, "Payload length mismatch: " + item.path);
  assert.equal(sha256, item.sha256, "Payload digest mismatch: " + item.path);
  packageFiles.push({ path: item.path, length: bytes.byteLength, sha256 });
}
assert.ok(packageFiles.length > 0, "Package file list is empty.");

const safeEnv = Object.fromEntries(Object.entries(process.env)
  .filter(([name]) => !/(?:API[_-]?KEY|TOKEN|SECRET|CREDENTIAL)/i.test(name)));
const runRoot = await mkdtemp(path.join(tempRoot, "HermesNative-MCP-Lifecycle-"));
const profile = path.join(runRoot, "gateway-profile");
const fixture = path.join(runRoot, "mcp-fixture.py");
await mkdir(profile, { recursive: false });
await writeFile(fixture, [
  "import json, sys",
  "",
  "def send(value):",
  "    sys.stdout.write(json.dumps(value, separators=(',', ':')) + chr(10))",
  "    sys.stdout.flush()",
  "",
  "for line in sys.stdin:",
  "    request = json.loads(line)",
  "    method = request.get('method')",
  "    request_id = request.get('id')",
  "    if request_id is None:",
  "        continue",
  "    if method == 'initialize':",
  "        result = {'protocolVersion':'2024-11-05','capabilities':{'tools':{}},'serverInfo':{'name':'mcp-lifecycle-fixture','version':'1.0'}}",
  "    elif method == 'tools/list':",
  "        result = {'tools':[{'name':'probe_ping','description':'Lifecycle acceptance probe','inputSchema':{'type':'object','properties':{}}}]}",
  "    elif method == 'tools/call':",
  "        result = {'content':[{'type':'text','text':'MCP_LIFECYCLE_OK'}],'isError':False}",
  "    elif method == 'ping':",
  "        result = {}",
  "    else:",
  "        send({'jsonrpc':'2.0','id':request_id,'error':{'code':-32601,'message':'Method not found'}})",
  "        continue",
  "    send({'jsonrpc':'2.0','id':request_id,'result':result})",
  "",
].join("\n"), "utf8", { flag: "wx" });

const receipt = {
  schema_version: 1,
  kind: "hermes_native_portable_package_mcp_lifecycle",
  captured_at_utc: new Date().toISOString(),
  status: "running",
  source_commit: sourceCommit,
  hermes_source: packageManifest.hermes_source,
  doofusdock_source: packageManifest.doofusdock_source,
  package_directory_name: path.basename(packageDirectory),
  package_files: packageFiles,
  scenario: "add → test tool discovery → confirm removal → stop → relaunch → verify removed state",
  provider_calls: 0,
  screenshots: [],
  stages: [],
  limitations: ["Isolated local package and synthetic stdio MCP server; no provider request or installed Hermes profile."],
};

const python = path.join(scripts, "python.exe");
const gatewayCli = path.join(scripts, "hermes.exe");
assert.equal((await realpath(python)).toLowerCase(), path.join(scripts, "python.exe").toLowerCase());
assert.equal((await realpath(gatewayCli)).toLowerCase(), path.join(scripts, "hermes.exe").toLowerCase());
const childEnv = {
  ...safeEnv,
  HERMES_HOME: profile,
  TEMP: tempRoot,
  TMP: tempRoot,
  PATH: scripts + path.delimiter + (process.env.PATH ?? ""),
};
const { HermesPage } = await import(pathToFileURL(path.join(packageDirectory, "agent", "hermes-page.mjs")).href);
const artifacts = path.join(repo, "apps", "hermes-native", "artifacts", "agent-ui");
await mkdir(artifacts, { recursive: true });
const stamp = receipt.captured_at_utc.replace(/[:.]/g, "-");
let page;
let failed = false;
let stopped = 0;

async function waitFor(predicate, timeoutMs, message) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    const value = await predicate();
    if (value) return value;
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
  throw new Error(message);
}

async function waitConnectors() {
  return waitFor(async () => {
    const state = await page.state();
    return state.capabilities?.connectors_available === true
      && state.capabilities?.connectors_pending === false
      && state.capabilities?.mcp_servers_pending === false
      ? state : null;
  }, 30_000, "Gateway connectors did not finish loading.");
}

async function openManagement() {
  await page.getByRole("Button", { name: "Capabilities" }).click();
  await page.getByRole("Button", { name: "Connectors" }).click();
  await waitConnectors();
  await page.getByRole("Button", { name: "MCP server management" }).click();
  await page.getByRole("Button", { name: "Add MCP server" }).waitFor({ timeoutMs: 5_000 });
}

async function screenshot(stage) {
  const name = "mcp-lifecycle-" + stage + "-" + stamp + ".png";
  await page.screenshot(name);
  receipt.screenshots.push(name);
}

async function launch() {
  page = await HermesPage.launch({
    command: path.join(packageDirectory, "hermes-automation.exe"),
    args: ["--stdio-live-gateway"],
    cwd: packageDirectory,
    env: childEnv,
    readyTimeoutMs: 30_000,
    requestTimeoutMs: 12_000,
  });
}

async function stopGatewayIfRunning(required = false) {
  const statePath = path.join(profile, "gateway_state.json");
  let state;
  try { state = JSON.parse(await readFile(statePath, "utf8")); }
  catch {
    if (required) throw new Error("Expected disposable Gateway state file is missing.");
    return;
  }
  assert.equal(path.resolve(state.hermes_home).toLowerCase(), path.resolve(profile).toLowerCase(), "Refusing to stop a Gateway for a different profile.");
  if (state.gateway_state === "stopped") {
    if (required) throw new Error("Expected disposable Gateway was already stopped before shutdown acceptance.");
    return;
  }
  assert.equal(state.active_agents, 0, "Refusing to stop a Gateway with active agents.");
  const pid = Number(state.pid);
  assert.ok(Number.isSafeInteger(pid) && pid > 0, "Gateway process ID is invalid.");
  const stop = spawnSync(gatewayCli, ["gateway", "stop"], { env: childEnv, cwd: packageDirectory, encoding: "utf8", windowsHide: true, timeout: 20_000 });
  assert.equal(stop.status, 0, "Pinned Hermes CLI failed to stop the isolated Gateway.");
  await waitFor(async () => {
    try { return JSON.parse(await readFile(statePath, "utf8")).gateway_state === "stopped"; }
    catch { return false; }
  }, 20_000, "Gateway did not report stopped.");
  const processCheck = spawnSync("tasklist", ["/FI", "PID eq " + pid, "/FO", "CSV", "/NH"], { encoding: "utf8", windowsHide: true, timeout: 5_000 });
  assert.equal(processCheck.status, 0, "Could not check Gateway process state.");
  assert.ok(!processCheck.stdout.includes('"' + pid + '"'), "Gateway PID remains after stop.");
  stopped += 1;
  receipt.stages.push({ id: "gateway_stop_" + stopped, state: "stopped", active_agents: 0, process_absent: true });
}

async function closePage() {
  if (page && !page.closed) await page.close();
  page = undefined;
}

try {
  await launch();
  await openManagement();
  await page.getByRole("Button", { name: "Add MCP server" }).click();
  await page.getByRole("CheckBox", { name: "Show argument, environment, URL, and header values" }).click();
  await page.getByRole("TextInput", { name: "MCP server name" }).fill("par0263-mcp-lifecycle");
  await page.getByRole("TextInput", { name: "MCP server command" }).fill(python);
  await page.getByRole("MultilineTextInput", { name: "MCP server arguments" }).fill(fixture);
  await page.getByRole("TextInput", { name: "MCP server working directory" }).fill(runRoot);
  await screenshot("add-form");

  await page.getByRole("Button", { name: "Save server" }).click();
  const testButton = page.getByRole("Button", { name: "Test MCP server par0263-mcp-lifecycle" });
  await testButton.waitFor({ timeoutMs: 5_000 });
  receipt.stages.push({ id: "add", state: "saved", server_name: "par0263-mcp-lifecycle" });
  const gatewayAgentLog = path.join(profile, "logs", "agent.log");
  await waitFor(async () => {
    try {
      return (await readFile(gatewayAgentLog, "utf8")).includes("registered 1 tool(s): mcp__par0263_mcp_lifecycle__probe_ping");
    } catch { return false; }
  }, 90_000, "Cold Gateway did not register the synthetic probe_ping tool.");
  receipt.stages.push({ id: "gateway_tool_discovery", state: "registered", tool_name: "probe_ping", tool_count: 1 });
  await testButton.click();
  await waitFor(async () => {
    const state = await page.state();
    const tree = await page.tree();
    const text = JSON.stringify(tree);
    return state.status.includes("MCP server par0263-mcp-lifecycle connected")
      && text.includes("Connection succeeded") && text.includes("probe_ping");
  }, 70_000, "MCP connection test did not report the already-registered synthetic probe_ping tool within the Gateway's 60-second request bound.");
  assert.equal((await page.state()).capabilities?.mcp_servers_count, 1, "Expected one configured MCP server.");
  await screenshot("test-success");
  receipt.stages.push({ id: "test", state: "connected", tool_name: "probe_ping", tool_count: 1 });

  await page.getByRole("Button", { name: "Remove MCP server par0263-mcp-lifecycle" }).click();
  const confirm = page.getByRole("Button", { name: "Confirm MCP server removal: par0263-mcp-lifecycle" });
  await confirm.waitFor({ timeoutMs: 5_000 });
  await screenshot("remove-confirmation");
  await confirm.click();
  await waitFor(async () => (await page.state()).capabilities?.mcp_servers_count === 0, 20_000, "Confirmed MCP server removal did not clear the Gateway inventory.");
  await waitFor(async () => JSON.stringify(await page.tree()).includes("No MCP servers configured"), 5_000, "The empty MCP state was not rendered.");
  await screenshot("removed");
  receipt.stages.push({ id: "remove", state: "confirmed_and_absent", configured_servers: 0 });

  await closePage();
  await stopGatewayIfRunning(true);
  await launch();
  await openManagement();
  const restarted = await waitConnectors();
  assert.equal(restarted.capabilities?.mcp_servers_count, 0, "Removed server returned after package/Gateway restart.");
  await waitFor(async () => JSON.stringify(await page.tree()).includes("No MCP servers configured"), 10_000, "Restarted UI did not show an empty MCP inventory.");
  await screenshot("restart-empty");
  receipt.stages.push({ id: "restart_recovery", state: "removed_server_stays_absent", configured_servers: 0 });
  await closePage();
  await stopGatewayIfRunning(true);
  receipt.status = "passed";
} catch (error) {
  failed = true;
  receipt.status = "failed";
  receipt.error = error instanceof Error ? (error.name + ": " + error.message).replaceAll(runRoot, "<isolated-profile>") : "Unknown acceptance failure";
  if (page && !page.closed) {
    try {
      await screenshot("failure");
      const failedState = await page.state();
      receipt.ui_status = failedState.status;
      receipt.mcp_servers_count = failedState.capabilities?.mcp_servers_count;
      receipt.mcp_servers_pending = failedState.capabilities?.mcp_servers_pending;
      const failedTree = await page.tree();
      const flatten = (node) => [node, ...(node.children ?? []).flatMap(flatten)];
      receipt.ui_diagnostics = flatten(failedTree)
        .filter((node) => node.role === "Label" && /Connection succeeded|Connection failed|Testing connection|probe_ping|MCP servers ·/i.test(String(node.value)))
        .map((node) => ({ role: node.role, value: node.value }));
    } catch (diagnosticError) {
      receipt.diagnostic_error = diagnosticError instanceof Error ? diagnosticError.name : "Unknown diagnostic error";
    }
  }
} finally {
  try { await closePage(); }
  catch (error) {
    failed = true;
    receipt.status = "failed";
    receipt.error = (receipt.error ?? "") + "; app close failed: " + (error instanceof Error ? error.name : "unknown");
  }
  try { await stopGatewayIfRunning(); }
  catch (error) {
    failed = true;
    receipt.status = "failed";
    receipt.error = (receipt.error ?? "") + "; Gateway stop failed: " + (error instanceof Error ? error.name : "unknown");
  }
}

receipt.gateway_stops = stopped;
const output = path.join(artifacts, "portable-mcp-lifecycle-" + sourceCommit.slice(0, 8) + "-" + stamp + ".json");
const temporary = output + ".tmp-" + process.pid;
await writeFile(temporary, JSON.stringify(receipt, null, 2) + "\n", { flag: "wx" });
JSON.parse(await readFile(temporary, "utf8"));
await rename(temporary, output);
process.stdout.write(JSON.stringify({
  status: receipt.status,
  source_commit: sourceCommit,
  doofusdock_source: packageManifest.doofusdock_source,
  mcp_tool: "probe_ping",
  screenshot_count: receipt.screenshots.length,
  gateway_stops: stopped,
  receipt: path.basename(output),
}) + "\n");
if (failed) process.exitCode = 1;
