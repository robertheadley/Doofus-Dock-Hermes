import assert from "node:assert/strict";
import { createHash, randomUUID } from "node:crypto";
import { execFileSync } from "node:child_process";
import { mkdir, readFile, realpath, rename, writeFile } from "node:fs/promises";
import { arch, cpus, freemem, release, tmpdir, totalmem } from "node:os";
import { basename, isAbsolute, join, relative, resolve, sep } from "node:path";
import { performance } from "node:perf_hooks";
import { fileURLToPath } from "node:url";
import { HermesPage } from "../hermes-page.mjs";

assert.equal(process.platform, "win32", "Native package timing requires Windows.");
const repo = fileURLToPath(new URL("../../../../", import.meta.url));
const temp = await realpath(tmpdir());
const runs = Number(process.env.HERMES_BENCH_RUNS ?? 5);
assert.ok(Number.isInteger(runs) && runs >= 2 && runs <= 20, "Use 2–20 runs.");

async function checkedPackage(value, label) {
  assert.ok(value, label + " package directory is required.");
  const dir = await realpath(resolve(value));
  const rel = relative(temp, dir);
  assert.ok(rel && rel !== ".." && !rel.startsWith(".." + sep) && !isAbsolute(rel), "Package must be under TEMP.");
  assert.match(basename(dir), /^(?:HermesNative-Package-Acceptance|HermesNative-Delivery-Test)-[A-Za-z0-9-]+$/);
  const manifestText = (await readFile(join(dir, "PACKAGE.json"), "utf8")).replace(/^\uFEFF/, "");
  const manifest = JSON.parse(manifestText);
  assert.equal(manifest.excludes_user_profiles_and_credentials, true);
  assert.ok(Array.isArray(manifest.files) && manifest.files.length);
  for (const item of manifest.files) {
    assert.ok(typeof item.path === "string" && !isAbsolute(item.path) && !item.path.split(/[\\/]/).includes(".."));
    const data = await readFile(join(dir, item.path));
    assert.equal(data.length, item.length, "Package length mismatch: " + item.path);
    assert.equal(createHash("sha256").update(data).digest("hex"), item.sha256, "Package hash mismatch: " + item.path);
  }
  return { dir, manifest };
}

function processSample(pid) {
  assert.ok(Number.isSafeInteger(pid) && pid > 0);
  const script = "Get-Process -Id " + pid + " -ErrorAction Stop | Select-Object Id,CPU,WorkingSet64,PrivateMemorySize64 | ConvertTo-Json -Compress";
  return JSON.parse(execFileSync("powershell.exe", ["-NoProfile", "-NonInteractive", "-Command", script], { encoding: "utf8", windowsHide: true }));
}
function summary(values) {
  const a = [...values].sort((x, y) => x - y);
  const percentile = (p) => a[Math.max(0, Math.ceil(a.length * p) - 1)];
  return { count: a.length, min_ms: a[0], p50_ms: percentile(.5), p95_ms: percentile(.95), max_ms: a.at(-1) };
}
const safeEnv = Object.fromEntries(["PATH", "SystemRoot", "WINDIR", "TEMP", "TMP", "USERPROFILE", "LOCALAPPDATA", "APPDATA", "HOMEDRIVE", "HOMEPATH"]
  .filter((k) => process.env[k]).map((k) => [k, process.env[k]]));

async function measure(label, packageInfo) {
  const samples = [];
  for (let i = 0; i < runs; i++) {
    let page;
    const started = performance.now();
    try {
      page = await HermesPage.launchNative({ command: join(packageInfo.dir, "hermes-automation.exe"), cwd: packageInfo.dir, env: safeEnv, readyTimeoutMs: 60000 });
      const startup = performance.now() - started;
      const state = await page.state();
      assert.equal(state.snapshot?.gateway?.state, "isolated");
      const before = processSample(page.child.pid);
      const actions = [];
      for (const name of ["Settings", "Sessions", "Capabilities"]) {
        // Newer shells put Settings in the Window menu.
        if (name === "Settings") {
          const root = await page.tree();
          const hasSettings = (node) => (node.role === "Button" && node.name === "Settings" && node.visible) || (node.children ?? []).some(hasSettings);
          if (!hasSettings(root)) await page.getByRole("Button", { name: "Window" }).click();
        }
        const t = performance.now();
        await page.getByRole("Button", { name }).click();
        actions.push({ control: name, action_ms: performance.now() - t });
      }
      const after = processSample(page.child.pid);
      samples.push({ run: i + 1, startup_ready_ms: startup, actions, cpu_seconds_delta: Math.max(0, after.CPU - before.CPU), working_set_bytes: after.WorkingSet64, private_memory_bytes: after.PrivateMemorySize64 });
    } finally {
      if (page) await page.close();
    }
  }
  return {
    label, source_commit: packageInfo.manifest.source_commit, doofusdock_source: packageInfo.manifest.doofusdock_source,
    package_name: basename(packageInfo.dir), samples,
    startup: summary(samples.map((s) => s.startup_ready_ms)),
    actions: Object.fromEntries(["Settings", "Sessions", "Capabilities"].map((name) =>
      [name, summary(samples.flatMap((s) => s.actions.filter((a) => a.control === name).map((a) => a.action_ms)))])),
  };
}

const start = performance.now();
const baseline = await checkedPackage(process.env.HERMES_BENCH_BASELINE, "Baseline");
const candidate = await checkedPackage(process.env.HERMES_BENCH_CANDIDATE, "Candidate");
const result = {
  schema_version: 1, kind: "hermes_native_offscreen_package_timing", run_id: randomUUID(),
  captured_at_utc: new Date().toISOString(), platform: process.platform, arch: process.arch,
  environment: { os_release: release(), cpu: cpus()[0]?.model ?? null, logical_cpus: cpus().length, total_memory_bytes: totalmem(), free_memory_bytes_at_start: freemem(), architecture: arch() },
  candidate_source_fingerprint: process.env.HERMES_BENCH_SOURCE_FINGERPRINT ?? null,
  runs_per_package: runs, method: "Fresh off-screen native process per run; startup to protocol ready; semantic click to acknowledgement; process CPU and memory snapshots.",
  limitations: ["Off-screen automation and Gateway disabled.", "Action acknowledgement is not input-to-paint or frame latency.", "CPU delta covers navigation and sampling only. Streaming, visible startup, widget transactions, disk writes and native event-loop lag are unmeasured.", "Baseline and candidate are measured sequentially; background load and package source differences may affect results."],
  baseline: await measure("baseline", baseline), candidate: await measure("candidate", candidate),
};
result.job_duration_ms = performance.now() - start;
const out = join(repo, "apps", "hermes-native", "artifacts", "agent-ui");
await mkdir(out, { recursive: true });
const file = join(out, "package-ui-timing-" + result.run_id + ".json");
const tmp = file + ".tmp";
await writeFile(tmp, JSON.stringify(result, null, 2) + "\n", { flag: "wx" });
JSON.parse(await readFile(tmp, "utf8"));
await rename(tmp, file);
process.stdout.write(JSON.stringify({ receipt: relative(repo, file), baseline_startup: result.baseline.startup, candidate_startup: result.candidate.startup, job_duration_ms: result.job_duration_ms }) + "\n");
