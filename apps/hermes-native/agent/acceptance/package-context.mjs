import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const packageDir = process.env.HERMES_PACKAGE_DIR;
assert.ok(packageDir, "Set HERMES_PACKAGE_DIR to the freshly built package.");
const exe = join(packageDir, "hermes-native.exe");
const root = mkdtempSync(join(tmpdir(), "Doofus-Working-Context-"));
const invoke = (flag, args, input) => spawnSync(exe, [flag, root, ...args], {
  input: JSON.stringify(input), encoding: "utf8", timeout: 15_000, windowsHide: true,
});
const succeeded = (result) => {
  assert.equal(result.error, undefined, result.error?.message);
  assert.equal(result.status, 0, result.stderr);
  return JSON.parse(result.stdout);
};
const refused = (result) => {
  assert.equal(result.status, 2, result.stderr);
  assert.equal(result.stdout, "");
};

try {
  const artifacts = join(root, ".doofus", "context-artifacts");
  mkdirSync(artifacts, { recursive: true });
  const content = "Compile started\r\nWarning: unused feature\r\nDone\r\nWarning: fixture detail\r\n";
  const digest = createHash("sha256").update(content).digest("hex");
  const terminalPath = join(artifacts, digest + ".txt");
  writeFileSync(terminalPath, content);
  const makeTask = (id, outputs) => ({
    task_id: id, state: "in_progress", verification_evidence: [],
    title: "private task title", outputs, children: [],
  });
  const ledger = join(root, ".doofus", "task-ledger.json");
  const setTasks = (tasks) => writeFileSync(ledger, JSON.stringify({ schema_version: 1, revision: 1, tasks }));
  const terminalRef = `.doofus/context-artifacts/${digest}.txt#terminal-redacted-v1`;
  const own = makeTask("fixture-task", [terminalRef, terminalRef, "unrelated.log"]);
  const other = makeTask("other-task", []);
  setTasks([own, other]);
  const output = (select, task_id = "fixture-task") =>
    invoke("--doofus-context-output", [], { schema_version: 1, task_id, select });
  const listing = output({ operation: "list" });
  assert.deepEqual(succeeded(listing).result, { operation: "list", declared_artifact_sha256: [digest] });
  assert.ok(!listing.stdout.includes("Compile started"));
  assert.ok(!listing.stdout.includes("private task title"));

  const search = (start_line) => output({
    operation: "search", artifact_sha256: digest, query: "warning:", max_hits: 1, start_line,
  });
  const matches = search();
  assert.deepEqual(succeeded(matches).result, {
    operation: "search", matching_lines: [2], next_line: 4, artifact_sha256: digest,
  });
  assert.ok(!matches.stdout.includes("unused feature"));
  assert.deepEqual(succeeded(search(4)).result.matching_lines, [4]);

  const page = { operation: "page", artifact_sha256: digest, start_line: 2, max_lines: 1 };
  assert.deepEqual(succeeded(output(page)).result, {
    operation: "page", lines: [{ line: 2, text: "Warning: unused feature" }],
    next_line: 3, artifact_sha256: digest,
  });
  refused(output(page, "other-task"));
  refused(output({ ...page, artifact_sha256: "../unrelated.log" }));
  refused(output({ ...page, max_lines: 33 }));
  assert.equal(readFileSync(terminalPath, "utf8"), content);
  writeFileSync(terminalPath, "changed on disk\n");
  refused(output(page));
  // Metadata-only listing does not read an artifact, even when it has changed.
  assert.deepEqual(succeeded(output({ operation: "list" })).result.declared_artifact_sha256, [digest]);
  writeFileSync(terminalPath, content);
  setTasks([own, other, own]);
  refused(output(page));
  setTasks([own, other]);

  const addLog = (text) => {
    const sha = createHash("sha256").update(text).digest("hex");
    const path = join(artifacts, `${sha}.txt`);
    writeFileSync(path, text);
    return { sha, path, ref: `.doofus/context-artifacts/${sha}.txt#terminal-redacted-v1` };
  };
  const second = addLog("Café warning from second log\nAll tests passed\n");
  const foreign = addLog("warning from another private task\n");
  const withBoth = makeTask("fixture-task", [terminalRef, second.ref, second.ref]);
  const otherWithLog = makeTask("other-task", [foreign.ref]);
  setTasks([withBoth, otherWithLog]);
  const taskSearch = (query, cursor, max_hits = 1) =>
    output({ operation: "search_task", query, cursor, max_hits });
  const firstPageRaw = taskSearch("warning");
  const firstPage = succeeded(firstPageRaw).result;
  assert.equal(firstPage.engine, "fts5");
  assert.ok(firstPage.next_cursor);
  assert.equal(taskSearch("warning").stdout, firstPageRaw.stdout);
  assert.ok(!firstPageRaw.stdout.includes("Café warning"));
  const taskHits = [...firstPage.matches];
  for (let next = firstPage.next_cursor; next;) {
    const pageResult = succeeded(taskSearch("warning", next)).result;
    taskHits.push(...pageResult.matches);
    assert.ok(taskHits.length <= 3);
    next = pageResult.next_cursor;
  }
  const canonical = (matches) => matches.map(({ artifact_sha256, line }) => `${artifact_sha256}:${line}`).sort();
  assert.deepEqual(canonical(taskHits), [`${digest}:2`, `${digest}:4`, `${second.sha}:1`].sort());
  assert.deepEqual(succeeded(taskSearch("CAFE warning")).result.matches,
    [{ artifact_sha256: second.sha, line: 1 }]);
  assert.deepEqual(succeeded(taskSearch("warning OR unlisted")).result.matches, []);
  refused(taskSearch("warning", undefined, 65));
  refused(taskSearch("changed query", firstPage.next_cursor));
  const preferred = [
    { artifact_sha256: second.sha, line: 1 },
    { artifact_sha256: digest, line: 4 },
  ];
  const packet = (options = {}, task_id = "fixture-task") => output({
    operation: "compile_packet", packet: {
      role: "reviewer", anchors: [...preferred, preferred[0]], ...options,
    },
  }, task_id);
  const initialPacketRaw = packet();
  const initialPacket = succeeded(initialPacketRaw).result;
  assert.equal(packet().stdout, initialPacketRaw.stdout);
  assert.equal(initialPacket.content_treatment, "untrusted_evidence_only");
  assert.equal(initialPacket.evidence_byte_budget, 4096);
  assert.deepEqual(initialPacket.evidence.map(({ artifact_sha256, line, selection }) =>
    ({ artifact_sha256, line, selection })), preferred.map((ref) => ({ ...ref, selection: "selected" })));
  assert.equal(initialPacket.evidence[0].text, "Café warning from second log");
  assert.ok(!initialPacketRaw.stdout.includes("All tests passed"));
  assert.equal(initialPacket.evidence_bytes, Buffer.byteLength(JSON.stringify(initialPacket.evidence)));
  const { packet_sha256, ...unsigned } = initialPacket;
  assert.equal(packet_sha256, createHash("sha256").update(
    "doofus-task-context-packet-v1\0fixture-task\0" + JSON.stringify(unsigned),
  ).digest("hex"));
  assert.notEqual(succeeded(packet({ role: "debugger" })).result.packet_sha256, packet_sha256);

  const padded = succeeded(packet({ surrounding_lines: 1 })).result;
  assert.deepEqual(padded.evidence.map(({ artifact_sha256, line, selection }) =>
    [artifact_sha256, line, selection]), [
    [second.sha, 1, "selected"], [digest, 4, "selected"],
    [second.sha, 2, "surrounding"], [digest, 3, "surrounding"],
  ]);
  const oneRowBudget = Buffer.byteLength(JSON.stringify([initialPacket.evidence[0]]));
  const tight = succeeded(packet({ byte_budget: oneRowBudget, surrounding_lines: 1 })).result;
  assert.deepEqual(tight.evidence, initialPacket.evidence.slice(0, 1));
  assert.equal(tight.omitted_selected, 1);
  assert.equal(tight.omitted_surrounding, 1);
  refused(packet({ byte_budget: 4097 }));
  refused(packet({ surrounding_lines: 3 }));
  refused(packet({ anchors: [{ ...preferred[0], line: 0 }] }));
  refused(packet({ anchors: [{ ...preferred[0], line: 400 }] }));
  refused(packet({ anchors: [{ artifact_sha256: foreign.sha, line: 1 }] }));
  refused(packet({}, "other-task"));
  const mismatch = { ...firstPage.next_cursor, snapshot_sha256: "0".repeat(64) };
  refused(taskSearch("warning", mismatch));
  setTasks([own, otherWithLog]);
  refused(taskSearch("warning", firstPage.next_cursor));
  setTasks([withBoth, otherWithLog]);
  writeFileSync(second.path, "changed source");
  refused(taskSearch("warning"));
  refused(packet({ byte_budget: oneRowBudget }));
  setTasks([own, other]);

  const git = (...args) => execFileSync("git", args, { cwd: root, encoding: "utf8" }).trim();
  git("init", "-q");
  git("config", "user.name", "Doofus Fixture");
  git("config", "user.email", "fixture@example.invalid");
  git("config", "core.autocrlf", "false");
  mkdirSync(join(root, "src"));
  mkdirSync(join(root, "src-old"));
  writeFileSync(join(root, "src", "main.rs"), "// heading\npub fn CompileFixture() {}\n");
  writeFileSync(join(root, "src-old", "unused.rs"), "fn CompileFixture() {}\n");
  git("add", "src", "src-old");
  git("commit", "-qm", "exact code index source");
  const revision = git("rev-parse", "HEAD");
  const blob = git("rev-parse", "HEAD:src/main.rs");
  writeFileSync(join(root, "src", "main.rs"), "fn uncommitted_replacement() {}\n");
  writeFileSync(join(root, "src", "untracked.rs"), "fn CompileFixture() {}\n");
  const code = (rev, req) => invoke("--doofus-context-code", [rev], {
    schema_version: 1, query: "compilefixture", case_sensitive: false, ...req,
  });
  const indexed = code(revision, { path_prefix: "src" });
  const result = succeeded(indexed);
  assert.equal(result.schema_version, 1);
  assert.equal(result.revision, revision);
  assert.deepEqual(result.matches.map(({ path, line, column, blob_oid }) =>
    ({ path, line, column, blob_oid })), [{ path: "src/main.rs", line: 2, column: 8, blob_oid: blob }]);
  assert.ok(result.matches[0].excerpt.includes("CompileFixture"));
  assert.equal(code(revision, { path_prefix: "src" }).stdout, indexed.stdout);
  assert.ok(!indexed.stdout.includes("uncommitted_replacement"));
  assert.ok(!indexed.stdout.includes("untracked.rs"));
  assert.ok(!indexed.stdout.includes("src-old"));
  assert.deepEqual(succeeded(code(revision, { path_prefix: "src", case_sensitive: true })).matches, []);
  refused(code("HEAD", { path_prefix: "src" }));
  refused(code(revision, { path_prefix: "../src" }));

  console.log("Packaged task-bound terminal paging and committed code indexing passed. Task-wide in-memory FTS5 search passed. Reviewable task context packet passed.");
} finally {
  rmSync(root, { recursive: true, force: true });
}
