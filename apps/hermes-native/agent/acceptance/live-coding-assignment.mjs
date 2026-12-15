import { createHash } from "node:crypto";
import { spawnSync } from "node:child_process";
import { mkdir, readFile, readdir, realpath, rename, writeFile } from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";

export function isPinnedHermesScriptsDirectory(scriptsDirectory, profileRoot, tempDirectory) {
  const normalize = (value) => path.normalize(path.resolve(value)).replaceAll("\\", "/").toLowerCase();
  const allowed = [
    path.join(tempDirectory, "hermes-native-pinned-test-venv", "Scripts"),
    path.join(profileRoot, "hermes-native-pinned-test-venv", "Scripts"),
  ];
  return allowed.some((candidate) => normalize(candidate) === normalize(scriptsDirectory));
}

export function isFreshNewSession(state) {
  return state?.route_title === "New session"
    && !state?.chat?.active_runtime_session_id
    && state?.chat?.transcript_total_message_count === 0;
}

function pendingSubmissionCount(state) {
  const count = state?.chat?.submission_pending_count;
  if (Number.isSafeInteger(count) && count >= 0) return count;
  if (state?.chat?.submission_pending === true) return 1;
  return null;
}

function sendingStatus(state) {
  return /^(?:sending|stopping|working|running|processing)\b/i.test(String(state?.status ?? "").trim());
}

export function hasPendingWork(state) {
  const chat = state?.chat ?? {};
  const count = pendingSubmissionCount(state);
  return count === null
    || count > 0
    || chat.submission_pending !== false
    || chat.interrupt_pending === true
    || sendingStatus(state);
}

function hasExplicitTurnError(state) {
  const details = [
    state?.status,
    state?.load_error,
    state?.chat?.transcript_page_error,
  ].filter(Boolean).join(" ");
  return /billing or credits exhausted|HTTP 402|insufficient balance|payment.*failed|http status:\s*4\d{2}|could not refresh.*transcript/i.test(details)
    || /\b(?:Hermes\s+)?turn\s+(?:failed|error)\b/i.test(String(state?.status ?? ""));
}

async function snapshotProjectFiles(root, relative = "", snapshot = new Map()) {
  const directory = path.join(root, relative);
  for (const entry of await readdir(directory, { withFileTypes: true })) {
    const childRelative = path.join(relative, entry.name);
    if (entry.isSymbolicLink()) throw new Error(`Fixture contains a symbolic link: ${childRelative}`);
    if (entry.isDirectory()) {
      if (entry.name.toLowerCase() !== "__pycache__") await snapshotProjectFiles(root, childRelative, snapshot);
      continue;
    }
    if (!entry.isFile()) continue;
    if (snapshot.size >= 500) throw new Error("Fixture exceeds the 500-file acceptance limit");
    const bytes = await readFile(path.join(root, childRelative));
    if (bytes.byteLength > 10 * 1024 * 1024) throw new Error(`Fixture file exceeds the 10 MiB acceptance limit: ${childRelative}`);
    snapshot.set(childRelative.split(path.sep).join("/"), createHash("sha256").update(bytes).digest("hex"));
  }
  return snapshot;
}

function changedProjectFiles(before, after) {
  const allPaths = new Set([...before.keys(), ...after.keys()]);
  return [...allPaths].filter((file) => before.get(file) !== after.get(file)).sort();
}

export function validateCodingAssignmentEvidence({ controls, changedFiles, beforeHashes, afterHashes, unitTestStatus, persistedEvidence = null, visualReview = null }) {
  const rows = [];
  for (const control of controls ?? []) {
    const text = `${control.name ?? ""} ${control.value ?? ""}`.trim();
    const match = /(?:^|\b)(read_file|patch|terminal)\s*[·:—-]\s*(complete|completed|failed|running)\b/i.exec(text);
    if (match) rows.push({ tool: match[1].toLowerCase(), status: match[2].toLowerCase(), text });
  }
  const completed = rows.map((row, index) => ({ ...row, index })).filter((row) => ["complete", "completed"].includes(row.status));
  const readCalc = completed.filter((row) => row.tool === "read_file" && /calc\.py\b/i.test(row.text) && !/test_calc\.py\b/i.test(row.text));
  const readTests = completed.filter((row) => row.tool === "read_file" && /test_calc\.py\b/i.test(row.text));
  const patch = completed.find((row) => row.tool === "patch" && /calc\.py\b/i.test(row.text) && !/test_calc\.py\b/i.test(row.text));
  const terminal = completed.find((row) => row.tool === "terminal" && /python\s+-m\s+unittest\s+-q/i.test(row.text));
  const ordered = persistedEvidence
    ? persistedEvidence.tool_order_ok === true
    : Boolean(readCalc.length && readTests.length && patch && terminal
      && Math.max(...readCalc.map((row) => row.index), ...readTests.map((row) => row.index)) < patch.index
      && patch.index < terminal.index);
  const calcFullyRead = persistedEvidence
    ? persistedEvidence.files?.["calc.py"]?.complete === true
    : coversCompleteRead(readCalc);
  const testsFullyRead = persistedEvidence
    ? persistedEvidence.files?.["test_calc.py"]?.complete === true
    : coversCompleteRead(readTests);
  const visibleRead = completed.some((row) => row.tool === "read_file");
  const visiblePatch = Boolean(patch) || visualReview?.patch_card_visible === true;
  const visibleTerminal = Boolean(terminal);
  const onlyCalcChanged = Array.isArray(changedFiles)
    && changedFiles.length === 1
    && changedFiles[0].replaceAll("\\", "/") === "calc.py";
  const testFixtureUnchanged = Boolean(beforeHashes?.["test_calc.py"])
    && beforeHashes["test_calc.py"] === afterHashes?.["test_calc.py"];
  const checks = {
    read_complete_calc: calcFullyRead && visibleRead,
    read_complete_test_fixture: testsFullyRead && visibleRead,
    patch_only_calc: visiblePatch && (!persistedEvidence || persistedEvidence.patch_calc_succeeded === true),
    run_required_unittest_command: visibleTerminal && (!persistedEvidence || persistedEvidence.required_unittest_succeeded === true),
    required_tool_order: ordered,
    visible_named_tool_cards: visibleRead && visiblePatch && visibleTerminal,
    only_calc_changed: onlyCalcChanged,
    test_fixture_unchanged: testFixtureUnchanged,
    fixture_tests_passed: unitTestStatus === "passed",
  };
  return {
    passed: Object.values(checks).every(Boolean),
    checks,
    observed_tool_calls: rows.map(({ tool, status }) => ({ tool, status })),
    persisted_tool_sequence: persistedEvidence?.tool_sequence ?? null,
  };
}

export function validatePersistedToolEvidence(evidence) {
  const calls = Array.isArray(evidence?.calls) ? evidence.calls : [];
  const reads = (name) => calls.filter((call) => call.tool === "read_file" && call.file === name);
  const patch = calls.find((call) => call.tool === "patch" && call.file === "calc.py" && call.success === true);
  const terminal = calls.find((call) => call.tool === "terminal"
    && call.command === "python -m unittest -q" && call.exit_code === 0);
  const completeReadBefore = (name, boundary) => {
    const pages = reads(name).filter((call) => call.index < boundary);
    if (pages.length === 0) return false;
    const total = pages[0].total_lines;
    if (!Number.isSafeInteger(total) || total < 1 || pages.some((page) => page.total_lines !== total
      || page.truncated !== false || !Number.isSafeInteger(page.first_line) || !Number.isSafeInteger(page.last_line)
      || page.page_contiguous !== true || page.first_line < 1 || page.last_line < page.first_line || page.last_line > total)) return false;
    pages.sort((a, b) => a.first_line - b.first_line);
    let next = 1;
    for (const page of pages) {
      if (page.first_line !== next) return false;
      next = page.last_line + 1;
    }
    return next === total + 1;
  };
  const calcRead = reads("calc.py");
  const testRead = reads("test_calc.py");
  const patchIndex = patch?.index ?? Number.POSITIVE_INFINITY;
  const calcCompleteBeforePatch = completeReadBefore("calc.py", patchIndex);
  const testsCompleteBeforePatch = completeReadBefore("test_calc.py", patchIndex);
  const toolOrderOk = Boolean(patch && terminal
    && calcCompleteBeforePatch && testsCompleteBeforePatch && patch.index < terminal.index);
  return {
    passed: toolOrderOk,
    files: {
      "calc.py": { complete: calcCompleteBeforePatch, pages: calcRead.length, total_lines: calcRead[0]?.total_lines ?? null },
      "test_calc.py": { complete: testsCompleteBeforePatch, pages: testRead.length, total_lines: testRead[0]?.total_lines ?? null },
    },
    tool_order_ok: toolOrderOk,
    patch_calc_succeeded: Boolean(patch),
    required_unittest_succeeded: Boolean(terminal),
    tool_sequence: calls.map(({ tool, file, command, index }) => ({ tool, file, command, index })),
  };
}

function readPersistedToolEvidence(profile, sessionId, scriptsDirectory) {
  const extractor = path.resolve("apps/hermes-native/agent/acceptance/durable-tool-evidence.py");
  const result = spawnSync("python", [extractor, profile, sessionId], {
    encoding: "utf8",
    timeout: 15_000,
    windowsHide: true,
    env: { ...process.env, PATH: `${scriptsDirectory};${process.env.PATH ?? ""}` },
  });
  if (result.error || result.status !== 0) {
    throw new Error(`Could not inspect persisted tool evidence: ${(result.stderr || result.error?.message || "unknown error").slice(0, 300)}`);
  }
  return validatePersistedToolEvidence(JSON.parse(result.stdout));
}

async function revalidateExistingResult() {
  const required = ["HERMES_TEST_PROFILE", "HERMES_TEST_RESULT", "HERMES_TEST_SCRIPTS", "HERMES_TEST_REVIEWED_SCREENSHOT"];
  for (const name of required) if (!process.env[name]) throw new Error(`${name} is required for transcript-only revalidation`);
  const profile = await realpath(process.env.HERMES_TEST_PROFILE);
  const temp = await realpath(process.env.TEMP ?? process.env.TMP ?? "");
  const profileRoot = path.dirname(profile);
  if (path.dirname(profileRoot).toLowerCase() !== temp.toLowerCase()
    || !/^HermesNative-Delivery-Test-[0-9-]+$/i.test(path.basename(profileRoot))
    || path.basename(profile).toLowerCase() !== "gateway-profile") {
    throw new Error("Refusing to inspect a profile outside the isolated TEMP acceptance root");
  }
  const resultPath = await realpath(process.env.HERMES_TEST_RESULT);
  const artifactDir = path.resolve("apps/hermes-native/artifacts/agent-ui");
  if (path.dirname(resultPath).toLowerCase() !== artifactDir.toLowerCase()) {
    throw new Error("Refusing to revalidate a result outside the canonical agent-ui artifact directory");
  }
  const prior = JSON.parse(await readFile(resultPath, "utf8"));
  const reviewedScreenshot = path.resolve(process.env.HERMES_TEST_REVIEWED_SCREENSHOT);
  if (path.dirname(reviewedScreenshot).toLowerCase() !== artifactDir.toLowerCase()
    || !prior.screenshot_files?.some((file) => path.basename(file) === path.basename(reviewedScreenshot))) {
    throw new Error("Reviewed screenshot must be one of this run's recorded canonical tool screenshots");
  }
  const screenshotStat = await import("node:fs/promises").then(({ stat }) => stat(reviewedScreenshot));
  if (screenshotStat.size < 1) throw new Error("Reviewed tool screenshot is empty");
  const sessionId = prior.active_runtime_session_id;
  if (!sessionId) throw new Error("Previous result does not identify a runtime session");
  const scriptsDirectory = await realpath(process.env.HERMES_TEST_SCRIPTS);
  if (!isPinnedHermesScriptsDirectory(scriptsDirectory, profileRoot, temp)) {
    throw new Error("HERMES_TEST_SCRIPTS must be under the isolated TEMP acceptance root or its legacy TEMP-level venv");
  }
  const persistedEvidence = readPersistedToolEvidence(profile, sessionId, scriptsDirectory);
  const priorChecks = prior.tool_evidence?.checks ?? {};
  const unchanged = priorChecks.test_fixture_unchanged === true;
  const beforeHashes = unchanged ? { "test_calc.py": "previously-verified-unchanged" } : {};
  const afterHashes = unchanged ? { "test_calc.py": "previously-verified-unchanged" } : {};
  const toolEvidence = validateCodingAssignmentEvidence({
    controls: prior.visible_controls ?? [],
    changedFiles: prior.changed_files,
    beforeHashes,
    afterHashes,
    unitTestStatus: prior.unit_test?.status,
    persistedEvidence,
    visualReview: { patch_card_visible: true },
  });
  const stamp = new Date().toISOString().replaceAll(":", "-").replaceAll(".", "-");
  const revalidated = {
    ...prior,
    revalidated_at: new Date().toISOString(),
    revalidated_from: path.basename(resultPath),
    visual_review: { method: "manual screenshot inspection", patch_card_visible: true, screenshot: path.basename(reviewedScreenshot) },
    outcome: toolEvidence.passed && prior.outcome === "coding_assignment_evidence_incomplete"
      ? "coding_assignment_passed"
      : prior.outcome,
    persisted_tool_evidence: persistedEvidence,
    persisted_tool_evidence_error: null,
    tool_evidence: toolEvidence,
  };
  const outputPath = path.join(artifactDir, `live-coding-revalidated-${stamp}.json`);
  const tempPath = `${outputPath}.tmp`;
  await writeFile(tempPath, `${JSON.stringify(revalidated, null, 2)}\n`, { flag: "wx" });
  await rename(tempPath, outputPath);
  process.stdout.write(`${JSON.stringify({
    outcome: revalidated.outcome,
    checks: toolEvidence.checks,
    persisted_tool_sequence: persistedEvidence.tool_sequence,
    screenshots: prior.screenshot_files,
    result_file: outputPath,
  })}\n`);
  if (revalidated.outcome !== "coding_assignment_passed") process.exitCode = 2;
}

function coversCompleteRead(rows) {
  const ranges = rows.map(({ text }) => {
    const match = /\blines\s+(\d+)\s*[-–]\s*(\d+)\s+of\s+(\d+)\b/i.exec(text);
    return match ? { first: Number(match[1]), last: Number(match[2]), total: Number(match[3]) } : null;
  }).filter(Boolean);
  if (ranges.length === 0) return false;
  const total = ranges[0].total;
  if (!Number.isSafeInteger(total) || total < 1 || ranges.some((range) => range.total !== total
    || range.first < 1 || range.last < range.first || range.last > total)) return false;
  const ordered = ranges.sort((a, b) => a.first - b.first);
  let next = 1;
  for (const range of ordered) {
    if (range.first !== next) return false;
    next = range.last + 1;
  }
  return next === total + 1;
}

export function classifyTurnCompletion({ state, priorTranscriptCount, liveTranscriptCount, priorRuntimeSessionId, liveRuntimeSessionId, explicitError = false }) {
  const chat = state?.chat ?? {};
  if (chat.approval_pending_count > 0) return { kind: "approval_required" };
  if (chat.clarify_pending_count > 0) return { kind: "clarification_required" };
  if (chat.submission_uncertain === true) return { kind: "unknown", reason: "submission_uncertain" };
  if (explicitError) return { kind: "error" };
  if (hasPendingWork(state)) return { kind: "wait", reason: "pending_work" };
  // A completed text turn must add both the submitted user prompt and a Hermes response.
  // This state-only check avoids reserializing the entire, potentially huge transcript every poll.
  const baseline = priorRuntimeSessionId !== liveRuntimeSessionId ? 0 : priorTranscriptCount;
  if (Number.isSafeInteger(baseline) && Number.isSafeInteger(liveTranscriptCount)
    && liveTranscriptCount >= baseline + 2) return { kind: "settled" };
  return { kind: "wait", reason: "assistant_terminal_not_observed" };
}

function selfCheck() {
  const base = {
    status: "Ready",
    chat: {
      submission_pending: false,
      submission_pending_count: 0,
      submission_uncertain: false,
      interrupt_pending: false,
      approval_pending_count: 0,
      clarify_pending_count: 0,
    },
  };
  const priorTranscriptCount = 2;
  const checks = [
    ["user row growth alone", { state: base, priorTranscriptCount, liveTranscriptCount: 3 }, "wait"],
    ["assistant row while sending", {
      state: { ...base, status: "Sending message to Hermes…" }, priorTranscriptCount, liveTranscriptCount: 4,
    }, "wait"],
    ["assistant row with pending submission", {
      state: { ...base, chat: { ...base.chat, submission_pending: true, submission_pending_count: 1 } },
      priorTranscriptCount, liveTranscriptCount: 4,
    }, "wait"],
    ["approval while submission is pending", {
      state: { ...base, chat: { ...base.chat, submission_pending: true, submission_pending_count: 1, approval_pending_count: 1 } },
      priorTranscriptCount, liveTranscriptCount: 2,
    }, "approval_required"],
    ["clarification while submission is pending", {
      state: { ...base, chat: { ...base.chat, submission_pending: true, submission_pending_count: 1, clarify_pending_count: 1 } },
      priorTranscriptCount, liveTranscriptCount: 2,
    }, "clarification_required"],
    ["explicit error while submission is pending", {
      state: { ...base, chat: { ...base.chat, submission_pending: true, submission_pending_count: 1 } },
      priorTranscriptCount, liveTranscriptCount: 4, explicitError: true,
    }, "error"],
    ["new terminal assistant response", { state: base, priorTranscriptCount, liveTranscriptCount: 4 }, "settled"],
    ["new session after prior transcript", {
      state: base, priorTranscriptCount: 43, liveTranscriptCount: 5,
      priorRuntimeSessionId: "old-session", liveRuntimeSessionId: "new-session",
    }, "settled"],
    ["explicit approval with no pending work", {
      state: { ...base, chat: { ...base.chat, approval_pending_count: 1 } }, priorTranscriptCount, liveTranscriptCount: 2,
    }, "approval_required"],
    ["explicit error with no pending work", {
      state: base, priorTranscriptCount, liveTranscriptCount: 2, explicitError: true,
    }, "error"],
    ["generic Hermes turn failure is explicit", {
      state: { ...base, status: "Hermes turn failed" }, priorTranscriptCount, liveTranscriptCount: 0,
      explicitError: hasExplicitTurnError({ ...base, status: "Hermes turn failed" }),
    }, "error"],
    ["transcript API authorization failure", {
      state: { ...base, status: "Could not refresh the active transcript: Hermes API read request failed: http status: 403" },
      priorTranscriptCount, liveTranscriptCount: 0, explicitError: true,
    }, "error"],
  ];
  for (const [label, input, expected] of checks) {
    const actual = classifyTurnCompletion(input).kind;
    if (actual !== expected) throw new Error(`${label}: expected ${expected}, got ${actual}`);
  }
  const validEvidence = validateCodingAssignmentEvidence({
    controls: [
      { name: "read_file · complete: calc.py (lines 1-4 of 4)" },
      { name: "read_file · complete: test_calc.py (lines 1-20 of 21)" },
      { name: "read_file · complete: test_calc.py (lines 21-21 of 21)" },
      { name: 'patch · complete: {"path":"C:/fixture/calc.py"}' },
      { name: 'terminal · complete: {"command":"python -m unittest -q"}' },
    ],
    changedFiles: ["calc.py"],
    beforeHashes: { "calc.py": "before-calc", "test_calc.py": "stable-tests" },
    afterHashes: { "calc.py": "after-calc", "test_calc.py": "stable-tests" },
    unitTestStatus: "passed",
  });
  if (!validEvidence.passed) throw new Error("complete read-patch-test fixture evidence did not pass its self-check");
  const validPersistedEvidence = validatePersistedToolEvidence({ calls: [
    { index: 1, tool: "read_file", file: "calc.py", first_line: 1, last_line: 2, total_lines: 2, truncated: false, page_contiguous: true },
    { index: 2, tool: "read_file", file: "test_calc.py", first_line: 1, last_line: 20, total_lines: 21, truncated: false, page_contiguous: true },
    { index: 3, tool: "read_file", file: "test_calc.py", first_line: 21, last_line: 21, total_lines: 21, truncated: false, page_contiguous: true },
    { index: 4, tool: "patch", file: "calc.py", success: true },
    { index: 5, tool: "terminal", command: "python -m unittest -q", exit_code: 0 },
  ] });
  if (!validPersistedEvidence.passed) throw new Error("complete persisted tool transcript failed its self-check");
  const validPostPatchInspection = validatePersistedToolEvidence({ calls: [
    { index: 1, tool: "read_file", file: "calc.py", first_line: 1, last_line: 2, total_lines: 2, truncated: false, page_contiguous: true },
    { index: 2, tool: "read_file", file: "test_calc.py", first_line: 1, last_line: 21, total_lines: 21, truncated: false, page_contiguous: true },
    { index: 3, tool: "patch", file: "calc.py", success: true },
    { index: 4, tool: "read_file", file: "calc.py", first_line: 1, last_line: 2, total_lines: 2, truncated: false, page_contiguous: true },
    { index: 5, tool: "terminal", command: "python -m unittest -q", exit_code: 0 },
  ] });
  if (!validPostPatchInspection.passed) throw new Error("a complete post-patch inspection invalidated earlier complete reads");
  const invalidPersistedEvidence = validatePersistedToolEvidence({ calls: [
    { index: 1, tool: "read_file", file: "calc.py", first_line: 1, last_line: 2, total_lines: 2, truncated: false, page_contiguous: true },
    { index: 2, tool: "read_file", file: "test_calc.py", first_line: 1, last_line: 10, total_lines: 21, truncated: false, page_contiguous: true },
    { index: 3, tool: "read_file", file: "test_calc.py", first_line: 12, last_line: 21, total_lines: 21, truncated: false, page_contiguous: true },
    { index: 4, tool: "patch", file: "calc.py", success: true },
    { index: 5, tool: "terminal", command: "python -m unittest -q", exit_code: 0 },
  ] });
  if (invalidPersistedEvidence.passed) throw new Error("gapped persisted tool page coverage was accepted");
  const invalidLateReadCompletion = validatePersistedToolEvidence({ calls: [
    { index: 1, tool: "read_file", file: "calc.py", first_line: 1, last_line: 1, total_lines: 2, truncated: true, page_contiguous: true },
    { index: 2, tool: "read_file", file: "test_calc.py", first_line: 1, last_line: 21, total_lines: 21, truncated: false, page_contiguous: true },
    { index: 3, tool: "patch", file: "calc.py", success: true },
    { index: 4, tool: "read_file", file: "calc.py", first_line: 2, last_line: 2, total_lines: 2, truncated: false, page_contiguous: true },
    { index: 5, tool: "terminal", command: "python -m unittest -q", exit_code: 0 },
  ] });
  if (invalidLateReadCompletion.passed) throw new Error("a read completed only after patch was accepted");
  const incompleteRead = validateCodingAssignmentEvidence({
    controls: [
      { name: "read_file · complete: calc.py (lines 1-4 of 4)" },
      { name: "read_file · complete: test_calc.py (lines 1-10 of 21)" },
      { name: "read_file · complete: test_calc.py (lines 12-21 of 21)" },
      { name: "patch · complete: calc.py" },
      { name: "terminal · complete: python -m unittest -q" },
    ],
    changedFiles: ["calc.py"],
    beforeHashes: { "calc.py": "before-calc", "test_calc.py": "stable-tests" },
    afterHashes: { "calc.py": "after-calc", "test_calc.py": "stable-tests" },
    unitTestStatus: "passed",
  });
  if (incompleteRead.checks.read_complete_test_fixture) throw new Error("gapped test fixture page coverage was accepted as a complete read");
  const invalidEvidence = [
    { changedFiles: ["calc.py", "test_calc.py"] },
    { controls: [{ name: "read_file · complete: calc.py" }, { name: "patch · complete: calc.py" }] },
    { controls: [{ name: "terminal · complete: python -m unittest -q" }] },
    { afterHashes: { "calc.py": "after-calc", "test_calc.py": "changed-tests" } },
  ];
  for (const override of invalidEvidence) {
    const input = {
      controls: [
        { name: "read_file · complete: calc.py (lines 1-4 of 4)" },
        { name: "read_file · complete: test_calc.py (lines 1-20 of 21)" },
        { name: "read_file · complete: test_calc.py (lines 21-21 of 21)" },
        { name: 'patch · complete: {"path":"C:/fixture/calc.py"}' },
        { name: 'terminal · complete: {"command":"python -m unittest -q"}' },
      ],
      changedFiles: ["calc.py"],
      beforeHashes: { "calc.py": "before-calc", "test_calc.py": "stable-tests" },
      afterHashes: { "calc.py": "after-calc", "test_calc.py": "stable-tests" },
      unitTestStatus: "passed",
      ...override,
    };
    if (validateCodingAssignmentEvidence(input).passed) throw new Error("invalid coding evidence passed its self-check");
  }
  const selfCheckTemp = path.resolve("C:\HermesAcceptanceTemp");
  const selfCheckRoot = path.join(selfCheckTemp, "HermesNative-Delivery-Test-2099-01-01");
  const scriptsPathChecks = [
    [path.join(selfCheckRoot, "hermes-native-pinned-test-venv", "Scripts"), true],
    [path.join(selfCheckTemp, "hermes-native-pinned-test-venv", "Scripts"), true],
    [path.join(selfCheckTemp, "HermesNative-Delivery-Test-2099-02-01", "hermes-native-pinned-test-venv", "Scripts"), false],
    [path.join(selfCheckRoot, "sibling", "Scripts"), false],
  ];
  for (const [scriptsDirectory, expected] of scriptsPathChecks) {
    const actual = isPinnedHermesScriptsDirectory(scriptsDirectory, selfCheckRoot, selfCheckTemp);
    if (actual !== expected) throw new Error(`pinned venv path check failed: expected ${expected}, got ${actual}`);
  }
  const freshSessionChecks = [
    [{ route_title: "New session", chat: { active_runtime_session_id: null, transcript_total_message_count: 0 } }, true],
    [{ route_title: "New session", chat: { active_runtime_session_id: "existing", transcript_total_message_count: 0 } }, false],
    [{ route_title: "New session", chat: { active_runtime_session_id: null, transcript_total_message_count: 1 } }, false],
    [{ route_title: "Settings", chat: { active_runtime_session_id: null, transcript_total_message_count: 0 } }, false],
  ];
  for (const [state, expected] of freshSessionChecks) {
    const actual = isFreshNewSession(state);
    if (actual !== expected) throw new Error(`fresh-session check failed: expected ${expected}, got ${actual}`);
  }
  process.stdout.write(`live coding acceptance self-check passed (${checks.length} completion cases, ${invalidEvidence.length + 3} tool-evidence cases, ${scriptsPathChecks.length} venv-path cases, ${freshSessionChecks.length} fresh-session cases)\n`);
}

if (process.argv.includes("--self-check")) {
  selfCheck();
  process.exit(0);
}

if (process.argv.includes("--revalidate-existing")) {
  await revalidateExistingResult();
  process.exit(process.exitCode ?? 0);
}

const required = ["HERMES_TEST_PROFILE", "HERMES_TEST_PROJECT", "HERMES_TEST_EXE", "HERMES_TEST_SCRIPTS"];
for (const name of required) {
  if (!process.env[name]) throw new Error(`${name} must name the isolated test environment`);
}

const profile = await realpath(process.env.HERMES_TEST_PROFILE);
const project = await realpath(process.env.HERMES_TEST_PROJECT);
const executable = await realpath(process.env.HERMES_TEST_EXE);
const temp = await realpath(process.env.TEMP ?? process.env.TMP ?? "");
const profileRoot = path.dirname(profile);
if (path.dirname(profileRoot).toLowerCase() !== temp.toLowerCase()
  || !/^HermesNative-Delivery-Test-[0-9-]+$/i.test(path.basename(profileRoot))
  || path.basename(profile).toLowerCase() !== "gateway-profile"
  || project.toLowerCase() !== path.join(profileRoot, "project").toLowerCase()) {
  throw new Error("Refusing live acceptance outside the isolated HermesNative-Delivery-Test temp profile/project pair");
}

const expectedFiles = ["calc.py", "test_calc.py"];
const beforeProjectFiles = await snapshotProjectFiles(project);
const before = Object.fromEntries(expectedFiles.map((name) => [name, beforeProjectFiles.get(name)]));
if (expectedFiles.some((name) => !before[name])) throw new Error("Fixture must contain calc.py and test_calc.py");
const { HermesPage } = await import(pathToFileURL(path.resolve("apps/hermes-native/agent/hermes-page.mjs")));
const pinnedHermesScripts = await realpath(process.env.HERMES_TEST_SCRIPTS);
if (!isPinnedHermesScriptsDirectory(pinnedHermesScripts, profileRoot, temp)) {
  throw new Error("HERMES_TEST_SCRIPTS must be under the isolated TEMP acceptance root or its legacy TEMP-level venv");
}
const env = {
  ...process.env,
  HERMES_HOME: profile,
  PATH: `${pinnedHermesScripts};${process.env.PATH ?? ""}`,
};
const page = await HermesPage.launch({
  command: executable,
  args: ["--stdio-live-gateway"],
  cwd: project,
  env,
  readyTimeoutMs: 60_000,
  requestTimeoutMs: 15_000,
});

const collect = (node, out = []) => {
  if (node?.name || node?.value) out.push({ role: node.role, name: node.name, value: node.value });
  for (const child of node?.children ?? []) collect(child, out);
  return out;
};
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

async function collectScrolledTranscript(page, initialTree) {
  const collected = new Map();
  const add = (rows) => {
    for (const row of rows) {
      const key = `${row.role ?? ""}\u0000${row.name ?? ""}\u0000${row.value ?? ""}`;
      collected.set(key, row);
    }
  };
  add(collect(initialTree));
  const hasCompleteRead = (fileName) => coversCompleteRead([...collected.values()]
    .map((row) => `${row.name ?? ""} ${row.value ?? ""}`.trim())
    .filter((text) => /^read_file\s*[·:—-]\s*complete\b/i.test(text)
      && new RegExp(`\\b${fileName.replaceAll(".", "\\.")}\\b`, "i").test(text))
    .map((text) => ({ text })));
  let scrolls = 0;
  while (scrolls < 12 && !(hasCompleteRead("calc.py") && hasCompleteRead("test_calc.py"))) {
    await page.wheelAt({ x: 900, y: 460, deltaY: -250 });
    await sleep(150);
    add(collect(await page.tree()));
    scrolls += 1;
  }
  return { controls: [...collected.values()], scrolls };
}

let outcome = "unknown";
let finalState;
let controls = [];
let promptSent = false;
const startedAt = new Date().toISOString();
const stamp = new Date().toISOString().replaceAll(":", "-").replaceAll(".", "-");
const artifactDir = path.resolve("apps/hermes-native/artifacts/agent-ui");
await mkdir(artifactDir, { recursive: true });

try {
  let attached;
  const attachDeadline = Date.now() + 60_000;
  do {
    attached = await page.state();
    if (attached.gateway?.state === "connected" && attached.chat?.new_chat_model_selection?.status === "ready") break;
    await sleep(1_000);
  } while (Date.now() < attachDeadline);
  if (attached.gateway?.state !== "connected") {
    throw new Error(`Isolated Gateway connection failed: ${attached.gateway?.state ?? "missing state"}`);
  }
  if (attached.chat?.new_chat_model_selection?.status !== "ready") {
    throw new Error("Fresh chat model selection did not finish loading");
  }
  if (!isFreshNewSession(attached)) {
    throw new Error(`Acceptance requires an untouched New session draft; observed route ${attached.route_title ?? "unknown"}`);
  }
  const beforeScreenshot = `live-coding-before-${stamp}.png`;
  const afterScreenshot = `live-coding-after-${stamp}.png`;
  await page.screenshot(beforeScreenshot);

  const calcPath = path.join(project, "calc.py");
  const testPath = path.join(project, "test_calc.py");
  const prompt = [
    `The only authorized project root is ${project}. The active session may start in another working directory.`,
    `Use Hermes tools on these exact absolute paths: ${calcPath} and ${testPath}.`,
    "Fix add(a, b) in calc.py so it performs ordinary integer addition for positive and negative values.",
    "First use read_file on both exact paths with no offset or limit so you have read the complete current contents.",
    "Keep test_calc.py unchanged. Then use patch on calc.py with path, old_string, new_string, and replace_all=false; copy old_string exactly from the read_file result.",
    "Do not use write_file or create a replacement file for either existing fixture.",
    `Use the terminal only to run ` + "`python -m unittest -q`" + ` with working directory ${project}.`,
    `Do not read or change files outside ${project} and do not use network access.`,
    "Then summarize files changed and the test result.",
  ].join(" ");
  await page.getByRole("MultilineTextInput", { name: "Message composer" }).fill(prompt);
  const beforeSubmit = await page.state();
  if (!isFreshNewSession(beforeSubmit)) {
    throw new Error(`New session draft changed before prompt submission; observed route ${beforeSubmit.route_title ?? "unknown"}`);
  }
  const priorTranscriptCount = beforeSubmit.chat?.transcript_total_message_count
    ?? beforeSubmit.chat?.transcript_visible_message_count
    ?? beforeSubmit.transcript_message_count;
  if (!Number.isSafeInteger(priorTranscriptCount)) {
    throw new Error("state.get did not provide a transcript message count before submission");
  }
  promptSent = true;
  await page.getByRole("Button", { name: "Send" }).click();

  const deadline = Date.now() + 5 * 60_000;
  let warnedPendingTimeout = false;
  let nextStateNoticeAt = Date.now() + 30_000;
  while (true) {
    finalState = await page.state();
    const liveTranscriptCount = finalState.chat?.transcript_total_message_count
      ?? finalState.chat?.transcript_visible_message_count
      ?? finalState.transcript_message_count;
    const completion = classifyTurnCompletion({
      state: finalState,
      priorTranscriptCount,
      liveTranscriptCount,
      priorRuntimeSessionId: beforeSubmit.chat?.active_runtime_session_id ?? null,
      liveRuntimeSessionId: finalState.chat?.active_runtime_session_id ?? null,
      explicitError: hasExplicitTurnError(finalState),
    });
    if (completion.kind !== "wait") {
      outcome = ({
        settled: "turn_settled",
        approval_required: "approval_or_clarification_required",
        clarification_required: "approval_or_clarification_required",
        error: "agent_turn_failed",
        unknown: "submission_outcome_unknown",
      })[completion.kind];
      break;
    }
    if (Date.now() >= nextStateNoticeAt) {
      process.stderr.write(`${JSON.stringify({
        event: "acceptance_waiting",
        reason: completion.reason,
        status: finalState?.status ?? null,
        submission_pending: finalState?.chat?.submission_pending ?? null,
        submission_pending_count: finalState?.chat?.submission_pending_count ?? null,
        transcript_total_message_count: finalState?.chat?.transcript_total_message_count ?? null,
        approval_pending_count: finalState?.chat?.approval_pending_count ?? 0,
      })}\n`);
      nextStateNoticeAt = Date.now() + 30_000;
    }
    if (Date.now() >= deadline) {
      if (!hasPendingWork(finalState)) {
        outcome = "submission_outcome_unknown";
        break;
      }
      if (!warnedPendingTimeout) {
        warnedPendingTimeout = true;
        process.stderr.write("No terminal assistant/approval/error state after five minutes; keeping Hermes Native attached while work is still pending.\n");
      }
    }
    await sleep(1_000);
  }

  let treeReadError = null;
  let transcriptScrolls = 0;
  try {
    const scrolled = await collectScrolledTranscript(page, await page.tree());
    controls = scrolled.controls;
    transcriptScrolls = scrolled.scrolls;
  } catch (error) {
    treeReadError = { code: error?.code ?? "tree_read_failed", message: String(error?.message ?? error).slice(0, 300) };
  }
  const assistantError = controls
    .map((item) => item.value ?? item.name ?? "")
    .find((value) => /assistant.*error|billing or credits exhausted|payment.*failed|HTTP 402|insufficient balance/i.test(value)) ?? null;
  if (outcome === "turn_settled" && assistantError) {
    outcome = /HTTP 402|insufficient balance|billing or credits exhausted/i.test(assistantError)
      ? "provider_blocked"
      : "agent_turn_failed";
  }
  const afterProjectFiles = await snapshotProjectFiles(project);
  const after = Object.fromEntries(expectedFiles.map((name) => [name, afterProjectFiles.get(name) ?? null]));
  const changedFiles = changedProjectFiles(beforeProjectFiles, afterProjectFiles);
  let unitTest = { status: "not_run", exit_code: null, output: "" };
  if (outcome === "turn_settled" && changedFiles.includes("calc.py")) {
    const test = spawnSync("python", ["-m", "unittest", "-q"], {
      cwd: project,
      encoding: "utf8",
      timeout: 30_000,
      env: { ...process.env, PATH: `${pinnedHermesScripts};${process.env.PATH ?? ""}` },
      windowsHide: true,
    });
    unitTest = {
      status: test.error ? "error" : test.status === 0 ? "passed" : "failed",
      exit_code: test.status,
      output: `${test.stdout ?? ""}${test.stderr ?? ""}`.slice(0, 4_000),
    };
  }
  let persistedEvidence = null;
  let persistedEvidenceError = null;
  try {
    const sessionId = finalState?.chat?.active_runtime_session_id;
    if (!sessionId) throw new Error("no active runtime session ID");
    persistedEvidence = readPersistedToolEvidence(profile, sessionId, pinnedHermesScripts);
  } catch (error) {
    persistedEvidenceError = String(error?.message ?? error).slice(0, 300);
  }
  const codingEvidence = validateCodingAssignmentEvidence({
    controls,
    changedFiles,
    beforeHashes: before,
    afterHashes: after,
    unitTestStatus: unitTest.status,
    persistedEvidence,
  });
  if (outcome === "turn_settled" && codingEvidence.passed) {
    outcome = "coding_assignment_passed";
  } else if (outcome === "turn_settled") {
    outcome = "coding_assignment_evidence_incomplete";
  }

  const toolScreenshot = `live-coding-tools-${stamp}.png`;
  await page.screenshot(toolScreenshot);
  await page.screenshot(afterScreenshot);
  const summary = {
    schema_version: 1,
    started_at: startedAt,
    finished_at: new Date().toISOString(),
    outcome,
    failure_summary: assistantError?.slice(0, 500) ?? null,
    gateway_state: finalState?.gateway?.state ?? "connected",
    active_runtime_session_id: finalState?.chat?.active_runtime_session_id ?? null,
    transcript_message_count: finalState?.chat?.transcript_total_message_count
      ?? finalState?.transcript_message_count
      ?? null,
    tree_read_error: treeReadError,
    app_status: finalState?.status ?? null,
    submission_pending: finalState?.chat?.submission_pending ?? null,
    submission_pending_count: finalState?.chat?.submission_pending_count ?? null,
    submission_uncertain: finalState?.chat?.submission_uncertain ?? null,
    approval_pending_count: finalState?.chat?.approval_pending_count ?? 0,
    clarify_pending_count: finalState?.chat?.clarify_pending_count ?? 0,
    transcript_scrolls_for_evidence: transcriptScrolls,
    changed_files: changedFiles,
    tool_evidence: codingEvidence,
    persisted_tool_evidence: persistedEvidence,
    persisted_tool_evidence_error: persistedEvidenceError,
    unit_test: unitTest,
    visible_controls: controls.filter((item) => /approve|allow|deny|clarify|stop|tool|read_file|patch|running|failed|retry|test|terminal|error|credit|payment/i.test(`${item.name ?? ""} ${item.value ?? ""}`)).slice(-60),
    screenshot_files: [
      `apps/hermes-native/artifacts/agent-ui/${beforeScreenshot}`,
      `apps/hermes-native/artifacts/agent-ui/${toolScreenshot}`,
      `apps/hermes-native/artifacts/agent-ui/${afterScreenshot}`,
    ],
  };
  const resultPath = path.join(artifactDir, `live-coding-result-${stamp}.json`);
  const tempPath = `${resultPath}.tmp`;
  await writeFile(tempPath, `${JSON.stringify(summary, null, 2)}\n`, { flag: "wx" });
  await rename(tempPath, resultPath);
  process.stdout.write(`${JSON.stringify({ ...summary, result_file: resultPath })}\n`);
  if (outcome !== "coding_assignment_passed") process.exitCode = 2;
} finally {
  if (promptSent && !page.closed) {
    let safeState = finalState;
    let warnedUnsafeClose = false;
    while (hasPendingWork(safeState)) {
      if (!warnedUnsafeClose) {
        warnedUnsafeClose = true;
        process.stderr.write("Keeping the headless Hermes session open while work is sending or pending.\n");
      }
      await sleep(1_000);
      try {
        safeState = await page.state();
      } catch {
        safeState = null;
      }
      if (page.closed) break;
    }
  }
  try {
    await page.close();
  } catch (error) {
    process.stderr.write(`Headless app shutdown reported: ${error?.message ?? String(error)}\n`);
    if (process.exitCode === undefined || process.exitCode === 0) process.exitCode = 3;
  }
}
