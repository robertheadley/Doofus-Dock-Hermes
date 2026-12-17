"""Measure Windows UI-thread message response latency for an isolated native window.

This probes WM_NULL dispatch on the owned window thread. It does not measure
input-to-paint, GPU presentation, or the application event loop in isolation.
"""
import argparse
import ctypes
from ctypes import wintypes
import hashlib
import json
import os
import queue
import threading
from pathlib import Path
import statistics
import subprocess
import tempfile
import time


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--executable", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--samples", type=int, default=50)
    parser.add_argument("--interval-ms", type=int, default=100)
    parser.add_argument("--loop-samples", type=int, default=20)
    args = parser.parse_args()
    if os.name != "nt":
        parser.error("Windows is required")
    if not 1 <= args.samples <= 1000 or not 1 <= args.loop_samples <= 1000 or not 20 <= args.interval_ms <= 5000:
        parser.error("samples and loop-samples must be 1..1000 and interval-ms must be 20..5000")
    executable = args.executable.resolve(strict=True)
    output = args.output.resolve()
    if output.exists() or not output.parent.is_dir():
        parser.error("output must be a new file in an existing directory")

    user32 = ctypes.WinDLL("user32", use_last_error=True)
    callback_type = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    user32.EnumWindows.argtypes = [callback_type, wintypes.LPARAM]
    user32.EnumWindows.restype = wintypes.BOOL
    user32.GetWindowThreadProcessId.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.DWORD)]
    user32.GetWindowThreadProcessId.restype = wintypes.DWORD
    user32.GetWindowTextLengthW.argtypes = [wintypes.HWND]
    user32.GetWindowTextLengthW.restype = ctypes.c_int
    user32.GetWindowTextW.argtypes = [wintypes.HWND, wintypes.LPWSTR, ctypes.c_int]
    user32.GetWindowTextW.restype = ctypes.c_int
    user32.SendMessageTimeoutW.argtypes = [
        wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM,
        wintypes.UINT, wintypes.UINT, ctypes.POINTER(ctypes.c_size_t)]
    user32.SendMessageTimeoutW.restype = wintypes.LPARAM

    def find_window(pid):
        found = []
        @callback_type
        def visit(hwnd, _):
            owner = wintypes.DWORD()
            user32.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
            if owner.value == pid:
                title = ctypes.create_unicode_buffer(user32.GetWindowTextLengthW(hwnd) + 1)
                user32.GetWindowTextW(hwnd, title, len(title))
                if title.value == "Hermes Native Agent Window":
                    found.append(hwnd)
            return True
        user32.EnumWindows(visit, 0)
        if len(found) > 1:
            raise RuntimeError("Multiple matching windows in child process")
        return found[0] if found else None

    process = subprocess.Popen(
        [str(executable), "--native-window", "--stdio"], stdin=subprocess.PIPE,
        stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
        creationflags=subprocess.CREATE_NO_WINDOW)
    messages = queue.Queue()
    def read_responses():
        try:
            for line in process.stdout:
                messages.put(json.loads(line))
        except (OSError, ValueError) as error:
            messages.put(error)
        finally:
            messages.put(None)
    reader = threading.Thread(target=read_responses, daemon=True)
    reader.start()
    def receive_response():
        try:
            result = messages.get(timeout=10)
        except queue.Empty as error:
            raise RuntimeError("Native protocol response timed out") from error
        if result is None or isinstance(result, Exception):
            raise RuntimeError("Native protocol stream ended or was invalid")
        return result
    durations, loop_durations, timeouts = [], [], 0
    try:
        if receive_response().get("type") != "ready":
            raise RuntimeError("Native protocol did not report readiness")
        deadline = time.monotonic() + 60
        hwnd = None
        while time.monotonic() < deadline and process.poll() is None:
            hwnd = find_window(process.pid)
            if hwnd:
                break
            time.sleep(0.1)
        if not hwnd:
            raise RuntimeError("Owned native window did not become available")
        # Allow rendering and initialization to settle before sampling.
        time.sleep(2)
        for _ in range(args.samples):
            if process.poll() is not None:
                raise RuntimeError("Owned native process exited during sampling")
            result = ctypes.c_size_t()
            start = time.perf_counter_ns()
            ok = user32.SendMessageTimeoutW(hwnd, 0, 0, 0, 0x0001 | 0x0002, 250, ctypes.byref(result))
            elapsed = (time.perf_counter_ns() - start) / 1_000_000
            if ok:
                durations.append(elapsed)
            else:
                timeouts += 1
            time.sleep(args.interval_ms / 1000)
        for index in range(args.loop_samples):
            request_id = f"loop-sample-{index}"
            request = json.dumps({"version": 1, "id": request_id, "method": "state.get", "params": {}}) + "\n"
            start = time.perf_counter_ns()
            process.stdin.write(request.encode("utf-8"))
            process.stdin.flush()
            response = receive_response()
            elapsed = (time.perf_counter_ns() - start) / 1_000_000
            if response.get("id") != request_id or response.get("status") != "succeeded":
                raise RuntimeError("Unexpected native event-loop response")
            loop_durations.append(elapsed)
            time.sleep(args.interval_ms / 1000)
    finally:
        if process.poll() is None:
            try:
                process.stdin.write(b'{"version":1,"id":"measurement-close","method":"protocol.close","params":{}}\n')
                process.stdin.flush()
                process.wait(timeout=5)
            except (OSError, subprocess.TimeoutExpired):
                process.kill()
                process.wait(timeout=10)
        if process.stdin:
            process.stdin.close()
        reader.join(timeout=2)
        if process.stdout:
            process.stdout.close()
    ordered = sorted(durations)
    loop_ordered = sorted(loop_durations)
    def loop_percentile(p):
        return loop_ordered[max(0, (len(loop_ordered) * p + 99) // 100 - 1)] if loop_ordered else None
    def percentile(p):
        return ordered[max(0, (len(ordered) * p + 99) // 100 - 1)] if ordered else None
    receipt = {
        "schema_version": 1, "kind": "windows_native_message_latency",
        "timestamp_utc": __import__("datetime").datetime.now(__import__("datetime").timezone.utc).isoformat(),
        "executable_sha256": hashlib.sha256(executable.read_bytes()).hexdigest(),
        "sample_interval_ms": args.interval_ms, "requested_samples": args.samples,
        "successful_samples": len(durations), "timeouts": timeouts,
        "p50_ms": percentile(50), "p95_ms": percentile(95),
        "max_ms": max(durations) if durations else None,
        "samples_ms": durations,
        "event_loop_round_trip": {
            "samples_ms": loop_durations, "p50_ms": loop_percentile(50),
            "p95_ms": loop_percentile(95), "max_ms": max(loop_durations) if loop_durations else None,
            "scope": "stdio state.get to native UI frame response, including repaint wake, snapshot and IPC overhead."
        },
        "scope": "Synchronous WM_NULL dispatch on the owned native window thread.",
        "limitations": ["Includes Windows scheduling and message handling.",
                        "Does not measure input-to-paint, presentation or isolated application event-loop lag."]
    }
    fd, temporary = tempfile.mkstemp(prefix=".message-latency-", suffix=".tmp", dir=output.parent)
    try:
        with os.fdopen(fd, "w", encoding="utf-8", newline="\n") as stream:
            json.dump(receipt, stream, indent=2)
            stream.write("\n")
            stream.flush()
            os.fsync(stream.fileno())
        json.loads(Path(temporary).read_text(encoding="utf-8"))
        if output.exists():
            raise FileExistsError(output)
        os.rename(temporary, output)
    finally:
        if os.path.exists(temporary):
            os.unlink(temporary)
    print(output)
    if not durations or timeouts:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
