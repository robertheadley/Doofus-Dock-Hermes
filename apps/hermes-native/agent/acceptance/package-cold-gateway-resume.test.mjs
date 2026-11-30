import test from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdtemp, mkdir, rm, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import { validatePackageDirectory, validateTestProfile } from "./package-cold-gateway-resume-core.mjs";

const pins = { source: "a".repeat(40), dock: "b".repeat(40), hermes: "c".repeat(40) };
const payloads = ["hermes-native.exe", "hermes-automation.exe", "pdfium-8125.dll", "agent/hermes-page.mjs"];
async function fixture(t) {
  const temp = await mkdtemp(path.join(os.tmpdir(), "hermes-resume-selfcheck-"));
  t.after(() => rm(temp, { recursive: true, force: true }));
  const packageDir = path.join(temp, "HermesNative-Package-Acceptance-selfcheck");
  await mkdir(path.join(packageDir, "agent"), { recursive: true });
  const files = [];
  for (const name of payloads) {
    const bytes = Buffer.from(`safe fixture ${name}`);
    await writeFile(path.join(packageDir, name), bytes);
    files.push({ path: name, length: bytes.byteLength, sha256: createHash("sha256").update(bytes).digest("hex") });
  }
  const manifest = {
    source_commit: pins.source,
    hermes_source: pins.hermes,
    doofusdock_source: pins.dock,
    excludes_user_profiles_and_credentials: true,
    files,
  };
  await writeFile(path.join(packageDir, "PACKAGE.json"), JSON.stringify(manifest));
  const profileRoot = path.join(temp, "HermesNative-Delivery-Test-selfcheck");
  const profile = path.join(profileRoot, "gateway-profile");
  await mkdir(path.join(profileRoot, "project"), { recursive: true });
  await mkdir(profile, { recursive: true });
  await writeFile(path.join(profile, "gateway_state.json"), JSON.stringify({ gateway_state: "running", hermes_home: profile, pid: 1234, active_agents: 0 }));
  return { temp, packageDir, profile };
}

test("accepts a temp-scoped package with matching provenance and payload hashes", async (t) => {
  const f = await fixture(t);
  const value = await validatePackageDirectory(f.packageDir, { tempRoot: f.temp, expectedSourceCommit: pins.source, expectedDoofusdockPin: pins.dock });
  assert.equal(value.manifest.hermes_source, pins.hermes);
  assert.equal(value.files.length, payloads.length);
});

test("rejects a package outside TEMP and a tampered payload", async (t) => {
  const f = await fixture(t);
  await assert.rejects(validatePackageDirectory(f.packageDir, { tempRoot: path.dirname(f.temp) }), /direct child of TEMP/);
  await writeFile(path.join(f.packageDir, "hermes-native.exe"), "tampered");
  await assert.rejects(validatePackageDirectory(f.packageDir, { tempRoot: f.temp }), /integrity check failed/);
});

test("accepts only an owned, idle delivery test Gateway profile", async (t) => {
  const f = await fixture(t);
  assert.equal((await validateTestProfile(f.profile, { tempRoot: f.temp })).gateway.active_agents, 0);
  await writeFile(path.join(f.profile, "gateway_state.json"), JSON.stringify({ gateway_state: "running", hermes_home: path.join(f.temp, "other"), pid: 1234, active_agents: 0 }));
  await assert.rejects(validateTestProfile(f.profile, { tempRoot: f.temp }), /running, idle, and owned/);
});
