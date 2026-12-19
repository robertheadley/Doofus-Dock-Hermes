import { realpath } from "node:fs/promises";
import path from "node:path";
import { HermesPage } from "../hermes-page.mjs";

for (const key of ["DOOFUS_TEST_ENDPOINT", "DOOFUS_TEST_SCOPE", "DOOFUS_TEST_CREDENTIAL",
  "DOOFUS_TEST_PROJECT", "HERMES_TEST_EXE"]) {
  if (!process.env[key]) throw new Error("Missing isolated task panel input");
}
const endpoint = new URL(process.env.DOOFUS_TEST_ENDPOINT);
if (endpoint.protocol !== "http:" || endpoint.hostname !== "127.0.0.1" || endpoint.pathname !== "/mcp")
  throw new Error("A loopback fixture endpoint is required");
const project = await realpath(process.env.DOOFUS_TEST_PROJECT);
if (!path.basename(project).startsWith("fixture-project") ||
    !path.dirname(project).startsWith(process.env.TEMP))
  throw new Error("A temporary fixture project is required");
const env = Object.fromEntries(["PATH", "SystemRoot", "WINDIR", "TEMP", "TMP", "USERPROFILE",
  "LOCALAPPDATA", "APPDATA", "HOMEDRIVE", "HOMEPATH", "ProgramFiles", "ProgramW6432"]
  .filter(k => process.env[k]).map(k => [k, process.env[k]]));
const page = await HermesPage.launch({command: await realpath(process.env.HERMES_TEST_EXE),
  args: ["--stdio"], env, readyTimeoutMs: 60000, requestTimeoutMs: 15000});
const receipt = {outcome: "failed", stages: []};
const walk = n => [n, ...(n.children ?? []).flatMap(walk)];
const nodes = async (query) => walk(await page.tree({filter: query}));
const wait = async (check, label, ms = 30000) => {
  const deadline = Date.now() + ms;
  do {
    // Pump the headless UI so asynchronous bridge results reach the rendered tree.
    await page.state();
    const result = await check();
    if (result) return result;
    await new Promise(r => setTimeout(r, 500));
  } while (Date.now() < deadline);
  throw new Error("Timed out at " + label);
};
const button = async (name, ms) => {
  await wait(async () => {
    const rows = (await nodes({name, role: "Button"})).filter(n => n.name === name && n.enabled);
    return rows.length === 1;
  }, name, ms);
  await page.getByRole("Button", {name}).activate();
};
const fill = async (role, name, text) => {
  await wait(async () => (await nodes({name, role})).some(n => n.name === name && n.enabled), name);
  await page.getByRole(role, {name}).fill(text);
};
let planReadUnavailableSince;
const label = async (needle, ms) => wait(async () => {
  if (needle === "Plan awaiting acceptance") {
    const errors = (await nodes({contains: "Plan unavailable"})).filter(n => n.role === "Label");
    const detail = errors.flatMap(n => [n.name, n.value, n.description]).find(text => typeof text === "string" && text.includes("Plan unavailable"));
    // The panel refreshes read-only state every 15 seconds. Allow two refreshes
    // for a transient unavailable response without resubmitting the mutation.
    if (detail) {
      receipt.last_plan_read_error = detail.slice(0, 200);
      if (!detail.includes("state_unavailable")) throw new Error("Plan read failed: " + detail.slice(0, 160));
      planReadUnavailableSince ??= Date.now();
      if (Date.now() - planReadUnavailableSince >= 45000)
        throw new Error("Plan read remained unavailable after read-only refreshes");
    } else {
      planReadUnavailableSince = undefined;
    }
  }
  const rows = await nodes({contains: needle});
  return rows.flatMap(n => [n.name, n.value, n.description])
    .find(text => typeof text === "string" && text.includes(needle));
}, needle, ms);
const commandReceipt = async () => {
  const text = await label("Service accepted the command", 120000);
  const match = /task ([A-Za-z0-9._:-]+) · run ([A-Za-z0-9._:-]+) · plan ([A-Za-z0-9._:-]+)/.exec(text);
  if (!match) throw new Error("Service receipt identity unavailable");
  return {task: match[1], run: match[2], plan: match[3]};
};
try {
  await page.getByRole("DisclosureTriangle", {name: "Hermes-Doofus task connection"}).click();
  await fill("TextInput", "Local MCP endpoint", endpoint.href);
  await fill("TextInput", "Project scope ID", process.env.DOOFUS_TEST_SCOPE);
  const credential = page.getByRole("PasswordInput", {name: "Bridge credential (this session only)"});
  await credential.click();
  await credential.type(process.env.DOOFUS_TEST_CREDENTIAL);
  await button("Connect task reader");
  await wait(async () => (await nodes({name: "Task and plan actions"})).some(n => n.name === "Task and plan actions"), "task actions");
  await page.getByRole("DisclosureTriangle", {name: "Task and plan actions"}).click();
  await fill("TextInput", "Absolute local project root", project);
  await fill("MultilineTextInput", "Complete task request",
    "Inspect README.md and report the heading it contains. Do not modify files.");
  await button("Review task submission");
  await button("Confirm service action");
  receipt.stages.push("submission_confirm_clicked");
  const submitted = await commandReceipt();
  receipt.task_id = submitted.task;
  receipt.stages.push("submitted");
  await button("Review plan creation", 120000);
  await button("Confirm service action");
  receipt.stages.push("plan_requested");
  await label("Plan awaiting acceptance", 480000);
  await button("Review plan acceptance");
  await button("Confirm service action");
  await label("Plan accepted", 30000);
  await button("Review plan execution");
  await button("Confirm service action");
  await wait(async () => (await nodes({contains: "Service accepted the command"}))
    .some(n => [n.name,n.value,n.description].some(text => typeof text === "string" && /run (?!none)[A-Za-z0-9._:-]+ · plan /.test(text))), "execution receipt", 120000);
  const executed = await commandReceipt();
  if (executed.task !== submitted.task) throw new Error("Task identity changed");
  receipt.run_id = executed.run;
  receipt.plan_id = executed.plan;
  receipt.stages.push("plan_created", "plan_reviewed_accepted", "execution_admitted");
  receipt.outcome = "passed";
} catch (error) {
  receipt.error = String(error?.message ?? "Task panel failure").slice(0, 200);
  receipt.diagnostics = {};
  for (const query of [{name:"Review service action"},{name:"Confirm service action"},
    {contains:"Command outcome"},{contains:"Service accepted"},{contains:"Service refused"},
    {contains:"Hermes-Doofus refused"},{contains:"Invalid"},{contains:"unavailable"},
    {contains:"Review task submission"},{contains:"Command ID"}]) {
    try {
      receipt.diagnostics[JSON.stringify(query)] = (await nodes(query))
        .filter(n => n.role !== "PasswordInput" && n.role !== "TextRun")
        .slice(0, 3).map(n => ({role:n.role, text:String(n.name ?? n.value ?? "").replaceAll(process.env.DOOFUS_TEST_CREDENTIAL,"[redacted]").slice(0,160), enabled:n.enabled}));
    } catch {}
  }
  receipt.diagnostics.events = await page.events().then(x => (x.events ?? []).slice(-8)
    .map(e => ({method:e.method, outcome:e.outcome}))).catch(() => []);
} finally {
  try { await page.close(); } catch {}
  process.stdout.write(JSON.stringify(receipt) + "\n");
  if (receipt.outcome !== "passed") process.exitCode = 1;
}
