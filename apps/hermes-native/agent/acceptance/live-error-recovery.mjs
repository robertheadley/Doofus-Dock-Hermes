import { open, realpath } from "node:fs/promises";
import path from "node:path";
import { HermesPage } from "../hermes-page.mjs";

const required = ["HERMES_TEST_PROFILE", "HERMES_TEST_EXE", "HERMES_TEST_SCRIPTS", "HERMES_TEST_RECOVERY_GATE"];
for (const key of required) if (!process.env[key]) throw new Error(key + " is required");
const temp = await realpath(process.env.TEMP);
const profile = await realpath(process.env.HERMES_TEST_PROFILE);
const root = path.dirname(profile);
const scripts = await realpath(process.env.HERMES_TEST_SCRIPTS);
const gate = path.resolve(process.env.HERMES_TEST_RECOVERY_GATE);
if (path.dirname(root).toLowerCase() !== temp.toLowerCase()
  || !/^HermesNative-Delivery-Test-[A-Za-z0-9-]+$/i.test(path.basename(root))
  || path.basename(profile).toLowerCase() !== "gateway-profile"
  || path.dirname(gate).toLowerCase() !== root.toLowerCase()
  || path.basename(gate) !== "provider-ready"
  || !scripts.toLowerCase().startsWith((temp + path.sep).toLowerCase())) {
  throw new Error("A dedicated isolated TEMP profile and gate are required");
}
const env = Object.fromEntries(["PATH","SystemRoot","WINDIR","TEMP","TMP","USERPROFILE","LOCALAPPDATA",
  "APPDATA","HOMEDRIVE","HOMEPATH","ProgramFiles","ProgramW6432"].filter(k => process.env[k]).map(k => [k,process.env[k]]));
env.HERMES_HOME = profile;
env.PATH = scripts + path.delimiter + (env.PATH ?? "");
const page = await HermesPage.launch({ command: await realpath(process.env.HERMES_TEST_EXE),
  args: ["--stdio-live-gateway"], env, readyTimeoutMs: 60000 });
const sleep = ms => new Promise(resolve => setTimeout(resolve, ms));
const walk = node => [node, ...(node.children ?? []).flatMap(walk)];
const controls = async (name, role) => walk(await page.tree({ filter: { name, role } }))
  .filter(node => node.name === name && node.role === role);
const wait = async (check, label, timeout = 90000) => {
  const deadline = Date.now() + timeout;
  do {
    const state = await page.state();
    if (await check(state)) return state;
    await sleep(400);
  } while (Date.now() < deadline);
  throw new Error("Timed out waiting for " + label);
};
const receipt = { outcome: "failed", stages: [] };
try {
  await wait(s => s.gateway?.state === "connected" && s.chat?.new_chat_model_selection?.status === "ready", "Gateway");
  const prompt = "Reply with the word RECOVERY followed by the sum of 2 and 2. Use no tools.";
  await page.getByRole("MultilineTextInput", { name: "Message composer" }).fill(prompt);
  await wait(async () => { const rows = await controls("Send", "Button"); return rows.length === 1 && rows[0].enabled; }, "Send");
  await page.getByRole("Button", { name: "Send" }).activate();
  const failed = await wait(async () => {
    const rows = await controls("Retry failed message", "Button");
    return rows.length === 1 && rows[0].enabled;
  }, "retryable provider failure", 30000);
  const owner = failed.chat?.active_runtime_session_id;
  if (!owner) throw new Error("Failed turn has no session owner");
  receipt.stages.push("retryable_failure_visible");
  const handle = await open(gate, "wx");
  await handle.close();
  await page.getByRole("Button", { name: "Retry failed message" }).activate();
  await wait(async s => {
    if (s.chat?.active_runtime_session_id !== owner) throw new Error("Session owner changed on retry");
    const tree = walk(await page.tree({ filter: { contains: "RECOVERY" } }));
    return tree.some(n => n.role !== "Window" && [n.name, n.value].some(t =>
      typeof t === "string" && /RECOVERY\s+4\b/i.test(t) && !t.includes(prompt)));
  }, "real provider response after retry", 180000);
  receipt.stages.push("same_session_retry", "provider_response_visible");
  receipt.outcome = "recovered_same_session";
} catch (error) {
  receipt.error = String(error?.message ?? error).slice(0, 250);
  try {
    const state = await page.state();
    receipt.diagnostics = { status: String(state.status ?? "").slice(0, 240),
      chat: { active_runtime_session_id: state.chat?.active_runtime_session_id,
        submission_pending_count: state.chat?.submission_pending_count,
        can_stop: state.chat?.can_stop, transcript_total_message_count: state.chat?.transcript_total_message_count },
      controls: walk(await page.tree({ filter: { contains: "Retry" } })).filter(n => n.role === "Button")
        .map(n => ({ name: n.name, enabled: n.enabled })).slice(0, 12) };
  } catch {}
} finally {
  try { await page.close(); } catch {}
  process.stdout.write(JSON.stringify(receipt) + "\n");
  if (receipt.outcome !== "recovered_same_session") process.exitCode = 1;
}
