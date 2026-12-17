#!/usr/bin/env python3
"""Measure a Windows child process without recording its arguments or environment."""
from __future__ import annotations

import argparse
import ctypes
from ctypes import wintypes
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
from datetime import datetime, timezone


class FileTime(ctypes.Structure):
    _fields_ = [("low", wintypes.DWORD), ("high", wintypes.DWORD)]

    def seconds(self) -> float:
        return ((self.high << 32) | self.low) / 10_000_000


class IoCounters(ctypes.Structure):
    _fields_ = [(name, ctypes.c_ulonglong) for name in (
        "read_operations", "write_operations", "other_operations",
        "read_bytes", "write_bytes", "other_bytes")]


class MemoryCounters(ctypes.Structure):
    _fields_ = [("cb", wintypes.DWORD), ("page_faults", wintypes.DWORD)] + [
        (name, ctypes.c_size_t) for name in (
            "peak_working_set", "working_set", "peak_paged_pool", "paged_pool",
            "peak_nonpaged_pool", "nonpaged_pool", "pagefile", "peak_pagefile",
            "private_bytes")]


class WindowsMetrics:
    def __init__(self, handle: int):
        self.handle = wintypes.HANDLE(handle)
        self.kernel = ctypes.WinDLL("kernel32", use_last_error=True)
        self.psapi = ctypes.WinDLL("psapi", use_last_error=True)
        self.kernel.GetProcessTimes.argtypes = [wintypes.HANDLE] + [ctypes.POINTER(FileTime)] * 4
        self.kernel.GetProcessTimes.restype = wintypes.BOOL
        self.kernel.GetProcessIoCounters.argtypes = [wintypes.HANDLE, ctypes.POINTER(IoCounters)]
        self.kernel.GetProcessIoCounters.restype = wintypes.BOOL
        self.psapi.GetProcessMemoryInfo.argtypes = [wintypes.HANDLE, ctypes.POINTER(MemoryCounters), wintypes.DWORD]
        self.psapi.GetProcessMemoryInfo.restype = wintypes.BOOL

    @staticmethod
    def require(result):
        if not result:
            raise ctypes.WinError(ctypes.get_last_error())

    def sample(self) -> dict:
        created, exited, kernel, user = (FileTime() for _ in range(4))
        io = IoCounters()
        memory = MemoryCounters()
        memory.cb = ctypes.sizeof(memory)
        self.require(self.kernel.GetProcessTimes(self.handle, ctypes.byref(created), ctypes.byref(exited),
                                                  ctypes.byref(kernel), ctypes.byref(user)))
        self.require(self.kernel.GetProcessIoCounters(self.handle, ctypes.byref(io)))
        self.require(self.psapi.GetProcessMemoryInfo(self.handle, ctypes.byref(memory), memory.cb))
        return {"cpu_seconds": round(kernel.seconds() + user.seconds(), 6),
                "working_set_bytes": memory.working_set, "private_bytes": memory.private_bytes,
                "peak_working_set_bytes": memory.peak_working_set,
                "read_transfer_bytes": io.read_bytes, "write_transfer_bytes": io.write_bytes,
                "other_transfer_bytes": io.other_bytes,
                "read_operations": io.read_operations, "write_operations": io.write_operations}


def publish(path: Path, document: dict) -> None:
    if path.exists():
        raise ValueError("Refusing to replace an existing receipt")
    data = json.dumps(document, indent=2, allow_nan=False) + "\n"
    json.loads(data)
    temp = None
    try:
        with tempfile.NamedTemporaryFile(mode="w", encoding="utf-8", dir=path.parent,
                                         prefix=".process-metrics-", suffix=".tmp", delete=False) as out:
            temp = Path(out.name)
            out.write(data)
            out.flush()
            os.fsync(out.fileno())
        json.loads(temp.read_text(encoding="utf-8"))
        # Windows rename refuses to overwrite an existing destination.
        os.rename(temp, path)
        temp = None
    finally:
        if temp is not None:
            temp.unlink(missing_ok=True)


def measure(command: list[str], interval: float, scenario: str) -> dict:
    if os.name != "nt":
        raise RuntimeError("Windows process metrics require Windows")
    if not command or not 0.05 <= interval <= 10 or not scenario.strip():
        raise ValueError("A command, scenario and interval from 0.05 to 10 seconds are required")
    started = datetime.now(timezone.utc).isoformat()
    start = time.monotonic()
    child = subprocess.Popen(command)
    metrics = WindowsMetrics(int(child._handle))
    samples = []
    try:
        while True:
            sample_start = time.monotonic()
            sample = metrics.sample()
            sample["elapsed_ms"] = round((sample_start - start) * 1000, 3)
            samples.append(sample)
            if child.poll() is not None:
                break
            time.sleep(interval)
        code = child.wait()
    except BaseException:
        if child.poll() is None:
            child.terminate()
            child.wait(timeout=10)
        raise
    return {"schema_version": 1, "kind": "windows_process_metrics", "scenario": scenario,
            "started_at_utc": started, "executable": Path(command[0]).name,
            "argument_count": len(command) - 1, "scope": "direct child only",
            "interval_seconds": interval, "duration_ms": round((time.monotonic() - start) * 1000, 3),
            "exit_code": code, "logical_cpu_count": os.cpu_count(), "samples": samples,
            "limitations": ["I/O transfer counters include non-disk I/O and do not measure physical disk writes.",
                            "Children and GPU memory are excluded.",
                            "Sampling time includes scheduler delay; application event-loop lag is unmeasured."]}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--scenario", required=True)
    parser.add_argument("--interval", type=float, default=0.5)
    parser.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    command = args.command[1:] if args.command[:1] == ["--"] else args.command
    if args.output.exists() or not args.output.parent.is_dir():
        parser.error("Output must be a new file in an existing directory")
    try:
        receipt = measure(command, args.interval, args.scenario)
        publish(args.output, receipt)
    except (OSError, RuntimeError, ValueError) as error:
        print(f"Process measurement failed: {error}", file=sys.stderr)
        return 2
    print(f"Process receipt written to {args.output}", file=sys.stderr)
    return receipt["exit_code"] if receipt["exit_code"] >= 0 else 1


if __name__ == "__main__":
    raise SystemExit(main())
