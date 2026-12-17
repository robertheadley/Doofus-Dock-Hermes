import assert from "node:assert/strict";
import { createHash, randomUUID } from "node:crypto";
import { execFileSync } from "node:child_process";
import { mkdir, readFile, rename, writeFile } from "node:fs/promises";
import { basename, dirname, isAbsolute, join, relative, resolve, sep } from "node:path";
import { tmpdir } from "node:os";
import { fileURLToPath, pathToFileURL } from "node:url";


const repo = fileURLToPath(new URL("../../../../", import.meta.url));
const packageValue = process.env.HERMES_PACKAGE_DIR;
assert.ok(packageValue, "Set HERMES_PACKAGE_DIR to a freshly built temp-only Hermes Native package.");
assert.equal(process.platform, "win32", "Packaged native UI acceptance requires Windows.");
const packageDirectory = await import("node:fs/promises").then(({ realpath }) => realpath(resolve(packageValue)));
const tempRoot = await import("node:fs/promises").then(({ realpath }) => realpath(tmpdir()));
const packageRelative = relative(tempRoot, packageDirectory);
assert.ok(packageRelative && packageRelative !== ".." && !packageRelative.startsWith(`..${sep}`) && !isAbsolute(packageRelative), "Package must be inside the system temp directory.");
assert.match(basename(packageDirectory), /^HermesNative-Package-Acceptance-[A-Za-z0-9-]+$/, "Package folder must use the dedicated acceptance prefix.");

const packageManifest = JSON.parse((await readFile(join(packageDirectory, "PACKAGE.json"), "utf8")).replace(/^﻿/, ""));
const sourceCommit = execFileSync("git", ["-C", repo, "rev-parse", "HEAD"], { encoding: "utf8" }).trim();
const sourceManifest = await readFile(join(repo, "apps", "hermes-native", "Cargo.toml"), "utf8");
const dockPins = [...new Set([...sourceManifest.matchAll(/doofusdock-[\w-]+\s*=\s*\{[^}]*rev\s*=\s*"([0-9a-f]{40})"/g)].map((match) => match[1]))];
assert.equal(dockPins.length, 1, `Expected one DoofusDock source pin, found ${dockPins.length}.`);
assert.equal(packageManifest.source_commit, sourceCommit, "Package must be built from the checked out source commit.");
assert.equal(packageManifest.hermes_source, "8783054ef6cbafd86f10892241436862c1171a66", "Package Hermes source differs from the pinned task snapshot.");
assert.equal(packageManifest.doofusdock_source, dockPins[0], "Package DoofusDock source differs from this checkout.");
assert.equal(packageManifest.excludes_user_profiles_and_credentials, true, "Package must exclude profiles and credentials.");
assert.ok(Array.isArray(packageManifest.files) && packageManifest.files.length > 0, "Package file manifest is empty.");

const files = [];
for (const item of packageManifest.files) {
  assert.equal(typeof item.path, "string");
  assert.ok(!isAbsolute(item.path) && !item.path.split(/[\\/]/).includes(".."), `Unsafe package path: ${item.path}`);
  const target = resolve(packageDirectory, item.path);
  assert.ok(target.startsWith(`${packageDirectory}${sep}`), `Package path escaped its directory: ${item.path}`);
  const bytes = await readFile(target);
  const digest = createHash("sha256").update(bytes).digest("hex");
  assert.equal(bytes.byteLength, item.length, `Length mismatch for ${item.path}`);
  assert.equal(digest, item.sha256, `SHA-256 mismatch for ${item.path}`);
  files.push({ path: item.path, bytes: bytes.byteLength, sha256: digest });
}

const receipt = {
  schema_version: 1,
  kind: "hermes_native_portable_package_ui_smoke",
  run_id: randomUUID(),
  captured_at_utc: new Date().toISOString(),
  status: "running",
  source_commit: sourceCommit,
  hermes_source: packageManifest.hermes_source,
  doofusdock_source: packageManifest.doofusdock_source,
  package_directory_name: basename(packageDirectory),
  gateway_disabled: null,
  package_files: files,
  navigation: [],
  screenshot: null,
  limitations: ["Headless/off-screen package interaction; no live Gateway, provider call, or physical display acceptance."],
};
const { HermesPage } = await import(pathToFileURL(join(packageDirectory, "agent", "hermes-page.mjs")).href)
const helper = join(packageDirectory, "hermes-automation.exe");
let page;
let errorText;
try {
  page = await HermesPage.launchNative({ command: helper, cwd: packageDirectory });
  assert.equal(page.protocol, "hermes-native-window/1", "Packaged helper protocol mismatch.");
  const initial = await page.state();
  assert.equal(initial.route?.path, "/", "Package did not open the New session view.");
  assert.equal(initial.snapshot?.gateway?.state, "isolated", "Package smoke must have the Gateway disabled.");
  assert.equal(initial.snapshot?.gateway?.session_count, 0, "Offline package helper must not attach to sessions.");
  await page.getByRole("Button", { name: "Hide Task Manager" }).waitFor();
  await page.getByRole("Button", { name: "Reusable widgets" }).waitFor();
  receipt.gateway_disabled = true;

  const capture = async (name, expectedPath, expectedTab = undefined) => {
    await page.getByRole("Button", { name }).click();
    const state = await page.state();
    assert.equal(state.route?.path, expectedPath, `${name} did not reach its expected route.`);
    if (expectedTab !== undefined) assert.equal(state.snapshot?.capabilities?.tab, expectedTab, `${name} tab state mismatch.`);
    receipt.navigation.push({ control: name, route: state.route.path, title: state.route.title, capability_tab: state.snapshot?.capabilities?.tab ?? null });
  };

  receipt.navigation.push({ control: "startup", route: initial.route.path, title: initial.route.title, capability_tab: initial.snapshot.capabilities.tab });
  receipt.navigation.push({ control: "Task Manager and reusable-widget entry", route: initial.route.path, title: initial.route.title, capability_tab: initial.snapshot.capabilities.tab });
  await page.getByRole("Button", { name: "Window" }).click();
  await capture("Settings", "/settings");
  await page.getByRole("Button", { name: "Sessions" }).click();
  const settingsWithNavigation = await page.state();
  assert.equal(settingsWithNavigation.route?.path, "/settings", "Opening the Sessions navigation panel must preserve the current route.");
  await page.getByRole("Button", { name: "Capabilities" }).waitFor();
  receipt.navigation.push({ control: "Sessions navigation panel", route: settingsWithNavigation.route.path, title: settingsWithNavigation.route.title, capability_tab: settingsWithNavigation.snapshot?.capabilities?.tab ?? null });
  await capture("Capabilities", "/capabilities");
  await capture("Messaging", "/messaging");
  await capture("Artifacts", "/artifacts");
  await capture("Scheduled jobs", "/cron");
  await capture("Capabilities", "/capabilities");
  await capture("Skills", "/capabilities", "skills");
  await capture("Connectors", "/capabilities", "connectors");
  await capture("Toolsets", "/capabilities", "toolsets");
  await capture("Plugins", "/capabilities", "plugins");
  receipt.status = "passed";
} catch (error) {
  receipt.status = "failed";
  errorText = error instanceof Error ? `${error.name}: ${error.message}` : String(error);
  receipt.error = errorText;
} finally {
  if (page && !page.closed) {
    try { await page.close(); } catch (error) {
      receipt.status = "failed";
      const closeError = error instanceof Error ? error.message : String(error);
      receipt.error = [receipt.error, `close: ${closeError}`].filter(Boolean).join("; ");
      errorText = receipt.error;
    }
  }
}

const artifactDirectory = join(repo, "apps", "hermes-native", "artifacts", "agent-ui");
await mkdir(artifactDirectory, { recursive: true });
const stamp = receipt.captured_at_utc.replace(/[:.]/g, "-");
const finalReceipt = join(artifactDirectory, `portable-package-ui-smoke-${sourceCommit.slice(0, 8)}-${stamp}.json`);
const temporaryReceipt = `${finalReceipt}.tmp-${process.pid}`;
await writeFile(temporaryReceipt, `${JSON.stringify(receipt, null, 2)}\n`, { flag: "wx" });
JSON.parse(await readFile(temporaryReceipt, "utf8"));
await rename(temporaryReceipt, finalReceipt);
process.stdout.write(`${JSON.stringify({ status: receipt.status, receipt: relative(repo, finalReceipt).replaceAll("\\", "/"), source_commit: sourceCommit, doofusdock_source: receipt.doofusdock_source, navigation: receipt.navigation.length, package_files: files.length, gateway_disabled: receipt.gateway_disabled })}\n`);
if (errorText) throw new Error(`Package UI smoke failed; see ${relative(repo, finalReceipt)}: ${errorText}`);
