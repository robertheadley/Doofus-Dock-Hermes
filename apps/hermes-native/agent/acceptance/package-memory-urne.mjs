import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const packageDir = process.env.HERMES_PACKAGE_DIR;
assert.ok(packageDir, "Set HERMES_PACKAGE_DIR to the freshly built package.");
const exe = join(packageDir, "hermes-native.exe");
const fixtures = JSON.parse(readFileSync(
  new URL("./fixtures/legacy-memory-records.json", import.meta.url), "utf8",
));
const root = mkdtempSync(join(tmpdir(), "Doofus-Legacy-Memory-"));
try {
  const store = join(root, ".doofus", "memory");
  const records = join(store, "records", "declarative");
  mkdirSync(records, { recursive: true });
  for (const [name, text] of Object.entries(fixtures)) {
    writeFileSync(join(records, name), text);
  }
  // This is not an authoritative record and must not affect the projection.
  writeFileSync(join(store, "manifest.json"), "not a manifest");
  const request = {
    schema_version: 1,
    scope: { project: "fixture-project", repository: "fixture-repository", branch: "main" },
    query: "package evidence",
  };
  const invoke = (value) => spawnSync(exe, ["--doofus-memory-urne", root], {
    input: JSON.stringify(value), encoding: "utf8", timeout: 15_000, windowsHide: true,
  });
  const result = invoke(request);
  assert.equal(result.error, undefined, result.error?.message);
  assert.equal(result.status, 0, result.stderr);
  const out = JSON.parse(result.stdout);
  assert.equal(out.urne.version, 2);
  assert.deepEqual(out.urne.nodes.map(({ id }) => id), ["memory:visible.one", "memory:visible.two"]);
  assert.deepEqual(out.urne.edges.map(({ source, target }) => [source, target]), [
    ["memory:visible.one", "memory:visible.two"],
  ]);
  assert.deepEqual(out.recall_hits.map(({ record_id }) => record_id), ["visible.one"]);
  assert.ok(!result.stdout.includes("private fixture"));
  assert.ok(!result.stdout.includes("hidden."));
  const repeat = invoke(request);
  assert.equal(repeat.status, 0, repeat.stderr);
  assert.equal(repeat.stdout, result.stdout);
  const withoutBranch = invoke({ ...request, scope: { ...request.scope, branch: undefined } });
  assert.equal(withoutBranch.status, 0, withoutBranch.stderr);
  assert.deepEqual(JSON.parse(withoutBranch.stdout).urne.nodes, []);
  for (const [name, text] of Object.entries(fixtures)) {
    assert.equal(readFileSync(join(records, name), "utf8"), text);
  }
  writeFileSync(join(records, "visible.one.json"), fixtures["visible.one.json"].replace(
    "private fixture memory", "tampered fixture memory",
  ));
  const tampered = invoke(request);
  assert.equal(tampered.status, 2, tampered.stderr);
  assert.equal(tampered.stdout, "");
  assert.ok(!tampered.stderr.includes("tampered fixture memory"));
  console.log("Packaged project memory URNE passed legacy checksum, scoping, lexical preview, and tamper checks.");
} finally {
  rmSync(root, { recursive: true, force: true });
}
