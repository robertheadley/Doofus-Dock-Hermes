import { mkdir, realpath, rename, writeFile } from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { performance } from "node:perf_hooks";

for (const key of ["HERMES_TEST_PROFILE", "HERMES_TEST_EXE", "HERMES_TEST_SCRIPTS", "CHEAPERINFERENCE_API_KEY"]) {
  if (!process.env[key]) throw new Error(key + " is required");
}
const temp = await realpath(process.env.TEMP);
const profile = await realpath(process.env.HERMES_TEST_PROFILE);
const scripts = await realpath(process.env.HERMES_TEST_SCRIPTS);
const root = path.dirname(profile);
if (path.dirname(root).toLowerCase() !== temp.toLowerCase()
  || !/^HermesNative-Delivery-Test-[A-Za-z0-9-]+$/i.test(path.basename(root))
  || path.basename(profile).toLowerCase() !== "gateway-profile"
  || !scripts.toLowerCase().startsWith((temp + path.sep).toLowerCase())) throw new Error("An isolated TEMP profile is required");
const { HermesPage } = await import(pathToFileURL(path.resolve("apps/hermes-native/agent/hermes-page.mjs")));
const env = Object.fromEntries(["PATH","SystemRoot","WINDIR","TEMP","TMP","USERPROFILE","LOCALAPPDATA","APPDATA","HOMEDRIVE","HOMEPATH","ProgramFiles","ProgramW6432"]
  .filter(k => process.env[k]).map(k => [k,process.env[k]]));
env.HERMES_HOME = profile;
env.PATH = scripts + path.delimiter + (env.PATH ?? "");
env.CHEAPERINFERENCE_API_KEY = process.env.CHEAPERINFERENCE_API_KEY;
const page = await HermesPage.launch({ command: await realpath(process.env.HERMES_TEST_EXE), args: ["--stdio-live-gateway"], env, readyTimeoutMs: 60000, requestTimeoutMs: 60000 });
const sleep = ms => new Promise(resolve => setTimeout(resolve,ms));
const walk = n => [n,...(n.children ?? []).flatMap(walk)];
const controls = async (name,role) => walk(await page.tree({filter:{name,role}})).filter(n => n.name === name && n.role === role);
const wait = async (check,label,timeout=60000) => {
  const deadline=Date.now()+timeout;
  do { const state=await page.state(); if (await check(state)) return state; await sleep(300); } while(Date.now()<deadline);
  throw new Error("Timed out waiting for " + label);
};
const activate = async name => {
  await wait(async()=> {const nodes=await controls(name,"Button");return nodes.length===1 && nodes[0].enabled;}, name);
  await page.getByRole("Button",{name}).activate();
};
const out=path.resolve("apps/hermes-native/artifacts/agent-ui");
await mkdir(out,{recursive:true});
const stamp=new Date().toISOString().replace(/[:.]/g,"-");
const receipt={schema_version:1,kind:"hermes_native_streaming_ui_edit",started_at:stamp,outcome:"failed",stages:[],timings_ms:{},
  timing_method:"Elapsed UI activation to observed native state in an off-screen app; includes polling and protocol overhead."};
try {
  const ready=await wait(s=>s.gateway?.state==="connected" && s.chat?.new_chat_model_selection?.status==="ready","isolated Gateway");
  if (ready.route_title!=="New session" || ready.chat?.transcript_total_message_count!==0) throw new Error("Expected a fresh session");
  const request = "Use compact spacing of 6 pixels and widget radius of 8 pixels. Keep the Task Manager visible. Prepare a reviewable appearance proposal.";
  if (process.env.HERMES_TEST_CHAT_UI_COMMANDS === "1") {
    receipt.entry_point = "chat_command";
    await page.getByRole("MultilineTextInput",{name:"Message composer"}).fill("/doofus-ui " + request);
  } else {
    receipt.entry_point = "workspace_panel";
    await page.getByRole("DisclosureTriangle",{name:"Workspace UI editing"}).activate();
    await page.getByRole("MultilineTextInput",{name:"Workspace UI edit request"}).fill(request);
    await activate("Prepare workspace UI edit");
    await wait(s=>/Workspace UI edit added to the chat draft/.test(s.status ?? ""),"prepared draft");
  }
  await activate("Run Agent (F5)");
  const offered=await wait(async s=>{
    receipt.proposal_observation = { status: String(s.status ?? "").slice(0,160),
      message_count: s.chat?.transcript_total_message_count ?? null,
      can_stop: s.chat?.can_stop ?? null, pending: s.chat?.submission_pending_count ?? null,
      preview_count: (await controls("Preview UI patch","Button")).length };
    return (s.chat?.transcript_total_message_count ?? 0)>=2 && receipt.proposal_observation.preview_count===1;
  },"model proposal",180000);
  const owner=offered.chat?.active_runtime_session_id;
  if (!owner) throw new Error("Proposal has no active session owner");
  receipt.session_id=owner;receipt.stages.push("model_proposal");
  await page.getByRole("MultilineTextInput",{name:"Message composer"}).fill("Begin with the exact marker STREAMCHECK. Then write a detailed numbered explanation of how a compiler parses expressions, checks types, and generates code. Include at least 60 short numbered points. Use no tools.");
  const sendStarted=performance.now();
  await activate("Send");
  const streamObservation = { samples: 0, stoppable_samples: 0, marker_samples: 0, transitions: [] };
  receipt.stream_observation = streamObservation;
  const streaming=await wait(async s=>{
    streamObservation.samples += 1;
    const observation = { can_stop: s.chat?.can_stop ?? null, same_owner: s.chat?.active_runtime_session_id === owner,
      pending: s.chat?.submission_pending_count ?? null, uncertain: s.chat?.submission_uncertain ?? null,
      status: String(s.status ?? "").slice(0, 160) };
    if (JSON.stringify(streamObservation.transitions.at(-1)) !== JSON.stringify(observation)
      && streamObservation.transitions.length < 30) streamObservation.transitions.push(observation);
    if (s.chat?.can_stop !== true || s.chat?.active_runtime_session_id !== owner) return false;
    streamObservation.stoppable_samples += 1;
    const nodes = walk(await page.tree({filter:{contains:"STREAMCHECK"}}));
    const marker = nodes.some(n => n.role !== "Window" && [n.name, n.value].some(
      text => typeof text === "string" && text.includes("STREAMCHECK") && !text.includes("Begin with")
    ));
    if (marker) streamObservation.marker_samples += 1;
    return marker;
  },"visible streamed answer",120000);
  receipt.timings_ms.send_to_visible_marker=performance.now()-sendStarted;
  receipt.stages.push("stream_observed");
  await page.getByRole("MultilineTextInput",{name:"Message composer"}).fill("Unsent draft preserved during UI edit");
  const previewStarted=performance.now();
  await activate("Preview UI patch");
  const preview=await wait(s=>/UI patch preview active/.test(s.status ?? ""),"preview",10000);
  if (!preview.chat?.can_stop || preview.chat.active_runtime_session_id!==owner) throw new Error("Stream ended or owner changed during preview");
  receipt.timings_ms.preview_to_state=performance.now()-previewStarted;
  receipt.stages.push("preview_while_streaming");
  const applyStarted=performance.now();
  await activate("Apply UI patch");
  const applied=await wait(s=>/UI patch applied · revision/.test(s.status ?? ""),"apply",10000);
  if (!applied.chat?.can_stop || applied.chat.active_runtime_session_id!==owner) throw new Error("Stream ended or owner changed during apply");
  const draft=walk(await page.tree({filter:{name:"Message composer",role:"MultilineTextInput"}})).find(n=>n.role==="MultilineTextInput" && n.name==="Message composer");
  if (!(draft?.value ?? "").includes("Unsent draft preserved")) throw new Error("Unsent draft was not preserved");
  receipt.timings_ms.apply_to_state=performance.now()-applyStarted;
  receipt.stages.push("apply_while_streaming","draft_preserved","same_session");
  const stopStarted=performance.now();
  await activate("Stop response");
  await wait(s=>!s.chat?.can_stop && (s.chat?.submission_pending_count ?? 0)===0,"stop acknowledgement",120000);
  receipt.timings_ms.stop_to_acknowledgement=performance.now()-stopStarted;
  receipt.stages.push("stop_acknowledged");
  receipt.outcome="verified_in_disposable_profile";
} catch(error) { receipt.error=String(error?.message ?? error).slice(0,300); }
finally {
  try { await page.close(); } catch {}
  receipt.finished_at=new Date().toISOString();
  const dest=path.join(out,"live-streaming-ui-edit-"+stamp+".json"),tmp=dest+".tmp";
  await writeFile(tmp,JSON.stringify(receipt,null,2)+"\n",{flag:"wx"});
  await rename(tmp,dest);
  process.stdout.write(JSON.stringify({outcome:receipt.outcome,stages:receipt.stages,error:receipt.error,receipt:path.relative(".",dest).replaceAll("\\","/")})+"\n");
  if(receipt.outcome!=="verified_in_disposable_profile")process.exitCode=1;
}
