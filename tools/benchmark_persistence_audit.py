"""Crash disposable memory stores at journal, record-file and index boundaries."""
from __future__ import annotations

import argparse
import ctypes
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
import tempfile
import time

from benchmark_audit_followups import command, save, source_hash

STAGES = ("before_journal", "after_journal", "after_file", "after_index", "acknowledged")


def connect(repo, root):
    sys.path.insert(0, str(repo))
    os.environ["HERMES_HOME"] = str(root)
    from doofus_memory.config import MemoryConfig
    from doofus_memory.store.memory_store import MemoryStore
    store = MemoryStore(MemoryConfig(profile_root=root / "profile", project_root=None))
    store.open_index()
    return store


def record(identifier):
    from doofus_memory.domain.record import RecordClass, RecordStatus, new_record
    return new_record(id=identifier, type="instruction", cls=RecordClass.DECLARATIVE,
                      subject=identifier, content="The retry count is three.",
                      authority={"source": "user", "strength": "explicit"},
                      scope={"project": "fixture"}, status=RecordStatus.ACCEPTED)


def worker(repo, root, stage):
    store = connect(repo, root)
    if stage == "before_journal":
        os._exit(73)
    if stage in ("after_journal", "after_file", "after_index"):
        if stage == "after_journal":
            obj, name = store.journals["profile"], "record_event"
        elif stage == "after_file":
            obj, name = store.stores["profile"], "put"
        else:
            obj, name = store.index, "upsert_record"
        original = getattr(obj, name)
        def crash(*args, **kwargs):
            original(*args, **kwargs)
            os._exit(73)
        setattr(obj, name, crash)
    store.save(record("target"))
    store.close()


def io_counters(process):
    if os.name != "nt":
        return None
    class Counters(ctypes.Structure):
        _fields_ = [(name, ctypes.c_ulonglong) for name in (
            "read_ops", "write_ops", "other_ops", "read_bytes", "write_bytes", "other_bytes")]
    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel.GetProcessIoCounters.argtypes = [ctypes.c_void_p, ctypes.POINTER(Counters)]
    kernel.GetProcessIoCounters.restype = ctypes.c_int
    counters = Counters()
    if not kernel.GetProcessIoCounters(int(process._handle), ctypes.byref(counters)):
        return None
    return {name: getattr(counters, name) for name, _ in Counters._fields_}


def sizes(root):
    return {p.relative_to(root).as_posix(): p.stat().st_size for p in root.rglob("*") if p.is_file()}


def run(repo):
    revision = command(["git", "rev-parse", "HEAD"], cwd=repo).strip()
    command(["git", "diff", "--quiet", "HEAD", "--", "doofus_memory"], cwd=repo)
    if command(["git", "ls-files", "--others", "--exclude-standard", "--", "doofus_memory"], cwd=repo).strip():
        raise RuntimeError("Untracked memory source exists")
    cases = []
    with tempfile.TemporaryDirectory(prefix="doofus-crash-audit-") as directory:
        for stage in STAGES:
            root = Path(directory) / stage
            store = connect(repo, root)
            store.save(record("baseline"))
            store.close()
            before = sizes(root)
            start = time.perf_counter()
            process = subprocess.Popen([sys.executable, "-B", str(Path(__file__).resolve()),
                "--repo", str(repo), "--worker", stage, "--root", str(root)],
                stdout=subprocess.PIPE, stderr=subprocess.PIPE)
            try:
                stdout, stderr = process.communicate(timeout=60)
            except subprocess.TimeoutExpired:
                process.kill()
                process.communicate()
                raise
            elapsed = (time.perf_counter() - start) * 1000
            counters = io_counters(process)
            expected = 0 if stage == "acknowledged" else 73
            if process.returncode != expected:
                raise RuntimeError(f"{stage} exited {process.returncode}: {stderr[-2000:]!r}")
            after = sizes(root)
            store = connect(repo, root)
            try:
                before_state = {"file": store.stores["profile"].get("target") is not None,
                                "index": store.index.get_record("target") is not None}
                t = time.perf_counter()
                recovery = store.recover()
                recover_ms = (time.perf_counter() - t) * 1000
                after_state = {"file": store.stores["profile"].get("target") is not None,
                               "index": store.index.get_record("target") is not None}
                assert store.get("baseline") is not None
                repeat = store.recover()
                assert repeat["replayed"] == 0
                assert after_state["file"] == (stage != "before_journal")
                assert recovery["journals"]["profile"]["chain_ok"]
            finally:
                store.close()
            changed = {name: after.get(name, 0) - before.get(name, 0)
                       for name in sorted(before.keys() | after.keys())
                       if after.get(name, 0) != before.get(name, 0)}
            cases.append({"stage": stage, "exit_code": process.returncode,
                "process_wall_ms": elapsed, "process_io": counters,
                "file_size_deltas_bytes": changed, "before_recovery": before_state,
                "after_recovery": after_state, "recovery_ms": recover_ms,
                "replayed": recovery["replayed"], "index_repaired": recovery.get("index_repaired"),
                "index_consistent": after_state["index"] == (stage != "before_journal"),
                "second_replayed": repeat["replayed"], "second_index_repaired": repeat.get("index_repaired")})
    paths = ("doofus_memory/store/memory_store.py", "doofus_memory/store/journal.py",
             "doofus_memory/store/json_store.py", "doofus_memory/store/sqlite_index.py")
    return {"schema_version": 1, "git_revision": revision,
        "source_sha256": {p: source_hash(repo / p) for p in paths},
        "environment": {"platform": platform.platform(), "python": platform.python_version()},
        "cases": cases, "limitations": [
            "Each boundary is tested once with a process exit, not power loss.",
            "Process I/O counters include non-disk I/O. File-size deltas omit overwrites and physical write amplification.",
            "Host physical disk writes and device endurance are unmeasured."]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", type=Path, required=True)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--worker", choices=STAGES, help=argparse.SUPPRESS)
    parser.add_argument("--root", type=Path, help=argparse.SUPPRESS)
    args = parser.parse_args()
    if args.worker:
        worker(args.repo.resolve(), args.root.resolve(), args.worker)
        return
    if args.output is None or args.output.exists():
        parser.error("Choose a new output path")
    save(args.output.resolve(), run(args.repo.resolve()))
    print("Persistence crash receipt written")


if __name__ == "__main__":
    main()
