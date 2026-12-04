import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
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
  assert.equal(out.recall_hits[0].score, 2);
  assert.deepEqual(out.recall_hits[0].match_explanation, {
    subject_terms: 0, content_terms: 2, recorded_authority_used_for_scoring: false,
  });
  assert.equal(out.declared_conflicts, undefined);
  const conflicts = invoke({ ...request, include_conflicts: true });
  assert.equal(conflicts.status, 0, conflicts.stderr);
  assert.deepEqual(JSON.parse(conflicts.stdout).declared_conflicts, {
    pairs: [{
      record_ids: ["visible.one", "visible.two"],
      declarations: [
        { record_id: "visible.one", relation: "conflicts_with" },
        { record_id: "visible.two", relation: "contradicts" },
      ],
    }],
    truncated: false,
  });
  assert.ok(!conflicts.stdout.includes("hidden."));

  assert.ok(!result.stdout.includes("private fixture"));
  assert.ok(!result.stdout.includes("hidden."));
  const traced = invoke({ ...request, neighbors: { record_id: "visible.one", max_hops: 2 } });
  assert.equal(traced.status, 0, traced.stderr);
  const related = JSON.parse(traced.stdout).related_memory;
  assert.deepEqual(related.neighbors, [{ record_id: "visible.two", distance: 1 }]);
  assert.ok(!traced.stdout.includes("hidden."));
  const hiddenAnchor = invoke({ ...request, neighbors: { record_id: "hidden.branch" } });
  assert.equal(hiddenAnchor.status, 2);
  assert.equal(hiddenAnchor.stdout, "");
  assert.ok(!hiddenAnchor.stderr.includes("hidden.branch"));
  const eventsDirectory = join(store, "events");
  mkdirSync(eventsDirectory);
  const journalPath = join(eventsDirectory, "events.jsonl");
  const journal = readFileSync(new URL("./fixtures/legacy-memory-events.jsonl", import.meta.url), "utf8");
  writeFileSync(journalPath, journal);
  const auditRequest = { ...request, audit_journal: true };
  const audited = invoke(auditRequest);
  assert.equal(audited.status, 0, audited.stderr);
  assert.deepEqual(JSON.parse(audited.stdout).journal_audit, {
    integrity: "consistent",
    records: [
      { record_id: "visible.one", backing: "matched" },
      { record_id: "visible.two", backing: "no_recorded_write" },
    ],
  });
  assert.ok(!audited.stdout.includes("hidden.branch"));
  assert.ok(!audited.stdout.includes("private fixture memory"));

  const altered = readFileSync(new URL("./fixtures/legacy-memory-altered.json", import.meta.url), "utf8");
  writeFileSync(join(records, "visible.one.json"), altered);
  const mismatched = invoke(auditRequest);
  assert.equal(mismatched.status, 0, mismatched.stderr);
  assert.equal(JSON.parse(mismatched.stdout).journal_audit.records[0].backing, "different_from_recorded_write");
  writeFileSync(join(records, "visible.one.json"), fixtures["visible.one.json"]);

  writeFileSync(journalPath, journal.replace("private fixture memory", "altered fixture memory"));
  const brokenChain = invoke(auditRequest);
  assert.equal(brokenChain.status, 2, brokenChain.stderr);
  assert.equal(brokenChain.stdout, "");
  assert.ok(!brokenChain.stderr.includes("altered fixture memory"));
  assert.equal(invoke(request).status, 0, "normal preview must not consult the journal");
  writeFileSync(journalPath, journal.slice(journal.indexOf("\n") + 1));
  assert.equal(invoke(auditRequest).status, 2, "a missing first journal event must fail");
  writeFileSync(journalPath, journal);
  const repeat = invoke(request);
  assert.equal(repeat.status, 0, repeat.stderr);
  assert.equal(repeat.stdout, result.stdout);
  const withoutBranch = invoke({ ...request, scope: { ...request.scope, branch: undefined } });
  assert.equal(withoutBranch.status, 0, withoutBranch.stderr);
  assert.deepEqual(JSON.parse(withoutBranch.stdout).urne.nodes, []);
  for (const [name, text] of Object.entries(fixtures)) {
    assert.equal(readFileSync(join(records, name), "utf8"), text);
  }
  // Build a real provenance receipt for the disposable project, then
  // reference it through the existing task ledger just as a real task does.
  const git = (...args) => execFileSync("git", args, { cwd: root, encoding: "utf8" }).trim();
  git("init", "-q");
  git("config", "user.name", "Doofus Fixture");
  git("config", "user.email", "fixture@example.invalid");
  writeFileSync(join(root, "package.json"), '{"license":"MIT-0"}');
  writeFileSync(join(root, "work.txt"), "before");
  git("add", "package.json", "work.txt");
  git("commit", "-qm", "fixture base");
  const base = git("rev-parse", "HEAD");
  writeFileSync(join(root, "work.txt"), "after");
  git("add", "work.txt");
  git("commit", "-qm", "fixture candidate");
  const revision = git("rev-parse", "HEAD");
  const receiptDirectory = join(root, ".doofus", "provenance-receipts");
  mkdirSync(receiptDirectory);
  const generated = spawnSync(exe, ["--doofus-provenance-repo", root, revision, base], {
    input: JSON.stringify({ schema_version: 1, receipt_directory: receiptDirectory }),
    encoding: "utf8", timeout: 15_000, windowsHide: true,
  });
  assert.equal(generated.status, 0, generated.stderr);
  const digest = JSON.parse(generated.stdout).receipt_sha256;
  const task = {
    task_id: "fixture-task", title: "private fixture task title", state: "verified",
    verification_evidence: [`.doofus/provenance-receipts/${digest}.json#completion_gate`],
    children: [],
  };
  writeFileSync(join(root, ".doofus", "task-ledger.json"), JSON.stringify({
    schema_version: 1, revision: 1, tasks: [task],
  }));
  const linkRequest = {
    ...request, scope: { ...request.scope, task: "fixture-task" }, include_task_links: true,
  };
  const linked = invoke(linkRequest);
  assert.equal(linked.status, 0, linked.stderr);
  const projected = JSON.parse(linked.stdout).urne;
  const memoryNode = projected.nodes.find(({ id }) => id === "memory:task.memory");
  const taskNode = projected.nodes.find((node) => node.type === "task");
  const receiptNode = projected.nodes.find((node) => node.type === "evidence" || node.type === "artifact");
  assert.ok(memoryNode && taskNode && receiptNode);
  assert.equal(taskNode.id, "task:fixture-task");
  assert.equal(receiptNode.id, `evidence:sha256:${digest}`);
  assert.ok(projected.edges.some((edge) => edge.source === memoryNode.id && edge.target === taskNode.id && edge.type === "applies_to"));
  assert.ok(projected.edges.some((edge) => edge.source === taskNode.id && edge.target === receiptNode.id && edge.type === "supported_by"));
  assert.ok(!linked.stdout.includes(task.title));
  assert.ok(!linked.stdout.includes("fixture task memory"));
  assert.equal(invoke({ ...request, include_task_links: true }).status, 2);
  writeFileSync(join(receiptDirectory, digest + ".json"), "{}");
  assert.equal(invoke(linkRequest).status, 2);
  writeFileSync(join(records, "visible.one.json"), fixtures["visible.one.json"].replace(
    "private fixture memory", "tampered fixture memory",
  ));
  const tampered = invoke(request);
  assert.equal(tampered.status, 2, tampered.stderr);
  assert.equal(tampered.stdout, "");
  assert.ok(!tampered.stderr.includes("tampered fixture memory"));
  console.log("Packaged project memory URNE passed legacy checksum, scoping, recall explanations, scoped declared conflicts, related memory, task receipts, journal auditing, and tamper checks.");
} finally {
  rmSync(root, { recursive: true, force: true });
}
