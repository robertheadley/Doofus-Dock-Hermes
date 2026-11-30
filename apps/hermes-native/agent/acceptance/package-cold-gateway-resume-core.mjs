import { createHash } from "node:crypto";
import { readFile, realpath } from "node:fs/promises";
import path from "node:path";
import { tmpdir } from "node:os";

const inside = (base, candidate) => {
  const rel = path.relative(base, candidate);
  return rel !== "" && rel !== ".." && !rel.startsWith(`..${path.sep}`) && !path.isAbsolute(rel);
};
const samePath = (a, b) => path.resolve(a).toLowerCase() === path.resolve(b).toLowerCase();

export async function validatePackageDirectory(value, { tempRoot = tmpdir(), expectedSourceCommit, expectedDoofusdockPin } = {}) {
  if (!value) throw new Error("HERMES_TEST_PACKAGE is required");
  const root = await realpath(tempRoot);
  const directory = await realpath(value);
  if (!inside(root, directory) || path.dirname(directory).toLowerCase() !== root.toLowerCase()) {
    throw new Error("Package must be a direct child of TEMP");
  }
  if (!/^HermesNative-Package-Acceptance-[A-Za-z0-9-]+$/i.test(path.basename(directory))) {
    throw new Error("Package directory must use HermesNative-Package-Acceptance-* prefix");
  }
  const manifest = JSON.parse(await readFile(path.join(directory, "PACKAGE.json"), "utf8"));
  if (!/^[a-f0-9]{40}$/i.test(manifest.source_commit || "")) throw new Error("Package source_commit is missing or invalid");
  if (expectedSourceCommit && manifest.source_commit.toLowerCase() !== expectedSourceCommit.toLowerCase()) {
    throw new Error("Package source_commit does not match the current checkout");
  }
  if (!/^[a-f0-9]{40}$/i.test(manifest.hermes_source || "")) throw new Error("Package Hermes source pin is missing or invalid");
  if (!/^[a-f0-9]{40}$/i.test(manifest.doofusdock_source || "")) throw new Error("Package DoofusDock pin is missing or invalid");
  if (expectedDoofusdockPin && manifest.doofusdock_source.toLowerCase() !== expectedDoofusdockPin.toLowerCase()) {
    throw new Error("Package DoofusDock pin does not match this checkout");
  }
  if (manifest.excludes_user_profiles_and_credentials !== true) throw new Error("Package must declare that profiles and credentials are excluded");
  if (!Array.isArray(manifest.files) || manifest.files.length === 0) throw new Error("Package file manifest is empty");
  const files = [];
  for (const item of manifest.files) {
    if (typeof item?.path !== "string" || path.isAbsolute(item.path) || item.path.split(/[\\/]/).includes("..")) {
      throw new Error("Package manifest contains an unsafe file path");
    }
    const target = path.resolve(directory, item.path);
    if (!inside(directory, target)) throw new Error("Package manifest path escaped the package directory");
    const resolvedTarget = await realpath(target);
    if (!inside(directory, resolvedTarget)) throw new Error("Package manifest file resolves outside the package directory");
    if (!Number.isSafeInteger(item.length) || !/^[a-f0-9]{64}$/i.test(item.sha256 || "")) {
      throw new Error(`Package manifest hash metadata is invalid for ${item.path}`);
    }
    const bytes = await readFile(resolvedTarget);
    const sha256 = createHash("sha256").update(bytes).digest("hex");
    if (bytes.byteLength !== item.length || sha256 !== item.sha256.toLowerCase()) throw new Error(`Package file integrity check failed for ${item.path}`);
    files.push({ path: item.path, length: bytes.byteLength, sha256 });
  }
  for (const required of ["hermes-native.exe", "hermes-automation.exe", "pdfium-8125.dll", "agent/hermes-page.mjs"]) {
    if (!manifest.files.some((entry) => entry.path.replaceAll("\\", "/").toLowerCase() === required.toLowerCase())) {
      throw new Error(`Package manifest omits required payload ${required}`);
    }
  }
  return { directory, manifest, files };
}

export async function validateTestProfile(value, { tempRoot = tmpdir() } = {}) {
  if (!value) throw new Error("HERMES_TEST_PROFILE is required");
  const root = await realpath(tempRoot);
  const profile = await realpath(value);
  const profileRoot = path.dirname(profile);
  if (!inside(root, profileRoot) || path.dirname(profileRoot).toLowerCase() !== root.toLowerCase()) {
    throw new Error("Profile must be within a direct TEMP child directory");
  }
  if (!/^HermesNative-Delivery-Test-[A-Za-z0-9-]+$/i.test(path.basename(profileRoot))) {
    throw new Error("Profile directory must use HermesNative-Delivery-Test-* prefix");
  }
  if (path.basename(profile).toLowerCase() !== "gateway-profile") throw new Error("Profile path must end in gateway-profile");
  const project = path.join(profileRoot, "project");
  await realpath(project);
  const gateway = JSON.parse(await readFile(path.join(profile, "gateway_state.json"), "utf8"));
  if (gateway.gateway_state !== "running" || !samePath(gateway.hermes_home || "", profile)
    || !Number.isSafeInteger(gateway.pid) || gateway.pid <= 0 || gateway.active_agents !== 0) {
    throw new Error("Gateway must be running, idle, and owned by the exact disposable profile");
  }
  return { profile, profileRoot, project, gateway };
}

export function redactError(value) {
  return String(value || "unknown")
    .replace(/(?:Bearer\s+)[^\s"']+/gi, "Bearer [redacted]")
    .replace(/(api[_ -]?key|token|secret|password)\s*[=:]\s*[^\s,;"']+/gi, "$1=[redacted]")
    .replace(/sk-[A-Za-z0-9_-]{12,}/g, "[redacted]")
    .slice(0, 400);
}
