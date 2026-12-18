"""Run bounded architecture experiments against native and committed Cuivré source."""
from __future__ import annotations

import argparse
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import tarfile
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
CU_INV = (
    "rust-port/synth-core",
    "rust-port/benches/benchmark_queue_batch.py",
    "rust-port/benches/benchmark_realtime_host.py",
    "rust-port/benches/benchmark_repeat_allocation.py",
    "rust-port/benches/compare_low_brass_waveguide.py",
)
NATIVE_SOURCES = (
    "apps/hermes-native/src/context_prompt_compiler.rs",
    "apps/hermes-native/src/context_prompt_benchmark.rs",
    "apps/hermes-native/src/memory_task_links.rs",
    "apps/hermes-native/src/architecture_ude_benchmark.rs",
    "apps/hermes-native/src/architecture_layout_benchmark.rs",
    "apps/hermes-native/vendor/doofusdock-presentation/src/inverse_layout.rs",
    "apps/hermes-native/vendor/doofusdock-core/src/workspaces.rs",
    "apps/hermes-native/vendor/doofusdock-core/src/ude_procedural.rs",
)


def command(args, *, cwd, env=None, timeout=1100):
    result = subprocess.run(args, cwd=cwd, env=env, capture_output=True, text=True,
                            encoding="utf-8", errors="replace", timeout=timeout)
    if result.returncode:
        raise RuntimeError(f"{args[0]} exited {result.returncode}: "
                           f"{result.stderr[-3000:]} {result.stdout[-1000:]}")
    return result.stdout


def save(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    if path.exists():
        raise FileExistsError(f"Choose a new receipt path: {path}")
    fd, temp = tempfile.mkstemp(dir=path.parent, suffix=".tmp")
    try:
        with os.fdopen(fd, "w", encoding="utf-8", newline="\n") as stream:
            json.dump(data, stream, indent=2, allow_nan=False)
            stream.write("\n")
            stream.flush()
            os.fsync(stream.fileno())
        json.loads(Path(temp).read_text(encoding="utf-8"))
        os.replace(temp, path)
    finally:
        Path(temp).unlink(missing_ok=True)


def source_hash(path):
    return hashlib.sha256(path.read_bytes().replace(b"\r\n", b"\n")).hexdigest()


def environment():
    return {"platform": platform.platform(), "processor": platform.processor(),
            "python": platform.python_version(),
            "rustc": command(["rustc", "--version"], cwd=ROOT).strip(),
            "timestamp_utc": datetime.now(timezone.utc).isoformat()}


def native(out, only=None):
    receipts = []
    for label, selector, marker in (
        ("prompt", "context_prompt_compiler::benchmark", "AUDIT_PROMPT_BENCH="),
        ("ude", "architecture_ude_benchmark", "AUDIT_UDE_BENCH="),
        ("layout", "architecture_layout_benchmark", "AUDIT_LAYOUT_BENCH="),
    ):
        if only is not None and label != only:
            continue
        path = out / f"native-{label}-2026-12-18.json"
        if path.exists():
            raise FileExistsError(path)
        args = ["cargo", "test", "--locked", "--offline", "-p", "hermes-native", "--lib",
                selector, "--", "--include-ignored", "--nocapture", "--test-threads=1"]
        start = time.perf_counter()
        stdout = command(args, cwd=ROOT)
        lines = [line.split(marker, 1)[1] for line in stdout.splitlines() if marker in line]
        if len(lines) != 1:
            raise RuntimeError(f"Expected one {marker} receipt")
        data = json.loads(lines[0])
        data.update(environment=environment(), command=args,
                    process_wall_ms=round((time.perf_counter() - start) * 1000, 3),
                    git_revision=command(["git", "rev-parse", "HEAD"], cwd=ROOT).strip(),
                    source_sha256={p: source_hash(ROOT / p) for p in NATIVE_SOURCES})
        save(path, data)
        receipts.append(str(path))
    return receipts


def archive_snapshot(repo, revision, root):
    proc = subprocess.Popen(["git", "archive", revision, "--", *CU_INV],
                            cwd=repo, stdout=subprocess.PIPE)
    try:
        with tarfile.open(fileobj=proc.stdout, mode="r|") as archive:
            for member in archive:
                dest = (root / member.name).resolve()
                if not dest.is_relative_to(root.resolve()) or not (member.isfile() or member.isdir()):
                    raise ValueError(f"Unsafe archive member {member.name}")
                if member.isdir():
                    dest.mkdir(parents=True, exist_ok=True)
                else:
                    dest.parent.mkdir(parents=True, exist_ok=True)
                    with archive.extractfile(member) as src, dest.open("wb") as dst:
                        shutil.copyfileobj(src, dst)
        if proc.wait():
            raise RuntimeError("git archive failed")
    except BaseException:
        proc.kill()
        proc.wait()
        raise


def cuivre(out, repo, revision):
    if os.name != "nt":
        raise RuntimeError("Cuivré's queue process counters require Windows")
    revision = command(["git", "rev-parse", "--verify", f"{revision}^{{commit}}"], cwd=repo).strip()
    labels = ("queue_batch", "realtime_host")
    for label in labels:
        path = out / f"cuivre-{label}-2026-12-18.json"
        if path.exists():
            raise FileExistsError(path)
    receipts = []
    with tempfile.TemporaryDirectory(prefix="doofus-audit-cuivre-") as directory:
        root = Path(directory).resolve()
        archive_snapshot(repo, revision, root)
        env = os.environ.copy()
        env.update(CARGO_TARGET_DIR=str(root / "target"), PYTHONDONTWRITEBYTECODE="1")
        for label in labels:
            receipt = root / f"{label}.json"
            args = [sys.executable, "-B", str(root / "rust-port/benches" / f"benchmark_{label}.py"),
                    "--receipt", str(receipt)]
            start = time.perf_counter()
            command(args, cwd=root, env=env)
            data = json.loads(receipt.read_text(encoding="utf-8"))
            data["audit_provenance"] = {
                "git_revision": revision, "source": "git archive of committed source",
                "timestamp_utc": datetime.now(timezone.utc).isoformat(),
                "process_wall_ms_including_build": round((time.perf_counter() - start) * 1000, 3),
                "reproduce": "python tools/benchmark_audit_followups.py --suite cuivre "
                             "--repo <Cuivre checkout> --revision " + revision + " --output-dir <new directory>",
                "limitations": "Offline synthetic workload without an audio device.",
            }
            path = out / f"cuivre-{label}-2026-12-18.json"
            save(path, data)
            receipts.append(str(path))
    return receipts


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--suite", choices=("native", "cuivre"), required=True)
    parser.add_argument("--output-dir", type=Path, required=True)
    parser.add_argument("--only", choices=("prompt", "ude", "layout"), help="Run one native experiment")
    parser.add_argument("--repo", type=Path, help="Cuivré Git checkout")
    parser.add_argument("--revision", default="HEAD")
    args = parser.parse_args()
    if args.suite == "cuivre" and args.repo is None:
        parser.error("--repo is required for Cuivré")
    if args.only and args.suite != "native":
        parser.error("--only applies to the native suite")
    outputs = native(args.output_dir.resolve(), args.only) if args.suite == "native" else cuivre(
        args.output_dir.resolve(), args.repo.resolve(), args.revision)
    print(json.dumps({"receipts": outputs}))


if __name__ == "__main__":
    main()
