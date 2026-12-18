"""Run the bounded native URNE cycle-decision experiment."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import platform
import subprocess
import tempfile
import time
from datetime import datetime, timezone
from pathlib import Path


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    command = ["cargo", "test", "--locked", "--offline", "-p", "hermes-native",
               "--lib", "architecture_audit_experiment::measure_cycle_decisions",
               "--", "--ignored", "--nocapture"]
    start = time.perf_counter()
    result = subprocess.run(command, capture_output=True, text=True, encoding="utf-8")
    duration = round((time.perf_counter() - start) * 1000, 2)
    if result.returncode:
        raise SystemExit(result.stderr + result.stdout)
    lines = [line.split("AUDIT_BENCH=", 1)[1] for line in result.stdout.splitlines()
             if "AUDIT_BENCH=" in line]
    if len(lines) != 1:
        raise SystemExit("Expected exactly one benchmark receipt")
    report = json.loads(lines[0])
    report.update({
        "timestamp": datetime.now(timezone.utc).isoformat(),
        "platform": platform.platform(),
        "processor": platform.processor(),
        "rustc": subprocess.check_output(["rustc", "--version"], text=True).strip(),
        "source_sha256": hashlib.sha256(Path("apps/hermes-native/src/memory_urne.rs").read_bytes()).hexdigest(),
        "command": command,
        "process_wall_ms": duration,
        "limitations": ["Synthetic cycle decisions only. Debug build.",
                        "CPU, peak memory, full projection and physical writes were not measured.",
                        "The candidate is test-only and has no production speedup claim."],
    })
    text = json.dumps(report, indent=2) + "\n"
    if args.output:
        args.output.parent.mkdir(parents=True, exist_ok=True)
        fd, tmp = tempfile.mkstemp(dir=args.output.parent, suffix=".tmp")
        try:
            with os.fdopen(fd, "w", encoding="utf-8", newline="\n") as stream:
                stream.write(text)
                stream.flush()
                os.fsync(stream.fileno())
            json.loads(Path(tmp).read_text(encoding="utf-8"))
            os.replace(tmp, args.output)
        finally:
            Path(tmp).unlink(missing_ok=True)
    else:
        print(text, end="")


if __name__ == "__main__":
    main()
