import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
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
  assert.equal(out.memory_history, undefined);
  assert.equal(out.journal_backing, undefined);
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
  const strictRequest = { ...request, journal_backing: {}, include_conflicts: true };
  const missingJournal = invoke(strictRequest);
  assert.equal(missingJournal.status, 2);
  assert.equal(missingJournal.stdout, "");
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

  writeFileSync(journalPath, journal.replace(/\r?\n/g, "\r\n"));
  const windowsFraming = invoke(auditRequest);
  assert.equal(windowsFraming.status, 0, windowsFraming.stderr);
  assert.equal(windowsFraming.stdout, audited.stdout);
  writeFileSync(journalPath, journal.replace(/\r?\n/, " \r\n"));
  const paddedFrame = invoke(auditRequest);
  assert.equal(paddedFrame.status, 2);
  assert.equal(paddedFrame.stdout, "");
  writeFileSync(journalPath, journal);

  const strictInitial = invoke({ ...strictRequest, audit_journal: true });
  assert.equal(strictInitial.status, 0, strictInitial.stderr);
  const strictInitialOut = JSON.parse(strictInitial.stdout);
  assert.deepEqual(strictInitialOut.journal_backing, {
    mode: "journal_backed_only", checkpoint_verified: false,
  });
  assert.deepEqual(strictInitialOut.urne.nodes.map(({ id }) => id), ["memory:visible.one"]);
  assert.deepEqual(strictInitialOut.urne.edges, []);
  assert.deepEqual(strictInitialOut.recall_hits.map(({ record_id }) => record_id), ["visible.one"]);
  assert.deepEqual(strictInitialOut.declared_conflicts, { pairs: [], truncated: false });
  assert.deepEqual(strictInitialOut.journal_audit.records, [{ record_id: "visible.one", backing: "matched" }]);
  assert.ok(!strictInitial.stdout.includes("visible.two"));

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
  const recoveryJournal = readFileSync(
    new URL("./fixtures/legacy-memory-recovery-events.jsonl", import.meta.url), "utf8",
  );
  const recoveryLines = recoveryJournal.trimEnd().split("\n");
  const trustedTip = JSON.parse(recoveryLines.at(-1)).hash;
  const recoveryRequest = { ...auditRequest, recovery_preview: { expected_tip: trustedTip } };
  writeFileSync(journalPath, recoveryJournal);
  const anchoredStrict = { ...strictRequest, journal_backing: { expected_tip: trustedTip } };
  const stale = invoke(anchoredStrict);
  assert.equal(stale.status, 0, stale.stderr);
  assert.deepEqual(JSON.parse(stale.stdout).journal_backing, {
    mode: "journal_backed_only", checkpoint_verified: true,
  });
  assert.deepEqual(JSON.parse(stale.stdout).recall_hits, []);
  assert.deepEqual(JSON.parse(stale.stdout).urne.nodes, []);
  assert.ok(!stale.stdout.includes("visible.one"));
  assert.ok(!stale.stdout.includes("visible.two"));
  const staleNeighbor = invoke({ ...anchoredStrict, neighbors: { record_id: "visible.two" } });
  const absentNeighbor = invoke({ ...anchoredStrict, neighbors: { record_id: "missing.record" } });
  assert.equal(staleNeighbor.status, 2);
  assert.equal(staleNeighbor.stderr, absentNeighbor.stderr);
  assert.equal(staleNeighbor.stdout, "");
  const staleHistory = invoke({ ...anchoredStrict, history: { record_id: "visible.two" } });
  assert.equal(staleHistory.status, 2);
  assert.equal(staleHistory.stdout, "");
  const competingTips = invoke({
    ...anchoredStrict, recovery_preview: { expected_tip: JSON.parse(recoveryLines[0]).hash },
  });
  assert.equal(competingTips.status, 2);
  assert.equal(competingTips.stdout, "");

  const recovery = invoke(recoveryRequest);
  assert.equal(recovery.status, 0, recovery.stderr);
  const preview = JSON.parse(recovery.stdout);
  assert.deepEqual(preview.recovery_preview, {
    tip_verified: true,
    records: [{
      record_id: "visible.one", status: "journal_version_ahead", journal_version: 2, disk_version: 1,
    }],
    truncated: false,
  });
  assert.deepEqual(preview.urne, out.urne, "recovery metadata must not enter the live graph");
  assert.equal(preview.journal_audit.records[0].backing, "different_from_recorded_write");
  for (const secret of ["hidden.branch", "restricted", "private fixture memory", trustedTip]) {
    assert.ok(!recovery.stdout.includes(secret), `must not disclose ${secret}`);
  }

  const onePath = join(records, "visible.one.json");
  rmSync(onePath);
  rmSync(join(records, "visible.two.json"));
  const missing = invoke({ ...recoveryRequest, audit_journal: false });
  assert.equal(missing.status, 0, missing.stderr);
  const missingOut = JSON.parse(missing.stdout);
  assert.equal(missingOut.journal_audit, undefined);
  assert.deepEqual(missingOut.recovery_preview.records, [{
    record_id: "visible.one", status: "missing_record", journal_version: 2, disk_version: null,
  }], "the prior visible version of a now-private memory must not be proposed");
  assert.ok(!missingOut.urne.nodes.some(({ id }) => id === "memory:visible.one"));
  assert.throws(() => readFileSync(onePath), { code: "ENOENT" });
  writeFileSync(onePath, altered);
  assert.deepEqual(JSON.parse(invoke(recoveryRequest).stdout).recovery_preview.records, []);
  const rechecksum = (record) => {
    const unsigned = record.trimEnd().replace(/"checksum":"sha256:[a-f0-9]{64}",/, "");
    return record.replace(/sha256:[a-f0-9]{64}/, `sha256:${createHash("sha256").update(unsigned).digest("hex")}`);
  };
  const reconciled = invoke(anchoredStrict);
  assert.equal(reconciled.status, 0, reconciled.stderr);
  assert.deepEqual(JSON.parse(reconciled.stdout).urne.nodes.map(({ id }) => id), ["memory:visible.one"]);
  const conflict = rechecksum(altered.replace('"type":"', '"type":"manual_'));
  writeFileSync(onePath, conflict);
  const divergent = invoke(recoveryRequest);
  assert.equal(divergent.status, 0, divergent.stderr);
  assert.deepEqual(JSON.parse(divergent.stdout).recovery_preview.records, [{
    record_id: "visible.one", status: "same_version_conflict", journal_version: 2, disk_version: 2,
  }]);
  assert.equal(readFileSync(onePath, "utf8"), conflict);
  const conflictingDisk = invoke(anchoredStrict);
  assert.equal(conflictingDisk.status, 0, conflictingDisk.stderr);
  assert.deepEqual(JSON.parse(conflictingDisk.stdout).urne.nodes, []);
  writeFileSync(onePath, rechecksum(altered.replace('"branch":"main"', '"branch":"restricted"')));
  assert.deepEqual(JSON.parse(invoke(recoveryRequest).stdout).recovery_preview.records, []);
  writeFileSync(onePath, rechecksum(altered.replace('"record_version":2', '"record_version":3')));
  assert.deepEqual(JSON.parse(invoke(recoveryRequest).stdout).recovery_preview.records, []);
  writeFileSync(onePath, fixtures["visible.one.json"]);
  writeFileSync(join(records, "visible.two.json"), fixtures["visible.two.json"]);

  const historyRequest = { ...request, history: { record_id: "visible.one" } };
  writeFileSync(onePath, altered);
  const history = invoke(historyRequest);
  assert.equal(history.status, 0, history.stderr);
  const historyOut = JSON.parse(history.stdout);
  assert.deepEqual(historyOut.memory_history, {
    record_id: "visible.one",
    versions: [
      { record_version: 2, operation: "update", status: "accepted", updated_at: "2020-01-01T00:00:00.000Z", matches_disk: true },
      { record_version: 1, operation: "create", status: "accepted", updated_at: "2020-01-01T00:00:00.000Z", matches_disk: false },
    ],
    truncated: false,
  });
  assert.ok(!history.stdout.includes("private fixture"));
  assert.ok(!history.stdout.includes("hidden.branch"));
  assert.equal(historyOut.journal_audit, undefined);
  const limited = invoke({ ...recoveryRequest, history: { ...historyRequest.history, limit: 1 } });
  assert.equal(limited.status, 0, limited.stderr);
  assert.deepEqual(JSON.parse(limited.stdout).memory_history, {
    record_id: "visible.one", versions: historyOut.memory_history.versions.slice(0, 1), truncated: true,
  });
  const invalidLimit = invoke({ ...request, history: { ...historyRequest.history, limit: 33 } });
  assert.equal(invalidLimit.status, 2, invalidLimit.stderr);
  assert.equal(invalidLimit.stdout, "");

  const privateLatest = invoke({ ...request, history: { record_id: "visible.two" } });
  assert.equal(privateLatest.status, 0, privateLatest.stderr);
  assert.deepEqual(JSON.parse(privateLatest.stdout).memory_history, {
    record_id: "visible.two", versions: [], truncated: false,
  });
  const privateHistory = invoke({ ...request, history: { record_id: "hidden.branch" } });
  const absentHistory = invoke({ ...request, history: { record_id: "missing.record" } });
  assert.equal(privateHistory.status, 2);
  assert.equal(absentHistory.status, 2);
  assert.equal(privateHistory.stderr, absentHistory.stderr);
  assert.equal(privateHistory.stdout, "");
  assert.equal(absentHistory.stdout, "");
  writeFileSync(onePath, fixtures["visible.one.json"]);
  const olderDisk = JSON.parse(invoke(historyRequest).stdout).memory_history;
  assert.deepEqual(olderDisk.versions.map(({ record_version }) => record_version), [1]);

  writeFileSync(journalPath, recoveryJournal.replace('"branch":"restricted"', '"branch":"altered"'));
  const brokenHistory = invoke(historyRequest);
  assert.equal(brokenHistory.status, 2);
  assert.equal(brokenHistory.stdout, "");
  writeFileSync(journalPath, recoveryJournal);

  const invalidTip = invoke({ ...recoveryRequest, recovery_preview: { expected_tip: "invalid" } });
  assert.equal(invalidTip.status, 2);
  assert.equal(invalidTip.stdout, "");
  // A whole-line suffix removal still has a valid hash chain but is not the trusted journal.
  writeFileSync(journalPath, recoveryLines.slice(0, -1).join("\n") + "\n");
  assert.equal(invoke(auditRequest).status, 0);
  const removedSuffix = invoke(recoveryRequest);
  assert.equal(removedSuffix.status, 2);
  assert.equal(removedSuffix.stdout, "");
  assert.match(removedSuffix.stderr, /does not match the trusted tip/);
  const truncatedStrict = invoke(anchoredStrict);
  assert.equal(truncatedStrict.status, 2);
  assert.equal(truncatedStrict.stdout, "");
  assert.match(truncatedStrict.stderr, /does not match the trusted tip/);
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
  const excludedTask = invoke({ ...linkRequest, journal_backing: {} });
  assert.equal(excludedTask.status, 0, excludedTask.stderr);
  assert.ok(!excludedTask.stdout.includes("task.memory"));
  assert.ok(!excludedTask.stdout.includes(digest));
  writeFileSync(join(records, "visible.one.json"), fixtures["visible.one.json"].replace(
    "private fixture memory", "tampered fixture memory",
  ));
  const tampered = invoke(request);
  assert.equal(tampered.status, 2, tampered.stderr);
  assert.equal(tampered.stdout, "");
  assert.ok(!tampered.stderr.includes("tampered fixture memory"));
  console.log("Packaged project memory URNE passed legacy checksum, scoping, recall explanations, scoped declared conflicts, related memory, task receipts, journal auditing, anchored recovery preview, scoped memory history, journal-backed recall, Windows CRLF framing, and tamper checks.");
} finally {
  rmSync(root, { recursive: true, force: true });
}
