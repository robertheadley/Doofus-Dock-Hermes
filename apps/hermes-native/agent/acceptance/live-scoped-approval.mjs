import { realpath } from "node:fs/promises";
import path from "node:path";
import { HermesPage } from "../hermes-page.mjs";

for (const key of ["HERMES_TEST_PROFILE", "HERMES_TEST_EXE", "HERMES_TEST_SCRIPTS", "HERMES_P0_READ_FIXTURE"]) {
  if (!process.env[key]) throw new Error(key + " required");
}
const temp = await realpath(process.env.TEMP);
const profile = await realpath(process.env.HERMES_TEST_PROFILE);
const root = path.dirname(profile);
const fixture = await realpath(process.env.HERMES_P0_READ_FIXTURE);
const scripts = await realpath(process.env.HERMES_TEST_SCRIPTS);
if (path.dirname(root).toLowerCase() !== temp.toLowerCase() || path.basename(profile) !== "gateway-profile"
  || !/^HermesNative-Delivery-Test-[A-Za-z0-9-]+$/i.test(path.basename(root))
  || path.dirname(fixture).toLowerCase() !== root.toLowerCase()
  || !scripts.toLowerCase().startsWith((temp + path.sep).toLowerCase())) throw new Error("Isolated fixture required");
const env = Object.fromEntries(["PATH","SystemRoot","WINDIR","TEMP","TMP","USERPROFILE","LOCALAPPDATA","APPDATA",
  "HOMEDRIVE","HOMEPATH","ProgramFiles","ProgramW6432"].filter(k=>process.env[k]).map(k=>[k,process.env[k]]));
env.HERMES_HOME=profile;
env.PATH=scripts+path.delimiter+(env.PATH ?? "");
const page=await HermesPage.launch({command:await realpath(process.env.HERMES_TEST_EXE),args:["--stdio-live-gateway"],env,readyTimeoutMs:60000});
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const walk=n=>[n,...(n.children??[]).flatMap(walk)];
const controls=async(name,role)=>walk(await page.tree({filter:{name,role}})).filter(n=>n.name===name&&n.role===role);
const wait=async(check,label,ms=90000)=>{
  const until=Date.now()+ms;
  do {const s=await page.state();if(await check(s))return s;await sleep(400);}while(Date.now()<until);
  throw new Error("Timed out waiting for "+label);
};
const receipt={outcome:"failed",stages:[]};
try {
  await wait(s=>s.gateway?.state==="connected"&&s.chat?.new_chat_model_selection?.status==="ready","Gateway");
  for (const [file,decision] of [["deny.txt","Deny"],["allow.txt","Allow once"]]) {
    const prompt="Use read_file exactly once to read "+path.join(fixture,file)+". Do not use other tools. Report whether the read succeeded.";
    await wait(async()=>{const rows=await controls("Send","Button");return rows.length===1;}, "idle composer");
    const composer=page.getByRole("MultilineTextInput",{name:"Message composer"});
    await composer.click();
    await composer.type(prompt);
    await wait(async()=>{
      const rows=await controls("Message composer","MultilineTextInput");
      return rows.length===1&&rows[0].value===prompt;
    },"rendered draft");
    await wait(async()=>{const rows=await controls("Send","Button");return rows.length===1&&rows[0].enabled;},"Send");
    await page.getByRole("Button",{name:"Send"}).activate();
    let action;
    const state=await wait(async s=>{
      if(s.chat?.approval_pending_count!==1)return false;
      const rows=walk(await page.tree({filter:{contains:decision+" approval "}}))
        .filter(n=>n.role==="Button"&&n.enabled&&n.name?.startsWith(decision+" approval "));
      const reason=walk(await page.tree({filter:{contains:"Read-only acceptance fixture "+file}}))
        .some(n=>[n.name,n.value].some(v=>typeof v==="string"&&v.includes("Read-only acceptance fixture "+file)));
      if(rows.length===1&&reason){action=rows[0].name;return true;}return false;
    },file+" exact approval",120000);
    const owner=state.chat?.active_runtime_session_id;
    if(!owner)throw new Error("Approval owner missing");
    if(receipt.session_id&&receipt.session_id!==owner)throw new Error("Session changed");
    receipt.session_id=owner;
    await page.getByRole("Button",{name:action}).activate();
    await wait(s=>s.chat?.active_runtime_session_id===owner&&s.chat?.approval_pending_count===0
      &&s.chat?.submission_pending_count===0,"decision settled",120000);
    receipt.stages.push(file+":"+decision);
  }
  receipt.outcome="passed";
} catch(error) {
  receipt.error=String(error?.message??error).slice(0,250);
  try {const s=await page.state();receipt.diagnostics={status:String(s.status??"").slice(0,180),
    approval_pending_count:s.chat?.approval_pending_count, submission_pending_count:s.chat?.submission_pending_count,
    controls:walk(await page.tree({filter:{name:"Message composer"}})).filter(n=>n.name==="Message composer")
      .map(n=>({enabled:n.enabled,value_length:typeof n.value==="string"?n.value.length:null})),
    send:await controls("Send","Button").then(rows=>rows.map(n=>({enabled:n.enabled}))),
    stop:await controls("Stop response","Button").then(rows=>rows.length)};}catch{}
} finally {
  try {await page.close();}catch{}
  process.stdout.write(JSON.stringify(receipt)+"\n");
  if(receipt.outcome!=="passed")process.exitCode=1;
}
