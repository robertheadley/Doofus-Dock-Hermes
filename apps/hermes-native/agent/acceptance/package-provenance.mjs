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

const manifest = {
  source_id: "package.json",
  format: "package_json",
  text: JSON.stringify({ name: "example", license: "MIT", private: true }),
};
const policyReport = invoke({
  schema_version: 1,
  subject_id: "component:manifest-test",
  manifests: [manifest],
  source_prefixes: input.source_prefixes,
  evaluate_policy: true,
});
assert.equal(policyReport.error, undefined, policyReport.error?.message);
assert.equal(policyReport.status, 0, policyReport.stderr);
const withPolicy = JSON.parse(policyReport.stdout);
assert.equal(withPolicy.conclusion.state, "confirmed");
assert.equal(withPolicy.collected_observations.length, 2);
assert.equal(withPolicy.collected_observations[1].kind, "manifest_declaration");
assert.equal(withPolicy.policy_recommendation.outcome, "allow_with_obligations");
assert.equal(withPolicy.policy_recommendation.obligations[0].kind, "retain_license");
assert.deepEqual(withPolicy.policy_recommendation.obligations[0].evidence_ids, withPolicy.conclusion.evidence_ids);

const prohibited = invoke({
  schema_version: 1,
  subject_id: "component:policy-test",
  manifests: [{ ...manifest, text: JSON.stringify({ license: "MIT OR GPL-3.0-only" }) }],
  policy: { review: ["MIT"], prohibited: ["GPL-3.0-only"] },
});
assert.equal(prohibited.error, undefined, prohibited.error?.message);
assert.equal(prohibited.status, 0, prohibited.stderr);
assert.equal(JSON.parse(prohibited.stdout).policy_recommendation.outcome, "block");

const unsafePolicy = invoke({ ...input, policy: { obligations: { MIT: ["typo"] } } });
assert.equal(unsafePolicy.error, undefined, unsafePolicy.error?.message);
assert.equal(unsafePolicy.status, 2);
assert.equal(unsafePolicy.stdout, "");
console.log("Packaged manifest collection and advisory policy checks passed.");

const documents = invoke({
  schema_version: 1,
  subject_id: "component:documents",
  manifests: [manifest],
  evaluate_policy: true,
  license_documents: [
    { source_id: "LICENSE", kind: "license_file", text: "MIT License\nPermission is hereby granted, free of charge" },
    { source_id: "NOTICE", kind: "notice_file", text: "Private fixture notice" },
  ],
});
assert.equal(documents.error, undefined, documents.error?.message);
assert.equal(documents.status, 0, documents.stderr);
const documentReport = JSON.parse(documents.stdout);
assert.equal(documentReport.conclusion.state, "confirmed");
const notice = documentReport.collected_observations.find((item) => item.kind === "notice_file");
assert.ok(notice);
assert.ok(documentReport.policy_recommendation.obligations
  .find((item) => item.kind === "retain_notice").evidence_ids.includes(notice.id));
assert.ok(!documents.stdout.includes("Private fixture notice"));
console.log("Packaged license signature and notice evidence checks passed.");
