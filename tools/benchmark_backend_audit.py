"""Measure controlled backend planning and reuse experiments in disposable databases."""
from __future__ import annotations

import argparse
import copy
import hashlib
import json
import os
from pathlib import Path
import platform
import sqlite3
import statistics
import sys
import tempfile
import time
from unittest.mock import patch

from benchmark_audit_followups import command, save, source_hash


def sample(fn, count=5):
    wall = time.perf_counter()
    cpu = time.process_time()
    for _ in range(count):
        fn()
    return ((time.perf_counter() - wall) * 1000 / count,
            (time.process_time() - cpu) * 1000 / count)


def summary(values):
    return {"median_ms_per_call": statistics.median(v[0] for v in values),
            "median_cpu_ms_per_call": statistics.median(v[1] for v in values),
            "samples": [{"wall_ms": w, "cpu_ms": c} for w, c in values]}


class SnapshotCache:
    """Fixture-only full DB fingerprint. External policies require separate keys."""
    def __init__(self, conn, compiler, task):
        self.conn, self.compiler, self.task = conn, compiler, task
        self.key, self.value = None, None

    def call(self, path="", policy_token="fixed-fixture-policy"):
        digest = hashlib.sha256(self.conn.serialize()).digest()
        key = (digest, self.task, path, policy_token)
        if key == self.key:
            return copy.deepcopy(self.value)
        value = self.compiler(self.conn, self.task, path=path)
        self.key, self.value = key, copy.deepcopy(value)
        return value


def run(repo):
    revision = command(["git", "rev-parse", "HEAD"], cwd=repo).strip()
    command(["git", "diff", "--quiet", "HEAD", "--", "doofus_hermes"], cwd=repo)
    if command(["git", "ls-files", "--others", "--exclude-standard", "--", "doofus_hermes"], cwd=repo).strip():
        raise RuntimeError("Untracked backend source exists")
    sys.path.insert(0, str(repo))
    cases = []
    with tempfile.TemporaryDirectory(prefix="doofus-backend-bench-") as directory:
        root = Path(directory)
        os.environ["HERMES_HOME"] = str(root)
        from doofus_hermes.storage import db
        from doofus_hermes.storage.store import TaskStore, RequirementStore
        from doofus_hermes.services import task_compiler, safety, reuse_planner
        from doofus_hermes.domain.capabilities import CapabilityNeed
        from doofus_hermes.services import reusable_capabilities as library
        safety._OVERRIDES["project_root"] = str(root)
        for count in (1, 16, 64):
            conn = db.connect(root / f"case-{count}.db")
            try:
                db.migrate(conn)
                task = TaskStore(conn).create_task("bench", "Verify the behavior", "bench-hash",
                                                   task_id=f"bench-{count}")
                store = RequirementStore(conn)
                for i in range(count):
                    store.create(task.task_id, f"Output {i} must preserve the input.", ("A test passes",))
                compile_full = lambda path="": task_compiler.compile_task(conn, task.task_id, path=path)
                cache = SnapshotCache(conn, task_compiler.compile_task, task.task_id)
                assert cache.call() == compile_full()
                assert cache.call() == compile_full()
                store.create(task.task_id, "The new requirement must be verified.", ("A test passes",))
                assert cache.call() == compile_full()
                assert cache.call("src/example.py", "changed-policy") == compile_full("src/example.py")
                for mode in ("hit", "alternating_miss"):
                    cache = SnapshotCache(conn, task_compiler.compile_task, task.task_id)
                    paths = ("", "src/example.py")
                    base_index = cache_index = 0
                    def baseline():
                        nonlocal base_index
                        path = paths[base_index % 2] if mode == "alternating_miss" else ""
                        base_index += 1
                        return compile_full(path)
                    def candidate():
                        nonlocal cache_index
                        path = paths[cache_index % 2] if mode == "alternating_miss" else ""
                        cache_index += 1
                        return cache.call(path)
                    a, b = [], []
                    for iteration in range(7):
                        if iteration % 2:
                            y, x = sample(candidate), sample(baseline)
                        else:
                            x, y = sample(baseline), sample(candidate)
                        if iteration >= 2:
                            a.append(x)
                            b.append(y)
                    cases.append({"requirements": count + 1, "mode": mode,
                                  "database_bytes": len(conn.serialize()), "full": summary(a),
                                  "snapshot_cache": summary(b)})
                if count == 1:
                    needs = [CapabilityNeed(name="normalize value", kind="data", runtime="python",
                                            interfaces=("normalize(value)",))]
                    valid = reuse_planner.build_reuse_analysis(conn, task.task_id, needs=needs, persist=False)
                    with patch.object(library, "list_capabilities", side_effect=sqlite3.DatabaseError("injected")):
                        failed = reuse_planner.build_reuse_analysis(conn, task.task_id, needs=needs, persist=False)
                    malformed = reuse_planner.build_reuse_analysis(
                        conn, task.task_id, context={"required_capabilities": [{"name": ""}]}, persist=False)
                    empty = reuse_planner.build_reuse_analysis(conn, task.task_id, needs=[], persist=False)
                    failure = {"valid_required": valid["required_capabilities"],
                               "valid_status": valid.get("analysis_status"),
                               "failure_status": failed.get("analysis_status"),
                               "failure_error": failed.get("analysis_error"),
                               "empty_status": empty.get("analysis_status"),
                               "malformed_status": malformed.get("analysis_status"),
                               "malformed_error": malformed.get("analysis_error"),
                               "failure_required": failed["required_capabilities"],
                               "valid_decisions": valid["decisions"], "failure_decisions": failed["decisions"],
                               "failure_indistinguishable_from_no_needs":
                                   failed == reuse_planner.build_reuse_analysis(conn, task.task_id, needs=[], persist=False)}
            finally:
                conn.close()
    sources = ("doofus_hermes/services/task_compiler.py", "doofus_hermes/services/reuse_planner.py",
               "doofus_hermes/services/structural_context.py", "doofus_hermes/storage/store.py")
    return {"schema_version": 1, "git_revision": revision,
            "source_sha256": {p: source_hash(repo / p) for p in sources},
            "environment": {"platform": platform.platform(), "processor": platform.processor(),
                            "python": platform.python_version()},
            "method": "Two warmup and five alternating batches of five calls. Full task compilation versus "
                      "a fixture-only cache hashing the entire serialized SQLite database and copying results.",
            "cases": cases, "reuse_fault_injection": failure,
            "limitations": ["The synthetic fixture has stable external files and policy. A production cache must "
                            "include every external dependency and handle concurrent writes.",
                            "CPU is process time. Native SQLite memory, disk writes and event-loop lag are unmeasured.",
                            "Injected library failure checks the existing degraded result; no capability is fabricated."]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if args.output.exists():
        parser.error("Choose a new output path")
    report = run(args.repo.resolve())
    save(args.output.resolve(), report)
    print("Backend benchmark receipt written")


if __name__ == "__main__":
    main()
