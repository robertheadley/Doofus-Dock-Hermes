// Measure synthetic pointer input to a native renderer screenshot on Windows.
// The window remains off-screen and inactive. This does not measure DWM presentation.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { access, readFile, realpath, rename, writeFile } from "node:fs/promises";
import path from "node:path";
import { performance } from "node:perf_hooks";
import { fileURLToPath } from "node:url";
import { HermesPage } from "../agent/hermes-page.mjs";

const repo = fileURLToPath(new URL("../../../", import.meta.url));
const [executableArg, outputArg, sampleArg = "10"] = process.argv.slice(2);
assert.equal(process.platform, "win32", "Windows is required");
assert.ok(executableArg && outputArg, "Usage: node measure_native_input_render.mjs <helper.exe> <new-receipt.json> [samples]");
const executable = await realpath(executableArg);
const output = path.resolve(outputArg);
const samples = Number(sampleArg);
try { await access(output); throw new Error("Output already exists"); }
catch (error) { if (error.code !== "ENOENT") throw error; }
assert.ok(Number.isInteger(samples) && samples >= 1 && samples <= 50, "samples must be 1..50");
const hash = bytes => createHash("sha256").update(bytes).digest("hex");
const env = Object.fromEntries(["PATH", "SystemRoot", "WINDIR", "TEMP", "TMP", "USERPROFILE", "LOCALAPPDATA", "APPDATA", "HOMEDRIVE", "HOMEPATH"]
  .filter(key => process.env[key]).map(key => [key, process.env[key]]));
const page = await HermesPage.launchNative({ command: executable, cwd: repo, env, readyTimeoutMs: 60000 });
const results = [];
try {
  const state = await page.state();
  assert.equal(state.snapshot?.gateway?.state, "isolated");
  const windowControl = page.getByRole("Button", { name: "Window" });
  const settings = page.getByRole("Button", { name: "Settings" });
  const bounds = await windowControl.boundingBox();
  assert.ok(bounds && bounds.width > 0 && bounds.height > 0, "Window button has no bounds");
  const root = await page.tree();
  const rootBounds = root.bounds;
  assert.ok(rootBounds?.[2] > 0 && rootBounds?.[3] > 0, "Native UI Automation root has no bounds");
  const viewport = await page.screenshot();
  // UI Automation bounds include the native non-client frame. The renderer
  // screenshot contains only the client area, and ui.click uses logical points.
  const frameX = (rootBounds[2] - viewport.width) / 2;
  const frameY = rootBounds[3] - viewport.height - frameX;
  const point = { x: (bounds.x + bounds.width / 2 - frameX) / viewport.pixels_per_point,
    y: (bounds.y + bounds.height / 2 - frameY) / viewport.pixels_per_point };
  const dispatch = async () => {
    try {
      await page.request("ui.click", { ...point, expected_state_generation: page.generation }, { mutation: true });
    } catch (error) {
      if (error.code !== "target_effect_unverified" || !error.details?.input_dispatched) throw error;
    }
  };
  let priorHash = (await page.screenshot()).sha256;
  for (let i = -1; i < samples; i++) {
    assert.equal(await settings.isVisible(), false, "Settings menu must start closed");
    const started = performance.now();
    await dispatch();
    const screenshot = await page.screenshot();
    const elapsed = performance.now() - started;
    assert.equal(await settings.isVisible(), true, "Pointer did not open the Window menu");
    assert.notEqual(screenshot.sha256, priorHash, "Renderer screenshot did not change");
    assert.equal(hash(Buffer.from(screenshot.png_base64, "base64")), screenshot.sha256);
    if (i >= 0) results.push({ sample: i + 1, input_to_encoded_renderer_png_ms: elapsed, png_sha256: screenshot.sha256 });
    await page.press("Escape");
    assert.equal(await settings.isVisible(), false, "Window menu did not close");
    priorHash = (await page.screenshot()).sha256;
  }
} finally {
  await page.close();
}
const ordered = results.map(row => row.input_to_encoded_renderer_png_ms).sort((a, b) => a - b);
const percentile = p => ordered[Math.max(0, Math.ceil(ordered.length * p) - 1)];
const packageManifest = JSON.parse((await readFile(path.join(path.dirname(executable), "PACKAGE.json"), "utf8")).replace(/^﻿/, ""));
const executableSha256 = hash(await readFile(executable));
assert.ok(packageManifest.files.some(file => file.path === path.basename(executable) && file.sha256 === executableSha256),
  "Executable must match its package manifest");
const receipt = {
  schema_version: 1, kind: "windows_native_synthetic_input_render", timestamp_utc: new Date().toISOString(),
  executable_source_commit: packageManifest.source_commit, doofusdock_source: packageManifest.doofusdock_source,
  measurement_tool_sha256: hash(await readFile(fileURLToPath(import.meta.url))),
  executable_sha256: executableSha256, samples: results, warmup_samples: 1,
  p50_ms: percentile(.5), p95_ms: percentile(.95), max_ms: ordered.at(-1),
  scope: "Synthetic egui pointer dispatch to encoded renderer screenshot, including protocol and PNG encoding.",
  limitations: ["Off-screen inactive native window with isolated profile and disabled Gateway.",
    "This is an upper-bound diagnostic for this synthetic interaction. It does not measure physical input or display presentation."]
};
const temporary = output + ".tmp-" + process.pid;
await writeFile(temporary, JSON.stringify(receipt, null, 2) + "\n", { flag: "wx" });
JSON.parse(await readFile(temporary, "utf8"));
await rename(temporary, output);
console.log(JSON.stringify({ output, samples, p50_ms: receipt.p50_ms, p95_ms: receipt.p95_ms }));
