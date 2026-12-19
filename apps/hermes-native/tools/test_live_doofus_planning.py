#!/usr/bin/env python3
"""Exercise real scoped bridge planning against an isolated ledger and provider.

Requires the Hermes-Doofus Python environment and CHEAPERINFERENCE_API_KEY.
No existing project, profile, host process, or execution session is modified.
"""

import argparse
import io
import json
import logging
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import traceback
from types import SimpleNamespace
import urllib.request
import uuid


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--hermes-root", type=Path, required=True)
    parser.add_argument("--gateway-root", type=Path, help="Pinned isolated Hermes source for execution admission")
    parser.add_argument("--native-exe", type=Path, help="Exercise the native task panel through the scoped bridge")
    args = parser.parse_args()
    root = args.hermes_root.resolve()
    if not (root / "doofus_hermes/services/mcp_http.py").is_file():
        parser.error("--hermes-root must identify the Hermes-Doofus checkout")
    if not os.environ.get("CHEAPERINFERENCE_API_KEY", "").strip():
        parser.error("CHEAPERINFERENCE_API_KEY is required")
    if args.gateway_root:
        gateway_root = args.gateway_root.resolve()
        if not (gateway_root / "tui_gateway/server.py").is_file():
            parser.error("--gateway-root must identify the pinned Hermes source")
        sys.path.insert(0, str(gateway_root))
    sys.path.insert(0, str(root))

    with tempfile.TemporaryDirectory(prefix="doofus-native-planning-", ignore_cleanup_errors=True) as temp:
        home = Path(temp)
        os.environ["HERMES_HOME"] = str(home / "home")
        if args.gateway_root:
            Path(os.environ["HERMES_HOME"]).mkdir()
            config = {"model": {"default": "models/deepseek-v4.1-flash-1017", "provider": "custom:cheaperinference",
                                "api_mode": "chat_completions"},
                      "providers": {"cheaperinference": {"api": "https://api.cheaperinference.com/v1",
                          "default_model": "models/deepseek-v4.1-flash-1017", "discover_models": False,
                          "transport": "chat_completions", "key_env": "CHEAPERINFERENCE_API_KEY"}}}
            (Path(os.environ["HERMES_HOME"]) / "config.yaml").write_text(json.dumps(config), encoding="utf-8")
            os.environ["HERMES_TUI_TOOLSETS"] = "file"
            # This isolated execution fixture permits only read-only file tools.
            # No mutation, terminal, network, or other toolset is exposed.
            import toolsets
            toolsets.TOOLSETS["file"]["tools"] = ["read_file"]
            toolsets.TOOLSETS["file"]["includes"] = []
        project = home / "fixture-project"
        project.mkdir()
        (project / "README.md").write_text("# Fixture\n\nA small planning fixture.\n", encoding="utf-8")
        for command in (["git", "init", "-q", str(project)],
                        ["git", "-C", str(project), "add", "README.md"],
                        ["git", "-C", str(project), "-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid",
                         "commit", "-qm", "Initialize isolated fixture"]):
            subprocess.run(command, check=True, capture_output=True, timeout=30)

        from doofus_hermes import plugin
        from doofus_hermes.services import mcp_http, mcp_tools, planning, requirements, vault_crypto
        from doofus_hermes.services.mcp_bridge import CredentialAuthority
        from doofus_hermes.services.project_registration import ProjectRegistrationService
        from doofus_hermes.storage import db

        # Preserve bounded exception locations for fixture failures without
        # exposing prompts, credentials, paths or SQL values.
        bridge_errors = []
        class BridgeDiagnostics(logging.Handler):
            def emit(self, record):
                if record.exc_info and record.exc_info[0]:
                    frames = traceback.extract_tb(record.exc_info[2])
                    bridge_errors.append({"type": record.exc_info[0].__name__,
                        "frames": [f"{Path(f.filename).name}:{f.lineno}:{f.name}" for f in frames[-5:]]})
                    del bridge_errors[:-8]
        diagnostic_logger = logging.getLogger("doofus_hermes.services.mcp_bridge")
        diagnostic_handler = BridgeDiagnostics()
        diagnostic_logger.addHandler(diagnostic_handler)

        ledger = home / "fixture.db"
        original_connect = db.connect
        db.connect = lambda db_path=None: original_connect(db_path or ledger)
        conn = db.connect()
        db.migrate(conn)
        registration = ProjectRegistrationService(conn).register_checkout(
            project_root=str(project), display_name="Native planning fixture")
        if not hasattr(registration, "scope_id"):
            raise RuntimeError(f"Project registration refused: {registration.code}")
        issued = CredentialAuthority(conn, backend=vault_crypto.resolve_backend()).issue(
            project_scope_id=registration.scope_id, mutation_authority="read_write")
        credential = issued.pop("credential")
        conn.close()

        class Provider:
            def complete_structured(self, *, instructions, input, json_schema, **kwargs):
                payload = {"model": "models/deepseek-v4.1-flash-1017", "temperature": 0,
                           "max_tokens": min(int(kwargs.get("max_tokens") or 8000), 12000),
                           "response_format": {"type": "json_object"},
                           "messages": [{"role": "system", "content": instructions +
                               "\nReturn only JSON matching this schema:\n" + json.dumps(json_schema)},
                               {"role": "user", "content": "\n".join(x["text"] for x in input)}]}
                request = urllib.request.Request("https://api.cheaperinference.com/v1/chat/completions",
                    data=json.dumps(payload).encode(), method="POST",
                    headers={"Content-Type": "application/json", "Authorization": "Bearer " + os.environ["CHEAPERINFERENCE_API_KEY"].strip()})
                with urllib.request.urlopen(request, timeout=180) as response:
                    reply = json.load(response)
                choice = reply["choices"][0]
                text = choice["message"].get("content") or ""
                try:
                    parsed = json.loads(text)
                except ValueError:
                    parsed = None
                return SimpleNamespace(parsed=parsed, text=text, provider="cheaperinference",
                    finish_reason=choice.get("finish_reason"), usage=reply.get("usage", {}))

        context = SimpleNamespace(profile_name="", llm=Provider())
        plugin._EXTRACTOR_CONTEXT = context
        planning.set_planner(plugin._make_planner(context))
        extractor = plugin._entry_extractor(context, {"provider": "cheaperinference", "model": "models/deepseek-v4.1-flash-1017"})
        # Submission establishes the task without waiting on inference. The host
        # reconciles requirements when the asynchronous planning job starts.
        def host_request(task_id, action, **extra):
            if action == "queue_plan":
                requirements.set_semantic_extractor(extractor)
            # Inspection and acceptance must reach the same isolated host ledger.
            # Returning None here makes a valid plan read fail at the bridge.
            return plugin.request_plan_generation({"task_id": task_id, "action": action, **extra})

        mcp_tools._host_plan_request = host_request
        original_urlopen = urllib.request.urlopen
        gateway = None
        completions = []
        successful_reads = []
        if args.gateway_root:
            from tools.registry import ToolRegistry

            original_dispatch = ToolRegistry.dispatch

            def fixture_dispatch(registry, name, arguments, **kwargs):
                if name != "read_file" or not isinstance(arguments, dict):
                    return json.dumps({"error": "The fixture only permits reading README.md"})
                candidate = Path(str(arguments.get("path") or ""))
                candidate = (candidate if candidate.is_absolute() else project / candidate).resolve()
                if candidate != (project / "README.md").resolve():
                    return json.dumps({"error": "The requested file is outside the fixture allowance"})
                result = original_dispatch(registry, name, {**arguments, "path": str(candidate)}, **kwargs)
                parsed = json.loads(result) if isinstance(result, str) else result
                if isinstance(parsed, dict) and "# Fixture" in str(parsed.get("content") or ""):
                    successful_reads.append(True)
                return result

            ToolRegistry.dispatch = fixture_dispatch
            # Record wire shapes only, never request text or credentials.
            import httpx
            original_send = httpx.Client.send

            def observe_wire(client, request, *positional, **keywords):
                if request.url.host == "api.cheaperinference.com" and request.url.path.endswith("/chat/completions"):
                    try:
                        body = json.loads(request.content)
                        shapes = [{"role": m.get("role"), "content_type": type(m.get("content")).__name__,
                                   "has_tool_calls": bool(m.get("tool_calls"))}
                                  for m in body.get("messages", []) if isinstance(m, dict)]
                        print(json.dumps({"provider_message_shapes": shapes}), file=sys.stderr, flush=True)
                    except (ValueError, TypeError):
                        pass
                return original_send(client, request, *positional, **keywords)

            httpx.Client.send = observe_wire
            from tui_gateway import server as gateway
            original_emit = gateway._emit

            def observe_emit(event, sid, payload=None):
                if event == "message.complete":
                    completions.append({"session_id": sid, "status": (payload or {}).get("status"),
                                        "error": bool((payload or {}).get("error"))})
                return original_emit(event, sid, payload)

            gateway._emit = observe_emit

            def isolated_urlopen(request, *positional, **keywords):
                # The bridge's fixed host route is redirected in this process only.
                # It must never contact the operator's running Hermes host.
                url = request.full_url if isinstance(request, urllib.request.Request) else str(request)
                if url == "http://127.0.0.1:32145/planner/plan":
                    result = plugin.request_plan_generation(json.loads(request.data))
                    return io.BytesIO(json.dumps(result).encode())
                return original_urlopen(request, *positional, **keywords)

            urllib.request.urlopen = isolated_urlopen
        server = mcp_http.build_server(mcp_http.HttpConfig(host="127.0.0.1", port=0, db_path=str(ledger)))
        server.start_background()
        endpoint = f"http://127.0.0.1:{server.server_address[1]}/mcp"

        def call(name, **fields):
            identity = uuid.uuid4().hex
            body = {"jsonrpc": "2.0", "id": identity, "method": "tools/call", "params": {
                "name": name, "arguments": {"project_scope_id": registration.scope_id,
                    "credential": credential, "command_id": identity, **fields}}}
            request = urllib.request.Request(endpoint, data=json.dumps(body).encode(), method="POST",
                headers={"Content-Type": "application/json", "Accept": "application/json"})
            with urllib.request.urlopen(request, timeout=20) as response:
                reply = json.load(response)
            if reply.get("id") != identity:
                raise RuntimeError("MCP response identity mismatch")
            envelope = reply["result"]["structuredContent"]
            if envelope.get("command_id") != identity:
                raise RuntimeError("MCP command identity mismatch")
            return envelope

        try:
            if args.native_exe:
                if not gateway or not args.native_exe.is_file():
                    raise RuntimeError("Native acceptance requires the pinned Gateway and native executable")
                env = os.environ.copy()
                env.update(DOOFUS_TEST_ENDPOINT=endpoint, DOOFUS_TEST_SCOPE=registration.scope_id,
                    DOOFUS_TEST_CREDENTIAL=credential, DOOFUS_TEST_PROJECT=str(project),
                    HERMES_TEST_EXE=str(args.native_exe.resolve()))
                runner = subprocess.run(["node", str(Path(__file__).resolve().parents[1] /
                    "agent/acceptance/live-doofus-task-panel.mjs")], env=env, capture_output=True,
                    text=True, encoding="utf-8", timeout=700)
                try:
                    result = json.loads(runner.stdout)
                except ValueError:
                    raise RuntimeError("Native task panel returned no valid receipt") from None
                if runner.returncode or result.get("outcome") != "passed":
                    result["bridge_errors"] = bridge_errors
                    with db.connect(ledger) as diagnostic:
                        result["ledger_task_count"] = diagnostic.execute(
                            "SELECT COUNT(*) FROM tasks WHERE project_scope_id = ?", (registration.scope_id,)).fetchone()[0]
                    raise RuntimeError("Native task panel failed: " + json.dumps(result, ensure_ascii=True)[:4000])
                task, plan, run = result["task_id"], result["plan_id"], result["run_id"]
                detail = call("hermes_get_task", task_id=task)
                offered = call("hermes_get_plan", task_id=task)
                if detail.get("task_id") != task or not detail.get("data", {}).get("requirements"):
                    raise RuntimeError("Native task requirements were not extracted")
                if offered.get("plan_id") != plan or not offered.get("data", {}).get("accepted"):
                    raise RuntimeError("Native plan acceptance was not persisted")
                deadline = time.monotonic() + 180
                while time.monotonic() < deadline:
                    if successful_reads and any(e["status"] == "complete" and not e["error"] for e in completions):
                        break
                    time.sleep(1)
                else:
                    raise RuntimeError("Native-admitted host turn did not complete its scoped read")
                if (project / "README.md").read_text(encoding="utf-8") != "# Fixture\n\nA small planning fixture.\n":
                    raise RuntimeError("Read-only fixture content changed")
                receipt = {"schema_version": 1, "kind": "hermes_native_live_doofus_task_panel",
                    "outcome": "passed", "task_id": task, "plan_id": plan, "run_id": run,
                    "requirements_count": len(detail["data"]["requirements"]),
                    "stages": result["stages"], "host_read_verified": True, "fixture_unchanged": True,
                    "provider": "cheaperinference", "model": "models/deepseek-v4.1-flash-1017",
                    "limits": ["Isolated real bridge and host with read-only fixture tools.",
                               "The fixed host route is redirected within the fixture process."]}
                import tempfile as _tempfile
                output = Path(__file__).resolve().parents[1] / "artifacts/agent-ui" / ("live-native-doofus-task-" + uuid.uuid4().hex + ".json")
                fd, temporary = _tempfile.mkstemp(dir=output.parent, suffix=".tmp")
                try:
                    with os.fdopen(fd, "w", encoding="utf-8") as stream:
                        json.dump(receipt, stream, indent=2)
                        stream.write("\n")
                        stream.flush()
                        os.fsync(stream.fileno())
                    assert json.loads(Path(temporary).read_text(encoding="utf-8")) == receipt
                    os.replace(temporary, output)
                finally:
                    if os.path.exists(temporary):
                        os.unlink(temporary)
                print(json.dumps({"outcome": "passed", "receipt": str(output)}))
                return
            submitted = call("hermes_submit_task", project_root=str(project),
                request_text="Inspect README.md and report the heading it contains. Do not modify files.")
            if not submitted.get("ok") or not submitted.get("task_id"):
                raise RuntimeError(f"Task submission refused: {submitted.get('failure_code')}")
            task = submitted["task_id"]
            created = call("hermes_create_plan", task_id=task)
            if not created.get("ok"):
                raise RuntimeError(f"Plan request refused: {created.get('failure_code')}")
            deadline = time.monotonic() + 480
            while time.monotonic() < deadline:
                offered = call("hermes_get_plan", task_id=task)
                if offered.get("ok") and offered.get("plan_id"):
                    break
                if not offered.get("ok"):
                    detail = offered.get("data") or {}
                    job = detail.get("planning_job") or {}
                    reason = str(job.get("reason") or offered.get("failure_code") or "unknown")
                    reason = reason.replace(os.environ["CHEAPERINFERENCE_API_KEY"].strip(), "[redacted]")
                    raise RuntimeError(f"Planning terminated without an offer: {reason[:400]}")
                time.sleep(3)
            else:
                raise RuntimeError("No offered plan within the bounded deadline")
            plan = offered["plan_id"]
            denied = call("hermes_execute_plan", task_id=task, plan_id=plan)
            if denied.get("ok"):
                raise RuntimeError("Unaccepted execution was unexpectedly admitted")
            accepted = call("hermes_accept_plan", task_id=task, plan_id=plan,
                            reason="Operator reviewed the exact isolated fixture plan")
            if not accepted.get("ok"):
                raise RuntimeError(f"Exact plan acceptance refused: {accepted.get('failure_code')}")
            execution = "not_requested"
            if gateway:
                admitted = call("hermes_execute_plan", task_id=task, plan_id=plan)
                if not admitted.get("ok") or not admitted.get("run_id"):
                    raise RuntimeError(f"Execution admission refused: {admitted.get('failure_code')}")
                data = admitted.get("data") or {}
                sid = data.get("host_transport_session_id")
                if not sid or sid not in gateway._sessions:
                    raise RuntimeError("The admitted host session was not found")
                deadline = time.monotonic() + 180
                session = gateway._sessions[sid]
                while time.monotonic() < deadline:
                    thread = session.get("_run_thread")
                    if thread is not None and not thread.is_alive():
                        break
                    time.sleep(1)
                else:
                    raise RuntimeError("Isolated host turn did not settle within the deadline")
                if not any(event["session_id"] == sid and event["status"] == "complete"
                           and not event["error"] for event in completions):
                    status = completions[-1]["status"] if completions else "missing"
                    raise RuntimeError(f"Isolated host turn did not complete successfully (status={status})")
                if not successful_reads:
                    raise RuntimeError("Isolated host did not read the allowed fixture file")
                history = session.get("history") or []
                if session.get("agent_error") or not any(
                        isinstance(message, dict) and message.get("role") == "assistant"
                        and message.get("content") for message in history):
                    raise RuntimeError("Isolated host turn has no successful history")
                if (project / "README.md").read_text(encoding="utf-8") != "# Fixture\n\nA small planning fixture.\n":
                    raise RuntimeError("Read-only fixture content changed")
                execution = "admitted_and_host_turn_completed_with_verified_read"
            print(json.dumps({"outcome": "verified_isolated_real_planning", "task_id": task,
                "plan_id": plan, "execution_before_acceptance": "refused", "execution_after_acceptance": execution}))
        finally:
            diagnostic_logger.removeHandler(diagnostic_handler)
            server.begin_drain()
            server.drain_and_stop(timeout=15)
            if gateway:
                gateway._shutdown_sessions()
            urllib.request.urlopen = original_urlopen
            del credential


if __name__ == "__main__":
    main()
