import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { join } from "node:path";

const packageDirectory = process.env.HERMES_PACKAGE_DIR;
assert.ok(packageDirectory, "Set HERMES_PACKAGE_DIR to the freshly built package.");
const executable = join(packageDirectory, "hermes-native.exe");
const invoke = (input) => spawnSync(executable, ["--doofus-provenance"], {
  cwd: packageDirectory,
  encoding: "utf8",
  input: JSON.stringify(input),
  timeout: 15_000,
  windowsHide: true,
});

const id = `ev:${"a".repeat(64)}`;
const input = {
  schema_version: 1,
  subject_id: "component:packaged-test",
  observations: [{ id, kind: "manifest_declaration", assertion: "license:MIT" }],
  source_prefixes: [{ source_id: "src/lib.rs", text: "// SPDX-License-Identifier: MIT\n" }],
};
const confirmed = invoke(input);
assert.equal(confirmed.error, undefined, confirmed.error?.message);
assert.equal(confirmed.status, 0, confirmed.stderr);
const report = JSON.parse(confirmed.stdout);
assert.equal(report.schema_version, 1);
assert.equal(report.conclusion.state, "confirmed");
assert.equal(report.conclusion.license, "MIT");
assert.equal(report.conclusion.evidence_ids.length, 2);
assert.ok(report.conclusion.evidence_ids.includes(id));
assert.ok(report.conclusion.evidence_ids.includes(report.collected_observations[0].id));

const conflicting = invoke({
  ...input,
  source_prefixes: [{ source_id: "src/lib.rs", text: "// SPDX-License-Identifier: Apache-2.0\n" }],
});
assert.equal(conflicting.error, undefined, conflicting.error?.message);
assert.equal(conflicting.status, 0, conflicting.stderr);
const conflictReport = JSON.parse(conflicting.stdout);
assert.equal(conflictReport.conclusion.state, "conflicting");
assert.equal(conflictReport.conclusion.license, null);
assert.deepEqual(Object.keys(conflictReport.conclusion.conflicts).sort(), ["license:Apache-2.0", "license:MIT"]);

const invalid = invoke({ ...input, schema_version: 2 });
assert.equal(invalid.error, undefined, invalid.error?.message);
assert.equal(invalid.status, 2);
assert.equal(invalid.stdout, "");
assert.match(invalid.stderr, /unsupported provenance request schema version/);
console.log("Packaged native provenance passed confirmation, conflict, and invalid schema checks.");
