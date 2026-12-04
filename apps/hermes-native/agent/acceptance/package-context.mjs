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
  const definitions = [
    "mod api {",
    "    pub struct Café;",
    "    pub trait Service { fn run(&self); }",
    "    impl Service for Café { fn run(&self) {} }",
    "    pub enum Outcome { Ready, Busy }",
    "}",
  ];
  writeFileSync(join(root, "src", "index_definitions.rs"), definitions.join("\n") + "\n");
  writeFileSync(join(root, "src", "broken.rs"), "fn malformed( {\n");
  writeFileSync(join(root, "src", "not_rust.ts"), "fn unrelated_run() {}\n");
  const callLines = [
    "mod callers {",
    "    impl Engine for Café {",
    "        fn driver(&self) {",
    "            crate::worker::run();",
    "            self.run();",
    "            <Café as Engine>::run(self);",
    "            let _ = \"run()\";",
    "            sample_macro!(run());",
    "        }",
    "    }",
    "    fn other() { run(); }",
    "}",
  ];
  writeFileSync(join(root, "src", "calls.rs"), callLines.join("\n") + "\n");
  const graphSource = [
    "fn root_consumer() { crate::api::focus(); crate::sidebar(); }",
    "fn sidebar() {}",
    "mod api {",
    "    pub fn focus() { self::helper(); crate::bridge(); unresolved(); }",
    "    fn helper() { super::bridge(); self::helper(); }",
    "    #[cfg(any())] fn duplicate() {}",
    "    #[cfg(not(any()))] fn duplicate() {}",
    "    fn unrelated() { self::duplicate(); }",
    "}",
    "fn bridge() { crate::api::focus(); }",
    "fn completely_unrelated() {}",
  ].join("\n") + "\n";
  writeFileSync(join(root, "src", "graph.rs"), graphSource);
  const crossFiles = {
    "cross_graph.rs": [
      "mod db;",
      "mod api { mod handlers; }",
      "#[path = \"private_override.rs\"] mod override_module;",
      "#[cfg(feature = \"disabled_fixture\")] mod conditional;",
      "mod ambiguous;",
      "mod missing;",
      "fn entrance() { crate::db::load(); crate::api::handlers::handle(); crate::ignored::ignore_me(); }",
    ].join("\n") + "\n",
    "db.rs": "mod child;\npub fn load() { self::child::query(); }\n",
    "db/child.rs": "pub fn query() { super::load(); }\n",
    "api/handlers/mod.rs": "pub fn handle() { crate::db::load(); }\n",
    "ambiguous.rs": "pub fn should_not_read_flat() {}\n",
    "ambiguous/mod.rs": "pub fn should_not_read_nested() {}\n",
    "private_override.rs": "pub fn should_not_read_override() {}\n",
    "conditional.rs": "pub fn should_not_read_conditional() {}\n",
    "ignored.rs": "pub fn ignore_me() {}\n",
  };
  for (const [name, text] of Object.entries(crossFiles)) {
    const relative = name.split("/");
    mkdirSync(join(root, "src", ...relative.slice(0, -1)), { recursive: true });
    writeFileSync(join(root, "src", ...relative), text);
  }
  const aliasSource = [
    "mod db;",
    "use crate::db::{self as storage, load as open};",
    "#[cfg(test)] use crate::db::load as conditional;",
    "fn entry() { open(); storage::child::query(); conditional(); }",
    "fn shadow(open: fn()) { open(); }",
    "fn block_shadow() { let open = || {}; open(); }",
    "mod nested { use super::db::load as reload; fn dispatch() { reload(); } }",
    "mod uncertain { use crate::db::*; use crate::db::load as maybe; fn visit() { maybe(); } }",
  ].join("\n") + "\n";
  writeFileSync(join(root, "src", "alias_graph.rs"), aliasSource);
  const pySource = [
    "raise RuntimeError('the graph must not execute this file')",
    "",
    "def café():",
    "    return 1",
    "",
    "async def run():",
    "    result = café()",
    "    peer.read(result)",
    "    return result",
    "",
    "def shadow(café):",
    "    return café()",
    "",
    "def unrelated():",
    "    return 42",
  ].join("\n") + "\n";
  writeFileSync(join(root, "src", "python_graph.py"), pySource);
  const scriptSources = {
    "script_entry.ts": [
      "import { café as render, privateOnly, namedDefault } from './script_helpers.mjs';",
      "import { type café as TypeOnly } from './script_helpers.mjs';",
      "import type { café as WholeType } from './script_helpers.mjs';",
      "import { absent } from './script_uncommitted.js';",
      "import { leaf as extensionless } from './script_leaf';",
      "import * as dynamic from './script_helpers.mjs';",
      "export function entry() { render(); privateOnly(); namedDefault(); TypeOnly(); WholeType(); absent(); extensionless(); dynamic.café(); }",
      "export function shadow(render: () => void) { render(); }",
    ].join("\n"),
    "script_helpers.mjs": [
      "import { leaf as inner } from '../src-old/script_leaf.tsx';",
      "import { entry as back } from './script_entry.ts';",
      "export const café = () => inner() + back();",
      "function privateOnly() {}",
      "export default function namedDefault() {}",
      "throw new Error('cross-file graph must not execute this file');",
    ].join("\n"),
    "javascript_graph.js": [
      "throw new Error('the graph must not execute this file');",
      "export const café = () => 1;",
      "export function run() { return café(); }",
      "function shadow() { café(); var café = () => 2; }",
      "function unrelated() { return 42; }",
    ].join("\n"),
    "javascript_graph.jsx": "const text = () => 'ok';\nexport const View = () => <span>{text()}</span>;\n",
    "typescript_graph.ts": [
      "function convert(x: number): number;",
      "function convert(x: number) { return x; }",
      "export const build = (x: number): number => convert(x);",
      "function member(service: { convert(): number }) { return service.convert(); }",
    ].join("\n"),
    "typescript_graph.tsx": "const title = (): string => 'ok';\nexport const View = () => <span>{title()}</span>;\n",
  };
  for (const [name, text] of Object.entries(scriptSources)) {
    writeFileSync(join(root, "src", name), text + "\n");
  }
  writeFileSync(join(root, "src-old", "script_leaf.tsx"), "export const leaf = () => <span>committed</span>;\n");
  const pySources = {
    "pkg/__init__.py": "raise RuntimeError('packages must not execute')",
    "pkg/sub/__init__.py": "",
    "pkg/sub/main.py": [
      "from ..shared import (helper as render, decorated, ambiguous_name)",
      "from .extras import local as nearest",
      "from .uncommitted import unseen",
      "from .both import ambiguous_path",
      "from pkg.shared import helper as absolute",
      "def entry():",
      "    return render(), nearest(), decorated(), ambiguous_name(), ambiguous_path(), unseen(), absolute()",
      "def shadow(render):",
      "    return render()",
    ].join("\n"),
    "pkg/shared.py": [
      "from .sub.extras import local as lowest",
      "def helper():",
      "    return lowest()",
      "@decorate",
      "def decorated(): pass",
      "def ambiguous_name(): pass",
      "def ambiguous_name(): pass",
      "raise RuntimeError('helpers must not execute')",
    ].join("\n"),
    "pkg/sub/extras.py": "def local():\n    return 7",
    "pkg/sub/both/__init__.py": "def ambiguous_path(): pass",
    "pkg/sub/both.py": "def ambiguous_path(): pass",
  };
  for (const [relative, source] of Object.entries(pySources)) {
    const parts = relative.split("/");
    mkdirSync(join(root, "src", ...parts.slice(0, -1)), { recursive: true });
    writeFileSync(join(root, "src", ...parts), source + "\n");
  }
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

  const rustSymbols = (request) => code(revision, { mode: "rust_symbols", ...request });
  const symbolBlob = git("rev-parse", "HEAD:src/index_definitions.rs");
  writeFileSync(join(root, "src", "index_definitions.rs"), "fn replacement_run() {}\n");
  const symbolHitRaw = rustSymbols({ query: "run", symbol_kind: "method", path_prefix: "src" });
  const symbolHit = succeeded(symbolHitRaw);
  assert.equal(symbolHit.mode, "rust_symbols");
  assert.equal(symbolHit.revision, revision);
  assert.equal(symbolHit.skipped_files, 1);
  assert.deepEqual(symbolHit.matches.map(({ path, blob_oid, line, column, symbol }) =>
    ({ path, blob_oid, line, column, symbol })), [
    {
      path: "src/index_definitions.rs", blob_oid: symbolBlob, line: 3,
      column: Buffer.byteLength(definitions[2].split("run")[0]) + 1,
      symbol: { name: "run", qualified_name: "api::Service::run", kind: "method" },
    },
    {
      path: "src/index_definitions.rs", blob_oid: symbolBlob, line: 4,
      column: Buffer.byteLength(definitions[3].split("run")[0]) + 1,
      symbol: { name: "run", qualified_name: "api::Café::run", kind: "method", declared_trait: "Service" },
    },
  ]);
  assert.ok(!symbolHitRaw.stdout.includes("replacement_run"));
  assert.equal(rustSymbols({ query: "run", symbol_kind: "method", path_prefix: "src" }).stdout, symbolHitRaw.stdout);
  const variants = succeeded(rustSymbols({
    query: "", symbol_kind: "enum_variant", path_prefix: "src/index_definitions.rs",
  }));
  assert.deepEqual(variants.matches.map(({ symbol }) => symbol.qualified_name),
    ["api::Outcome::Ready", "api::Outcome::Busy"]);
  assert.equal(succeeded(rustSymbols({ query: "run", symbol_kind: "method", path_prefix: "src", limit: 1 })).results_truncated, true);
  refused(rustSymbols({ query: "" }));
  refused(code(revision, { query: "run", symbol_kind: "method" }));
  refused(code("HEAD", { mode: "rust_symbols", query: "run" }));

  const callSearch = (request) => code(revision, { mode: "rust_calls", ...request });
  const callBlob = git("rev-parse", "HEAD:src/calls.rs");
  const callFilter = { query: "run", path_prefix: "src", enclosing_function: "callers::Café::driver" };
  writeFileSync(join(root, "src", "calls.rs"), "fn injected_caller() { run(); }\n");
  const callHitsRaw = callSearch(callFilter);
  const callHits = succeeded(callHitsRaw);
  assert.equal(callHits.mode, "rust_calls");
  assert.equal(callHits.revision, revision);
  assert.equal(callHits.skipped_files, 1);
  assert.deepEqual(callHits.matches.map(({ path, blob_oid, line, column, call }) =>
    [path, blob_oid, line, column, call.dispatch, call.written_path,
      call.enclosing_function, call.enclosing_impl_trait, call.written_self_type]), [
    ["src/calls.rs", callBlob, 4, Buffer.byteLength(callLines[3].split("run")[0]) + 1,
      "written_path", "crate::worker::run", "callers::Café::driver", "Engine", undefined],
    ["src/calls.rs", callBlob, 5, Buffer.byteLength(callLines[4].split("run")[0]) + 1,
      "method_syntax", "run", "callers::Café::driver", "Engine", undefined],
    ["src/calls.rs", callBlob, 6, Buffer.byteLength(callLines[5].split("run")[0]) + 1,
      "qualified_path", "Engine::run", "callers::Café::driver", "Engine", "Café"],
  ]);
  assert.equal(callSearch(callFilter).stdout, callHitsRaw.stdout);
  assert.ok(!callHitsRaw.stdout.includes("injected_caller"));
  assert.deepEqual(succeeded(callSearch({ query: "crate::worker::run" })).matches.map(({ line }) => line), [4]);
  assert.equal(succeeded(callSearch({ ...callFilter, query: "", limit: 1 })).results_truncated, true);
  assert.deepEqual(succeeded(callSearch({
    query: "run", path_prefix: "src/calls.rs", enclosing_function: "callers::other",
  })).matches.map(({ line }) => line), [11]);
  refused(code(revision, { query: "run", enclosing_function: "callers::other" }));

  const graph = (values = {}, rev = revision) => invoke("--doofus-code-graph", [rev], {
    schema_version: 1, crate_root: "src/graph.rs", symbol: "api::focus",
    direction: "dependencies", max_hops: 1, ...values,
  });
  const graphBlob = git("rev-parse", "HEAD:src/graph.rs");
  writeFileSync(join(root, "src", "graph.rs"), "fn dirty_only() {}\n");
  const outgoingRaw = graph({ include_context: true });
  const outgoing = succeeded(outgoingRaw);
  assert.equal(outgoing.urne.version, 2);
  assert.equal(outgoing.authority, "syntactic_candidates_not_program_slicing");
  const symbolNames = (payload) => payload.urne.nodes
    .filter(({ type }) => type === "code_symbol").map(({ label }) => label).sort();
  assert.deepEqual(symbolNames(outgoing), ["api::focus", "api::helper", "bridge"]);
  assert.ok(!outgoingRaw.stdout.includes("completely_unrelated"));
  assert.ok(!outgoingRaw.stdout.includes("dirty_only"));
  assert.equal(graph({ include_context: true }).stdout, outgoingRaw.stdout);
  const byId = new Map(outgoing.urne.nodes.map((node) => [node.id, node]));
  const focus = byId.get(outgoing.anchor_id);
  assert.equal(focus.label, "api::focus");
  assert.equal(focus.provenance.revision, revision);
  assert.equal(focus.provenance.blob_oid, graphBlob);
  assert.equal(focus.provenance.line, 4);
  assert.ok(focus.metadata.context_text.startsWith("pub fn focus()"));
  const sites = outgoing.urne.nodes.filter(({ type }) => type === "code_call_site");
  assert.ok(sites.some(({ label, metadata }) =>
    label === "unresolved" && metadata.resolution === "unresolved_call_syntax" && metadata.candidate_symbol_id === null));
  assert.ok(sites.some(({ label, metadata, parent_ids }) =>
    label === "self::helper" && metadata.resolution === "same_file_syntax_candidate"
      && metadata.caller_symbol_id === metadata.candidate_symbol_id && parent_ids.length === 1));
  const tier = { code_file: 0, code_symbol: 1, code_call_site: 2 };
  for (const edge of outgoing.urne.edges) {
    assert.ok(tier[byId.get(edge.source).type] < tier[byId.get(edge.target).type]);
    assert.ok(byId.get(edge.source).child_ids.includes(edge.target));
    assert.ok(byId.get(edge.target).parent_ids.includes(edge.source));
  }
  const incoming = succeeded(graph({ direction: "dependents" }));
  assert.deepEqual(symbolNames(incoming), ["api::focus", "bridge", "root_consumer"]);
  assert.ok(incoming.candidate_sites_outside_slice > 0);
  assert.deepEqual(symbolNames(succeeded(graph({ direction: "both", max_hops: 2 }))),
    ["api::focus", "api::helper", "bridge", "root_consumer"]);
  const limited = succeeded(graph({ direction: "both", max_symbols: 1 }));
  assert.equal(limited.symbol_limit_reached, true);
  assert.deepEqual(symbolNames(limited), ["api::focus"]);
  const ambiguousSource = succeeded(graph({ symbol: "api::unrelated" }));
  assert.ok(ambiguousSource.urne.nodes.some(({ metadata }) => metadata?.resolution === "ambiguous_definition"));
  refused(graph({ symbol: "api::duplicate" }));
  refused(graph({ crate_root: "../graph.rs" }));
  refused(graph({ max_hops: 0 }));
  refused(graph({}, "HEAD"));

  const cross = (options = {}) => graph({
    crate_root: "src/cross_graph.rs", symbol: "entrance", max_hops: 2,
    follow_modules: true, ...options,
  });
  const actualBlob = git("rev-parse", "HEAD:src/db.rs");
  writeFileSync(join(root, "src", "db.rs"), "pub fn dirty_db() {}\n");
  const oneFile = succeeded(cross({ follow_modules: false }));
  assert.deepEqual(symbolNames(oneFile), ["entrance"]);
  assert.equal(oneFile.module_scan, undefined);
  refused(cross({ follow_modules: false, symbol: "db::load" }));
  const crossRaw = cross({ include_context: true });
  const expanded = succeeded(crossRaw);
  assert.deepEqual(symbolNames(expanded), ["api::handlers::handle", "db::child::query", "db::load", "entrance"]);
  assert.equal(cross({ include_context: true }).stdout, crossRaw.stdout);
  assert.deepEqual(expanded.urne.nodes.filter(({ type }) => type === "code_file")
    .map(({ provenance }) => provenance.path).sort(),
    ["src/api/handlers/mod.rs", "src/cross_graph.rs", "src/db.rs", "src/db/child.rs"]);
  assert.ok(!crossRaw.stdout.includes("dirty_db"));
  assert.ok(!crossRaw.stdout.includes("should_not_read"));
  assert.ok(!crossRaw.stdout.includes("src/ignored.rs"));
  const loadNode = expanded.urne.nodes.find(({ label }) => label === "db::load");
  assert.equal(loadNode.provenance.path, "src/db.rs");
  assert.equal(loadNode.provenance.blob_oid, actualBlob);
  assert.equal(loadNode.metadata.context_text, "pub fn load() { self::child::query(); }");
  const crossById = new Map(expanded.urne.nodes.map((node) => [node.id, node]));
  const matchingCall = expanded.urne.nodes.find(({ label, metadata }) =>
    label === "crate::db::load" && metadata?.resolution === "cross_file_syntax_candidate");
  assert.equal(crossById.get(matchingCall.metadata.candidate_symbol_id).label, "db::load");
  assert.equal(expanded.module_scan.indexed_files, 4);
  assert.equal(expanded.module_scan.incomplete, true);
  assert.equal(expanded.module_scan.diagnostic_count, 4);
  assert.deepEqual(expanded.module_scan.diagnostics.map(({ reason }) => reason).sort(), [
    "ambiguous_module_files", "conditional_or_overridden_module",
    "conditional_or_overridden_module", "module_file_unavailable",
  ]);
  const reverseCross = succeeded(cross({ symbol: "db::child::query", direction: "dependents" }));
  assert.deepEqual(symbolNames(reverseCross), ["api::handlers::handle", "db::child::query", "db::load", "entrance"]);
  refused(cross({ symbol: "ignored::ignore_me" }));

  const withImports = (values = {}) => graph({
    crate_root: "src/alias_graph.rs", symbol: "entry", max_hops: 1,
    follow_modules: true, follow_imports: true, ...values,
  });
  const aliasBlob = git("rev-parse", "HEAD:src/alias_graph.rs");
  writeFileSync(join(root, "src", "alias_graph.rs"), "fn dirty_alias() {}\n");
  assert.deepEqual(symbolNames(succeeded(withImports({ follow_imports: false }))), ["entry"]);
  const importRaw = withImports();
  const imported = succeeded(importRaw);
  assert.deepEqual(symbolNames(imported), ["db::child::query", "db::load", "entry"]);
  assert.equal(withImports().stdout, importRaw.stdout);
  assert.ok(!importRaw.stdout.includes("dirty_alias"));
  const importSites = imported.urne.nodes.filter(({ type }) => type === "code_call_site");
  const openSite = importSites.find(({ label }) => label === "open");
  assert.equal(openSite.metadata.resolution, "explicit_import_syntax_candidate");
  assert.deepEqual(openSite.metadata.import_binding, {
    alias: "open", written_import_path: "crate::db::load",
    provenance: {
      kind: "committed_git_source", revision, blob_oid: aliasBlob,
      path: "src/alias_graph.rs", line: 2, column: 1,
    },
  });
  assert.ok(importSites.some(({ label, metadata }) =>
    label === "storage::child::query" && metadata?.import_binding?.alias === "storage"));
  assert.ok(importSites.some(({ label, metadata }) =>
    label === "conditional" && metadata?.resolution === "unsupported_import_binding"));
  for (const symbol of ["shadow", "block_shadow"]) {
    const shadowed = succeeded(withImports({ symbol }));
    assert.deepEqual(symbolNames(shadowed), [symbol]);
    assert.ok(shadowed.urne.nodes.some(({ metadata }) => metadata?.resolution === "shadowed_import_binding"));
  }
  const ambiguousImport = succeeded(withImports({ symbol: "uncertain::visit" }));
  assert.ok(ambiguousImport.urne.nodes.some(({ metadata }) => metadata?.resolution === "ambiguous_import_binding"));
  assert.deepEqual(symbolNames(succeeded(withImports({ symbol: "nested::dispatch" }))),
    ["db::load", "nested::dispatch"]);
  assert.deepEqual(symbolNames(succeeded(withImports({ symbol: "db::load", direction: "dependents" }))),
    ["db::child::query", "db::load", "entry", "nested::dispatch"]);

  const py = (values = {}) => invoke("--doofus-code-graph", [revision], {
    schema_version: 1, entry_file: "src/python_graph.py", symbol: "run",
    direction: "dependencies", max_hops: 1, ...values,
  });
  const pyBlob = git("rev-parse", "HEAD:src/python_graph.py");
  writeFileSync(join(root, "src", "python_graph.py"), "def dirty_only(): pass\n");
  const pyRaw = py({ include_context: true });
  const pyGraph = succeeded(pyRaw);
  assert.equal(pyGraph.language, "python");
  assert.equal(pyGraph.urne.version, 2);
  assert.deepEqual(symbolNames(pyGraph), ["café", "run"]);
  assert.ok(!pyRaw.stdout.includes("dirty_only"));
  assert.ok(!pyRaw.stdout.includes("must not execute"));
  assert.ok(!pyRaw.stdout.includes("def unrelated"));
  assert.equal(py({ include_context: true }).stdout, pyRaw.stdout);
  const pySymbols = new Map(pyGraph.urne.nodes.map((node) => [node.id, node]));
  const pyCallee = pyGraph.urne.nodes.find(({ label, type }) => label === "café" && type === "code_call_site");
  assert.equal(pyCallee.metadata.resolution, "python_same_module_syntax_candidate");
  assert.equal(pyCallee.provenance.blob_oid, pyBlob);
  assert.equal(pyCallee.provenance.line, 7);
  assert.equal(pySymbols.get(pyCallee.metadata.candidate_symbol_id).label, "café");
  assert.equal(pySymbols.get(pyCallee.metadata.candidate_symbol_id).metadata.context_text,
    "def café():\n    return 1");
  assert.ok(pyGraph.urne.nodes.some(({ label, metadata }) =>
    label === "peer.read" && metadata?.resolution === "unresolved_python_attribute"));
  assert.deepEqual(symbolNames(succeeded(py({ symbol: "café", direction: "dependents" }))),
    ["café", "run"]);
  const pyShadow = succeeded(py({ symbol: "shadow" }));
  assert.deepEqual(symbolNames(pyShadow), ["shadow"]);
  assert.ok(pyShadow.urne.nodes.some(({ metadata }) =>
    metadata?.resolution === "possible_python_rebinding"));
  assert.deepEqual(symbolNames(succeeded(py({ follow_imports: true }))), ["café", "run"]);
  refused(py({ follow_modules: true }));

  const pyImports = (symbol, values = {}) => py({
    entry_file: "src/pkg/sub/main.py", symbol, follow_imports: true, max_hops: 2, ...values,
  });
  const sharedBlob = git("rev-parse", "HEAD:src/pkg/shared.py");
  writeFileSync(join(root, "src", "pkg", "shared.py"), "def dirty_only(): pass\n");
  writeFileSync(join(root, "src", "pkg", "sub", "uncommitted.py"), "def unseen(): pass\n");
  const pyRawImports = pyImports("entry", { include_context: true });
  const pyLinked = succeeded(pyRawImports);
  assert.deepEqual(symbolNames(pyLinked), ["entry", "src/pkg/shared.py::helper", "src/pkg/sub/extras.py::local"]);
  assert.equal(pyLinked.import_scan.indexed_files, 3);
  assert.equal(pyLinked.import_scan.incomplete, true);
  assert.equal(pyImports("entry", { include_context: true }).stdout, pyRawImports.stdout);
  assert.ok(!pyRawImports.stdout.includes("dirty_only"));
  assert.ok(!pyRawImports.stdout.includes("must not execute"));
  const helperDef = pyLinked.urne.nodes.find(({ label }) => label === "src/pkg/shared.py::helper");
  const importedCall = pyLinked.urne.nodes.find(({ label }) => label === "render");
  assert.equal(helperDef.provenance.blob_oid, sharedBlob);
  assert.equal(importedCall.metadata.candidate_symbol_id, helperDef.id);
  assert.equal(importedCall.metadata.resolution, "python_relative_import_syntax_candidate");
  assert.equal(importedCall.metadata.import_binding.imported_name, "helper");
  assert.equal(importedCall.metadata.import_binding.written_import_path, "..shared");
  assert.equal(importedCall.metadata.import_binding.provenance.line, 1);
  for (const label of ["decorated", "ambiguous_name", "ambiguous_path", "unseen", "absolute"]) {
    assert.equal(pyLinked.urne.nodes.find((node) => node.label === label)?.metadata.candidate_symbol_id, null, label);
  }
  assert.equal(pyLinked.urne.nodes.find(({ label }) => label === "lowest").metadata.resolution,
    "python_relative_import_syntax_candidate");
  assert.deepEqual(symbolNames(succeeded(pyImports("src/pkg/sub/extras.py::local", { direction: "dependents" }))),
    ["entry", "src/pkg/shared.py::helper", "src/pkg/sub/extras.py::local"]);
  assert.deepEqual(symbolNames(succeeded(pyImports("entry", { follow_imports: false }))), ["entry"]);
  assert.ok(succeeded(pyImports("shadow")).urne.nodes
    .some(({ metadata }) => metadata?.resolution === "possible_python_rebinding"));

  const script = (entry_file, symbol, values = {}) => invoke("--doofus-code-graph", [revision], {
    schema_version: 1, entry_file: "src/" + entry_file, symbol,
    direction: "dependencies", max_hops: 1, ...values,
  });
  const jsBlob = git("rev-parse", "HEAD:src/javascript_graph.js");
  writeFileSync(join(root, "src", "javascript_graph.js"), "function dirty_only() {}\n");
  const jsRaw = script("javascript_graph.js", "run", { include_context: true });
  const js = succeeded(jsRaw);
  assert.equal(js.language, "javascript");
  assert.equal(js.urne.version, 2);
  assert.deepEqual(symbolNames(js), ["café", "run"]);
  assert.ok(!jsRaw.stdout.includes("dirty_only"));
  assert.ok(!jsRaw.stdout.includes("must not execute"));
  assert.ok(!jsRaw.stdout.includes("function unrelated"));
  assert.equal(script("javascript_graph.js", "run", { include_context: true }).stdout, jsRaw.stdout);
  const jsSite = js.urne.nodes.find(({ type }) => type === "code_call_site");
  assert.equal(jsSite.metadata.resolution, "ecmascript_same_module_syntax_candidate");
  assert.equal(jsSite.provenance.blob_oid, jsBlob);
  assert.equal(jsSite.provenance.line, 3);
  const jsShadow = succeeded(script("javascript_graph.js", "shadow"));
  assert.deepEqual(symbolNames(jsShadow), ["shadow"]);
  assert.ok(jsShadow.urne.nodes.some(({ metadata }) => metadata?.resolution === "possible_ecmascript_rebinding"));
  assert.deepEqual(symbolNames(succeeded(script("javascript_graph.js", "café", { direction: "dependents" }))),
    ["café", "run"]);

  const ts = succeeded(script("typescript_graph.ts", "build"));
  assert.equal(ts.language, "typescript");
  assert.deepEqual(symbolNames(ts), ["build", "convert"]);
  assert.equal(ts.urne.nodes.find(({ label }) => label === "convert").provenance.line, 2);
  const tsMember = succeeded(script("typescript_graph.ts", "member"));
  assert.deepEqual(symbolNames(tsMember), ["member"]);
  assert.ok(tsMember.urne.nodes.some(({ metadata }) => metadata?.resolution === "unresolved_ecmascript_member"));
  for (const [name, language, callee] of [
    ["javascript_graph.jsx", "javascript", "text"], ["typescript_graph.tsx", "typescript", "title"],
  ]) {
    const result = succeeded(script(name, "View"));
    assert.equal(result.language, language);
    assert.deepEqual(symbolNames(result), ["View", callee]);
  }
  refused(script("typescript_graph.ts", "build", { follow_modules: true }));

  const helperBlob = git("rev-parse", "HEAD:src/script_helpers.mjs");
  writeFileSync(join(root, "src", "script_helpers.mjs"), "export const dirty_only = () => 0;\n");
  writeFileSync(join(root, "src", "script_uncommitted.js"), "export function absent() {}\n");
  const scriptImports = (symbol, values = {}) =>
    script("script_entry.ts", symbol, { follow_imports: true, max_hops: 2, ...values });
  const linksRaw = scriptImports("entry", { include_context: true });
  const links = succeeded(linksRaw);
  assert.deepEqual(symbolNames(links), ["entry", "src-old/script_leaf.tsx::leaf", "src/script_helpers.mjs::café"]);
  assert.equal(links.import_scan.indexed_files, 3);
  assert.equal(links.import_scan.incomplete, true);
  for (const marker of ["dirty_only", "must not execute", "function privateOnly"]) {
    assert.ok(!linksRaw.stdout.includes(marker));
  }
  assert.equal(scriptImports("entry", { include_context: true }).stdout, linksRaw.stdout);
  const helper = links.urne.nodes.find(({ label }) => label === "src/script_helpers.mjs::café");
  const alias = links.urne.nodes.find(({ label }) => label === "render");
  assert.equal(helper.provenance.blob_oid, helperBlob);
  assert.equal(alias.metadata.candidate_symbol_id, helper.id);
  assert.equal(alias.metadata.resolution, "ecmascript_explicit_import_syntax_candidate");
  assert.equal(alias.metadata.import_binding.imported_name, "café");
  assert.equal(alias.metadata.import_binding.written_import_path, "./script_helpers.mjs");
  assert.equal(alias.metadata.import_binding.provenance.line, 1);
  assert.equal(alias.metadata.import_binding.provenance.blob_oid, git("rev-parse", "HEAD:src/script_entry.ts"));
  for (const name of ["privateOnly", "namedDefault", "TypeOnly", "WholeType", "absent", "extensionless", "dynamic.café"]) {
    assert.equal(links.urne.nodes.find(({ label }) => label === name)?.metadata.candidate_symbol_id, null, name);
  }
  const tsShadow = succeeded(scriptImports("shadow"));
  assert.deepEqual(symbolNames(tsShadow), ["shadow"]);
  assert.ok(tsShadow.urne.nodes.some(({ metadata }) => metadata?.resolution === "possible_ecmascript_rebinding"));
  assert.deepEqual(symbolNames(succeeded(scriptImports("entry", { follow_imports: false }))), ["entry"]);
  assert.deepEqual(symbolNames(succeeded(scriptImports("src-old/script_leaf.tsx::leaf", { direction: "dependents" }))),
    ["entry", "src-old/script_leaf.tsx::leaf", "src/script_helpers.mjs::café"]);

  const graphSelection = {
    revision, query: {
      schema_version: 1, entry_file: "src/script_entry.ts", symbol: "entry",
      direction: "dependencies", max_hops: 2, follow_imports: true, include_context: true,
    },
  };
  const mixedRequest = {
    anchors: [{ artifact_sha256: digest, line: 4 }],
    surrounding_lines: 1, code_graph: graphSelection,
  };
  const reviewedRaw = packet(mixedRequest);
  const reviewed = succeeded(reviewedRaw).result;
  assert.equal(packet(mixedRequest).stdout, reviewedRaw.stdout);
  assert.equal(reviewed.evidence[0].selection, "selected");
  assert.equal(reviewed.evidence.at(-1).selection, "surrounding");
  const codeRows = reviewed.evidence.filter(({ kind }) => kind === "committed_code");
  assert.deepEqual(codeRows.map(({ symbol }) => symbol),
    ["entry", "src/script_helpers.mjs::café", "src-old/script_leaf.tsx::leaf"]);
  assert.deepEqual(codeRows.map(({ distance }) => distance), [0, 1, 2]);
  assert.equal(codeRows[1].provenance.blob_oid, helperBlob);
  assert.equal(codeRows[1].provenance.revision, revision);
  assert.equal(codeRows[1].text, "const café = () => inner() + back();");
  assert.equal(reviewed.code_graph.selection.authority, "syntactic_candidates_not_program_slicing");
  assert.equal(reviewed.code_graph.selection.source_scan_incomplete, true);
  assert.equal(reviewed.code_graph.omitted_symbols, 0);
  assert.ok(!reviewedRaw.stdout.includes("dirty_only"));
  assert.ok(!reviewedRaw.stdout.includes("must not execute"));
  assert.ok(!reviewedRaw.stdout.includes("function privateOnly"));
  assert.equal(reviewed.evidence_bytes, Buffer.byteLength(JSON.stringify(reviewed.evidence)));
  const { packet_sha256: graphDigest, ...mixedUnsigned } = reviewed;
  assert.equal(graphDigest, createHash("sha256").update(
    "doofus-task-context-packet-v1\0fixture-task\0" + JSON.stringify(mixedUnsigned),
  ).digest("hex"));
  assert.notEqual(succeeded(packet(mixedRequest, "fixture-task")).result.packet_sha256,
    succeeded(packet({ ...mixedRequest, anchors: [] }, "other-task")).result.packet_sha256);

  const sameRowsNewQuery = succeeded(packet({
    ...mixedRequest,
    code_graph: { ...graphSelection, query: { ...graphSelection.query, max_symbols: 25 } },
  })).result;
  assert.deepEqual(sameRowsNewQuery.evidence, reviewed.evidence);
  assert.notEqual(sameRowsNewQuery.packet_sha256, graphDigest);

  const refsOnly = { ...graphSelection, query: { ...graphSelection.query, include_context: false } };
  const only = succeeded(packet({ anchors: [], code_graph: refsOnly })).result;
  assert.equal(only.evidence.length, 3);
  assert.ok(only.evidence.every(({ text, snippet_truncated }) => text === undefined && snippet_truncated === undefined));
  const ref = { ...only.evidence[0], snippet_truncated: true };
  const refBudget = Buffer.byteLength(JSON.stringify([ref]));
  const refFallback = succeeded(packet({ anchors: [], code_graph: graphSelection, byte_budget: refBudget })).result;
  assert.deepEqual(refFallback.evidence, [ref]);
  assert.equal(refFallback.evidence_bytes, refBudget);
  assert.equal(refFallback.code_graph.omitted_symbols, 2);
  assert.equal(refFallback.code_graph.snippets_omitted_for_budget, 1);
  const zeroCode = succeeded(packet({ ...mixedRequest, byte_budget: oneRowBudget })).result;
  assert.equal(zeroCode.evidence[0].selection, "selected");
  assert.equal(zeroCode.code_graph.omitted_symbols, 3);
  refused(packet({ anchors: [], code_graph: { ...graphSelection, revision: "HEAD" } }));
  refused(packet({ anchors: [], code_graph: { ...graphSelection, query: { ...graphSelection.query, symbol: "missing" } } }));
  refused(packet({ anchors: [], code_graph: graphSelection }, "unknown-task"));
  refused(packet({ anchors: [{ artifact_sha256: foreign.sha, line: 1 }], code_graph: graphSelection }));

  const matcTask = {
    ...own,
    objective: "Show an empty-results message without changing normal results.",
    dependencies: ["other-task"],
    outputs: ["private.log"],
    verification_evidence: ["UNVERIFIED_TEST_CLAIM"],
  };
  setTasks([matcTask, other]);
  const ledgerBeforeCompile = readFileSync(ledger);
  const canonicalRequirements = [
    { id: "empty-message", text: "Show a helpful empty-results message.", verification_method: "Test the empty list.", mandatory: true },
    { id: "keep-results", text: "Keep existing results visible.", verification_method: "Run the normal-results test.", mandatory: true },
    { id: "short-copy", text: "Prefer a single line of text.", verification_method: "Review the label.", mandatory: false },
  ];
  const compilePrompt = (overrides = {}) => invoke("--doofus-prompt-compile", [], {
    schema_version: 1, task_id: "fixture-task", expected_ledger_revision: 1,
    model_family: "chatgpt", requirements: canonicalRequirements, ...overrides,
  });
  const originalPrompt = compilePrompt();
  const chatgpt = succeeded(originalPrompt);
  const gemini = succeeded(compilePrompt({ model_family: "gemini" }));
  const deepseek = succeeded(compilePrompt({ model_family: "deepseek" }));
  const generic = succeeded(compilePrompt({ model_family: "generic" }));
  assert.equal(compilePrompt().stdout, originalPrompt.stdout);
  assert.equal(chatgpt.kind, "doofus_prompt_compile_preview");
  assert.equal(chatgpt.execution_authorized, false);
  assert.equal(chatgpt.task_id, "fixture-task");
  assert.equal(chatgpt.ledger_revision, 1);
  assert.equal(chatgpt.canonical.objective, matcTask.objective);
  assert.deepEqual(chatgpt.canonical.dependencies, ["other-task"]);
  assert.equal(chatgpt.canonical.ui_policy, "project-ui-grammar-v1");
  assert.match(chatgpt.canonical_sha256, /^[0-9a-f]{64}$/);
  for (const profile of [chatgpt, gemini, deepseek, generic]) {
    assert.deepEqual(profile.canonical, chatgpt.canonical);
    assert.equal(profile.canonical_sha256, chatgpt.canonical_sha256);
    assert.ok(profile.compiled_prompt.includes("match the project's existing design grammar"));
    assert.ok(profile.compiled_prompt.includes("semantic theme tokens"));
    assert.ok(profile.compiled_prompt.includes("Record the reference and actual checks"));
    for (const spec of canonicalRequirements) {
      assert.ok(profile.compiled_prompt.includes(spec.id));
      assert.ok(profile.compiled_prompt.includes(spec.text));
      assert.ok(profile.compiled_prompt.includes(spec.verification_method));
    }
    assert.ok(!JSON.stringify(profile).includes("UNVERIFIED_TEST_CLAIM"));
    assert.ok(!JSON.stringify(profile).includes("private.log"));
  }
  assert.equal(new Set([chatgpt, gemini, deepseek, generic].map((p) => p.compiled_prompt)).size, 4);
  refused(compilePrompt({ expected_ledger_revision: 2 }));
  refused(compilePrompt({ task_id: "unknown" }));
  refused(compilePrompt({ model_family: "invented" }));
  refused(compilePrompt({ ui_policy: "disabled" }));
  refused(compilePrompt({ requirements: [canonicalRequirements[0], canonicalRequirements[0]] }));
  assert.deepEqual(readFileSync(ledger), ledgerBeforeCompile, "compile preview must not modify task authority");

  const persistedChecks = [
    ...canonicalRequirements.slice(0, 1),
    { ...canonicalRequirements[1], blocked_reason: "The Windows test runner is unavailable." },
  ];
  setTasks([{ ...matcTask, acceptance_requirements: persistedChecks }, other]);
  const blockedPlan = succeeded(compilePrompt({ requirements: undefined }));
  assert.equal(blockedPlan.canonical.requirements_source, "task_ledger");
  assert.deepEqual(blockedPlan.canonical.requirements, persistedChecks);
  assert.equal(blockedPlan.verification_plan_status, "blocked");
  assert.ok(blockedPlan.compiled_prompt.includes("Windows test runner is unavailable"));
  refused(compilePrompt());
  setTasks([{ ...matcTask, acceptance_requirements: canonicalRequirements }, other]);
  const readyPlan = succeeded(compilePrompt({ requirements: undefined }));
  assert.equal(readyPlan.verification_plan_status, "checks_defined");
  assert.equal(readyPlan.execution_authorized, false);

  const treeRows = [
    { id: "ui", objective: "Deliver the empty-results UI." },
    { id: "empty", parent_id: "ui", objective: "Show the message.", requirement_ids: ["empty-message"] },
    { id: "normal", parent_id: "ui", objective: "Check normal results.", depends_on: ["empty"], requirement_ids: ["keep-results"] },
  ];
  const planLedgerBefore = readFileSync(ledger);
  const compileTree = (steps, overrides = {}) => compilePrompt({
    requirements: undefined, proposed_plan: { steps }, ...overrides,
  });
  const tree = succeeded(compileTree(treeRows));
  assert.equal(tree.execution_authorized, false);
  assert.equal(tree.canonical.proposed_plan.assessment, "unverified");
  assert.deepEqual(tree.canonical.proposed_plan.completion_order, ["empty", "normal", "ui"]);
  assert.deepEqual(tree.canonical.requirements, canonicalRequirements);
  assert.equal(tree.plan_urne.version, 2);
  assert.ok(tree.plan_urne.edges.some(({ source, target, type }) =>
    source === "task:fixture-task" && target === "step:fixture-task:ui" && type === "contains"));
  assert.ok(tree.plan_urne.edges.some(({ source, target, type }) =>
    source === "step:fixture-task:normal" && target === "step:fixture-task:empty" && type === "depends_on"));
  const reorderedTree = succeeded(compileTree([...treeRows].reverse(), { model_family: "gemini" }));
  assert.equal(reorderedTree.canonical_sha256, tree.canonical_sha256);
  assert.deepEqual(reorderedTree.plan_urne, tree.plan_urne);
  const blockedTree = succeeded(compileTree(treeRows.map((step) =>
    step.id === "empty" ? { ...step, blocked_reason: "No test runner is available." } : step)));
  assert.equal(blockedTree.canonical.proposed_plan.assessment, "blocked");
  assert.equal(blockedTree.verification_plan_status, "blocked");
  assert.ok(blockedTree.canonical.proposed_plan.blockers.some((b) =>
    b.step_id === "normal" && b.code === "dependency_blocked"));
  assert.ok(blockedTree.canonical.proposed_plan.blockers.some((b) =>
    b.step_id === "ui" && b.code === "child_blocked"));
  const optionalOnly = succeeded(compileTree(treeRows.map((step) =>
    step.id === "empty" ? { ...step, requirement_ids: ["short-copy"] } : step)));
  assert.equal(optionalOnly.canonical.proposed_plan.assessment, "blocked");
  assert.ok(optionalOnly.canonical.proposed_plan.blockers.some((b) =>
    b.step_id === "empty" && b.code === "leaf_has_no_mandatory_check"));
  refused(compileTree(treeRows.map((step) =>
    step.id === "empty" ? { ...step, depends_on: ["normal"] } : step)));
  refused(compileTree(treeRows.map((step) =>
    step.id === "empty" ? { ...step, requirement_ids: ["invented-check"] } : step)));
  refused(compileTree(treeRows, { expected_ledger_revision: 2 }));
  assert.deepEqual(readFileSync(ledger), planLedgerBefore);

  const albers = (input, args = []) => spawnSync(exe, ["--doofus-albers-check", ...args], {
    input: JSON.stringify(input), encoding: "utf8", timeout: 15_000, windowsHide: true,
  });
  const workbenchPair = { foreground: "#684734", background: "#f0e2c7", distinguish_from: "#f97316" };
  const color = succeeded(albers(workbenchPair));
  assert.deepEqual(succeeded(albers(workbenchPair)), color);
  assert.equal(color.kind, "doofus_albers_color_check");
  assert.ok(Math.abs(color.report.wcag_contrast.ratio - 6.4612497309256165) < 1e-10);
  assert.equal(color.report.wcag_contrast.normal_text_aa.meets_minimum, true);
  assert.equal(color.report.state_distinguishability.meets_minimum, true);
  assert.equal(color.report.state_distinguishability.minimum_delta_e_ok, 0.08);
  assert.ok(color.report.state_distinguishability.authority.startsWith("Doofus Albers"));
  const below = succeeded(albers({ foreground: "#777", background: "#fff", distinguish_from: "#777" }));
  assert.equal(below.report.wcag_contrast.normal_text_aa.meets_minimum, false);
  assert.equal(below.report.state_distinguishability.meets_minimum, false);
  refused(albers({ ...workbenchPair, foreground: "#fffa" }));
  refused(albers({ ...workbenchPair, foreground: "var(--accent)" }));
  refused(albers({ ...workbenchPair, extra: true }));
  refused(albers({ ...workbenchPair, foreground: "x".repeat(1024) }));
  refused(albers(workbenchPair, [root]));
  assert.ok(readyPlan.compiled_prompt.includes("Use the Albers color check"));

  console.log("Packaged task-bound terminal paging and committed code indexing passed. Task-wide in-memory FTS5 search passed. Reviewable task context packet passed. Rust symbol lookup passed. Rust call-site lookup passed. Doofus Code Graph slice passed. Cross-file Rust module slice passed. Rust import alias slice passed. Python Code Graph slice passed. JavaScript, JSX, TypeScript and TSX Code Graph slices passed. Cross-file JavaScript and TypeScript import slices passed. Cross-file Python relative import slice passed. Code Graph task context packet passed. Model-aware task prompt preview passed. Registered task requirements and blockers passed. Built-in project UI grammar rule passed. Native Albers color checks passed. Proposed URNE task plan validation passed.");
} finally {
  rmSync(root, { recursive: true, force: true });
}
