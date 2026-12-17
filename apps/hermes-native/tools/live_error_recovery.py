"""Isolated native recovery acceptance with a loopback, one-stage provider fault."""
import argparse
import http.server
import json
import os
import pathlib
import subprocess
import tempfile
import threading
import time
import urllib.error
import urllib.request
import uuid

ROOT = pathlib.Path(__file__).resolve().parents[3]
RUNNER = ROOT / "apps/hermes-native/agent/acceptance/live-error-recovery.mjs"
MODEL = "models/deepseek-v4.1-flash-1017"
UPSTREAM = "https://api.cheaperinference.com/v1"


def atomic_json(path, value):
    data = (json.dumps(value, indent=2) + "\n").encode()
    fd, temp = tempfile.mkstemp(dir=path.parent, suffix=".tmp")
    try:
        with os.fdopen(fd, "wb") as stream:
            stream.write(data)
            stream.flush()
            os.fsync(stream.fileno())
        assert json.loads(pathlib.Path(temp).read_bytes()) == value
        os.replace(temp, path)
    finally:
        if os.path.exists(temp):
            os.unlink(temp)


def serve(gate, key):
    counts = {"injected_503": 0, "upstream_success": 0, "upstream_error": 0}
    lock = threading.Lock()

    class Handler(http.server.BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.0"

        def log_message(self, *_args):
            pass

        def respond(self, status, payload):
            data = json.dumps(payload).encode()
            self.send_response(status)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

        def do_POST(self):
            if self.path != "/v1/chat/completions":
                self.respond(404, {"error": {"message": "Unsupported acceptance route"}})
                return
            size = int(self.headers.get("Content-Length", "0"))
            if not 0 < size <= 4 * 1024 * 1024:
                self.respond(413, {"error": {"message": "Invalid request size"}})
                return
            body = self.rfile.read(size)
            if not gate.exists():
                with lock:
                    counts["injected_503"] += 1
                self.respond(503, {"error": {"message": "Controlled acceptance service unavailable",
                                             "type": "server_error", "code": "service_unavailable"}})
                return
            request = urllib.request.Request(UPSTREAM + "/chat/completions", data=body, method="POST",
                headers={"Authorization": "Bearer " + key, "Content-Type": "application/json",
                         "Accept": self.headers.get("Accept", "application/json")})
            try:
                upstream = urllib.request.urlopen(request, timeout=180)
            except urllib.error.HTTPError as error:
                with lock:
                    counts["upstream_error"] += 1
                self.respond(error.code, {"error": {"message": "Upstream provider rejected acceptance request",
                                                   "type": "server_error"}})
                return
            except (OSError, urllib.error.URLError):
                with lock:
                    counts["upstream_error"] += 1
                self.respond(502, {"error": {"message": "Upstream provider unavailable", "type": "server_error"}})
                return
            with upstream:
                self.send_response(upstream.status)
                self.send_header("Content-Type", upstream.headers.get("Content-Type", "application/json"))
                self.end_headers()
                try:
                    while chunk := upstream.read1(8192):
                        self.wfile.write(chunk)
                        self.wfile.flush()
                except (OSError, ValueError):
                    with lock:
                        counts["upstream_error"] += 1
                    return
            with lock:
                counts["upstream_success"] += 1

    return http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler), counts


def self_check():
    with tempfile.TemporaryDirectory() as directory:
        gate = pathlib.Path(directory) / "ready"
        server, counts = serve(gate, "unused")
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            request = urllib.request.Request(
                "http://127.0.0.1:" + str(server.server_port) + "/v1/chat/completions",
                data=b"{}", method="POST", headers={"Content-Type": "application/json"})
            try:
                urllib.request.urlopen(request, timeout=5)
                raise AssertionError("Expected injected failure")
            except urllib.error.HTTPError as error:
                assert error.code == 503
            assert counts == {"injected_503": 1, "upstream_success": 0, "upstream_error": 0}
        finally:
            server.shutdown()
            server.server_close()
            thread.join(timeout=5)
    print("Recovery proxy self-check passed without provider access.")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--self-check", action="store_true")
    args = parser.parse_args()
    if args.self_check:
        self_check()
        return 0
    key = os.environ.get("CHEAPERINFERENCE_API_KEY", "").strip()
    if not key:
        raise RuntimeError("CHEAPERINFERENCE_API_KEY must be supplied in the process environment")
    temp = pathlib.Path(os.environ["TEMP"]).resolve()
    scripts = pathlib.Path(os.environ["HERMES_TEST_SCRIPTS"]).resolve()
    executable = pathlib.Path(os.environ["HERMES_TEST_EXE"]).resolve()
    if not scripts.is_relative_to(temp) or not (scripts / "hermes.exe").is_file() or not executable.is_file():
        raise RuntimeError("An isolated Hermes installation and native executable are required")
    root = temp / ("HermesNative-Delivery-Test-20261216-" + uuid.uuid4().hex)
    profile = root / "gateway-profile"
    profile.mkdir(parents=True)
    gate = root / "provider-ready"
    server, counts = serve(gate, key)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    gateway = None
    result = {"schema_version": 1, "kind": "hermes_native_live_error_recovery",
              "model": MODEL, "fault": "loopback-injected HTTP 503", "outcome": "failed"}
    started = time.monotonic()
    try:
        config = {"agent": {"reasoning_effort": "low", "api_max_retries": 1, "auto_recovery_cycles": 0},
                  "model": {"api_mode": "chat_completions", "default": MODEL, "provider": "custom:cheaperinference"},
                  "providers": {"cheaperinference": {
                      "api": "http://127.0.0.1:" + str(server.server_port) + "/v1",
                      "default_model": MODEL, "discover_models": False,
                      "key_env": "CHEAPERINFERENCE_API_KEY", "models": [MODEL], "transport": "chat_completions"}},
                  "platform_toolsets": {"cli": []}}
        data = "".join(name + ": " + json.dumps(value) + "\n" for name, value in config.items()).encode()
        fd, staging = tempfile.mkstemp(dir=profile, suffix=".tmp")
        try:
            with os.fdopen(fd, "wb") as stream:
                stream.write(data)
                stream.flush()
                os.fsync(stream.fileno())
            assert pathlib.Path(staging).read_bytes() == data
            os.replace(staging, profile / "config.yaml")
        finally:
            if os.path.exists(staging):
                os.unlink(staging)
        allowed = ("PATH", "SystemRoot", "WINDIR", "TEMP", "TMP", "USERPROFILE", "LOCALAPPDATA",
                   "APPDATA", "HOMEDRIVE", "HOMEPATH", "ProgramFiles", "ProgramW6432")
        env = {name: os.environ[name] for name in allowed if name in os.environ}
        env.update(HERMES_HOME=str(profile), HERMES_TEST_PROFILE=str(profile),
                   HERMES_TEST_SCRIPTS=str(scripts), HERMES_TEST_EXE=str(executable),
                   HERMES_TEST_RECOVERY_GATE=str(gate))
        env["PATH"] = str(scripts) + os.pathsep + env["PATH"]
        gateway_env = dict(env, CHEAPERINFERENCE_API_KEY=key)
        gateway = subprocess.Popen([str(scripts / "hermes.exe"), "gateway", "run", "--quiet", "--idle-exit"],
                                   env=gateway_env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                                   creationflags=subprocess.CREATE_NO_WINDOW)
        deadline = time.monotonic() + 120
        while time.monotonic() < deadline:
            try:
                if json.loads((profile / "gateway_state.json").read_text(encoding="utf-8")).get("gateway_state") == "running":
                    break
            except (OSError, ValueError):
                pass
            if gateway.poll() is not None:
                raise RuntimeError("Isolated Gateway exited before readiness")
            time.sleep(1)
        else:
            raise RuntimeError("Isolated Gateway readiness timed out")
        runner = subprocess.run(["node", str(RUNNER)], cwd=ROOT, env=env, capture_output=True,
                                text=True, encoding="utf-8", timeout=480)
        try:
            result["ui"] = json.loads(runner.stdout)
        except ValueError:
            result["ui"] = {"error": "Runner did not return a valid receipt"}
        if runner.returncode == 0 and result["ui"].get("outcome") == "recovered_same_session":
            if counts["injected_503"] and counts["upstream_success"] and not counts["upstream_error"]:
                result["outcome"] = "passed"
    except (OSError, RuntimeError, subprocess.TimeoutExpired) as error:
        result["error"] = type(error).__name__ + ": " + str(error)[:200]
    finally:
        if gateway is not None and gateway.poll() is None:
            subprocess.run(["taskkill", "/PID", str(gateway.pid), "/T", "/F"],
                           stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=20)
        server.shutdown()
        server.server_close()
        thread.join(timeout=5)
    result["proxy_counts"] = counts
    result["duration_ms"] = round((time.monotonic() - started) * 1000, 2)
    result["limitations"] = ["Injected local HTTP 503 followed by a real provider completion.",
                             "Off-screen native UI and disposable profile; no managed bridge or physical display."]
    out = ROOT / "apps/hermes-native/artifacts/agent-ui" / ("live-error-recovery-" + uuid.uuid4().hex + ".json")
    atomic_json(out, result)
    print(json.dumps({"outcome": result["outcome"], "receipt": str(out), "proxy_counts": counts}))
    return 0 if result["outcome"] == "passed" else 1


if __name__ == "__main__":
    raise SystemExit(main())
