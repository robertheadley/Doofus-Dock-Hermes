"""Run native scoped approval acceptance using a disposable, read-only fixture."""
import hashlib
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import tempfile
import time
import uuid

ROOT = Path(__file__).resolve().parents[3]
MODEL = "models/deepseek-v4.1-flash-1017"


def write_atomic(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    fd, temporary = tempfile.mkstemp(dir=path.parent, suffix=".tmp")
    try:
        with os.fdopen(fd, "wb") as stream:
            stream.write(data)
            stream.flush()
            os.fsync(stream.fileno())
        assert Path(temporary).read_bytes() == data
        os.replace(temporary, path)
    finally:
        if os.path.exists(temporary):
            os.unlink(temporary)


def main():
    key = os.environ.get("CHEAPERINFERENCE_API_KEY", "").strip()
    if not key:
        raise RuntimeError("Provider credential is required in the process environment")
    temp = Path(os.environ["TEMP"]).resolve()
    scripts = Path(os.environ["HERMES_TEST_SCRIPTS"]).resolve()
    executable = Path(os.environ["HERMES_TEST_EXE"]).resolve()
    if not scripts.is_relative_to(temp) or not (scripts / "hermes.exe").is_file() or not executable.is_file():
        raise RuntimeError("An isolated Hermes installation and native executable are required")
    root = temp / ("HermesNative-Delivery-Test-20261216-" + uuid.uuid4().hex)
    profile = root / "gateway-profile"
    fixture = root / "read-fixture"
    fixture.mkdir(parents=True)
    contents = {"deny.txt": b"Denied fixture must remain unread.\n", "allow.txt": b"Approved fixture marker P0-READ-OK.\n"}
    for name, content in contents.items():
        write_atomic(fixture / name, content)
    config = {"agent": {"reasoning_effort": "low", "auto_recovery_cycles": 0},
              "model": {"api_mode": "chat_completions", "default": MODEL, "provider": "custom:cheaperinference"},
              "providers": {"cheaperinference": {"api": "https://api.cheaperinference.com/v1",
                  "default_model": MODEL, "discover_models": False, "key_env": "CHEAPERINFERENCE_API_KEY",
                  "models": [MODEL], "transport": "chat_completions"}},
              "platform_toolsets": {"cli": ["file"]}, "plugins": {"enabled": ["p0-read-approval"]},
              "approvals": {"mode": "manual"}}
    config_data = "".join(name + ": " + json.dumps(value) + "\n" for name, value in config.items()).encode()
    write_atomic(profile / "config.yaml", config_data)
    plugin = ROOT / "apps/hermes-native/tools/fixtures/p0-read-approval"
    for name in ("__init__.py", "plugin.yaml"):
        write_atomic(profile / "plugins/p0-read-approval" / name, (plugin / name).read_bytes())
    allowed = ("PATH", "SystemRoot", "WINDIR", "TEMP", "TMP", "USERPROFILE", "LOCALAPPDATA",
               "APPDATA", "HOMEDRIVE", "HOMEPATH", "ProgramFiles", "ProgramW6432")
    env = {name: os.environ[name] for name in allowed if name in os.environ}
    env.update(HERMES_HOME=str(profile), HERMES_TEST_PROFILE=str(profile), HERMES_TEST_SCRIPTS=str(scripts),
               HERMES_TEST_EXE=str(executable), HERMES_P0_READ_FIXTURE=str(fixture))
    env["PATH"] = str(scripts) + os.pathsep + env["PATH"]
    gateway_env = dict(env, CHEAPERINFERENCE_API_KEY=key)
    result = {"schema_version": 1, "kind": "hermes_native_scoped_read_approval", "model": MODEL, "outcome": "failed"}
    started = time.monotonic()
    gateway = None
    try:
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
                raise RuntimeError("Isolated Gateway exited")
            time.sleep(1)
        else:
            raise RuntimeError("Isolated Gateway readiness timed out")
        runner = subprocess.run(["node", str(ROOT / "apps/hermes-native/agent/acceptance/live-scoped-approval.mjs")],
                                cwd=ROOT, env=env, capture_output=True, text=True, encoding="utf-8", timeout=480)
        try:
            result["ui"] = json.loads(runner.stdout)
        except ValueError:
            result["ui"] = {"error": "Invalid UI receipt"}
        if runner.returncode == 0 and result["ui"].get("outcome") == "passed":
            db = profile / "state.db"
            from urllib.parse import quote
            conn = sqlite3.connect("file:" + quote(str(db), safe="/:\\") + "?mode=ro", uri=True, timeout=3)
            try:
                rows = conn.execute("SELECT role, content FROM messages WHERE session_id = ? ORDER BY id",
                                    (result["ui"]["session_id"],)).fetchall()
            finally:
                conn.close()
            tool_results = [str(content or "") for role, content in rows if role == "tool"]
            allowed_marker = any("P0-READ-OK" in text for text in tool_results)
            denied_marker = any("Denied fixture must remain unread" in text for text in tool_results)
            unchanged = all(hashlib.sha256((fixture / name).read_bytes()).digest() == hashlib.sha256(content).digest()
                            for name, content in contents.items())
            result["checks"] = {"allowed_read_persisted": allowed_marker, "denied_read_absent": not denied_marker,
                                "fixture_unchanged": unchanged}
            if allowed_marker and not denied_marker and unchanged:
                result["outcome"] = "passed"
    except (OSError, RuntimeError, subprocess.TimeoutExpired, sqlite3.Error) as error:
        result["error_type"] = type(error).__name__
    finally:
        if gateway is not None and gateway.poll() is None:
            subprocess.run(["taskkill", "/PID", str(gateway.pid), "/T", "/F"], stdout=subprocess.DEVNULL,
                           stderr=subprocess.DEVNULL, timeout=20)
    result["duration_ms"] = round((time.monotonic() - started) * 1000, 2)
    result["limitations"] = ["Real provider and Hermes plugin approval on scoped read-only fixture.",
                             "Off-screen native UI and isolated profile."]
    out = ROOT / "apps/hermes-native/artifacts/agent-ui" / ("live-scoped-approval-" + uuid.uuid4().hex + ".json")
    write_atomic(out, (json.dumps(result, indent=2) + "\n").encode())
    print(json.dumps({"outcome": result["outcome"], "receipt": str(out)}))
    return 0 if result["outcome"] == "passed" else 1


if __name__ == "__main__":
    raise SystemExit(main())
