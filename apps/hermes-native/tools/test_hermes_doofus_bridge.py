#!/usr/bin/env python3
"""Exercise the native read client against the real bridge on an isolated ledger.

Run with the Hermes-Doofus Python environment and --hermes-root pointing at its
checkout. The fixture creates an ephemeral database and credential, binds a
loopback port, and removes the fixture after the Rust test exits.
"""

import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--hermes-root", type=Path, required=True)
    args = parser.parse_args()
    root = args.hermes_root.resolve()
    if not (root / "doofus_hermes/services/mcp_http.py").is_file():
        parser.error("--hermes-root must be a Hermes-Doofus checkout")
    sys.path.insert(0, str(root))
    from doofus_hermes.domain import events as event_types
    from doofus_hermes.services import mcp_http, mcp_tools, vault_crypto
    from doofus_hermes.services.mcp_bridge import CredentialAuthority
    from doofus_hermes.storage import db
    from doofus_hermes.storage.store import EventStore

    with tempfile.TemporaryDirectory(prefix="doofus-native-mcp-") as temporary:
        ledger = Path(temporary) / "fixture.db"
        conn = db.connect(ledger)
        db.migrate(conn)
        try:
            for scope in ("fixture-scope", "other-scope"):
                conn.execute(
                    "INSERT INTO projects (project_id, display_name, status, created_at) VALUES (?,?,?,?)",
                    ("project-" + scope, scope, "active", "2026-12-01T00:00:00Z"))
                conn.execute(
                    "INSERT INTO project_scopes (scope_id, project_id, repository_id, worktree_id, "
                    "repository_kind, confidence, derivation_json, status, created_at) VALUES (?,?,?,?,?,?,?,?,?)",
                    (scope, "project-" + scope, "repository:v1:" + scope, "worktree:v1:" + scope,
                     "git", "established", json.dumps({"derivation": "fixture"}), "active",
                     "2026-12-01T00:00:00Z"))
            for task, scope in (("fixture-task", "fixture-scope"), ("other-task", "other-scope")):
                conn.execute(
                    "INSERT INTO tasks (task_id, workspace_id, request_hash, canonical_request, extraction_status, "
                    "confidence, created_at, updated_at, project_scope_id, disposition, disposition_reason, "
                    "disposition_at, disposition_by) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?)",
                    (task, scope, "hash-" + task, "Verify the native task panel", "complete", 0.9,
                     "2026-12-01T00:00:00Z", "2026-12-01T00:00:00Z", scope, "", "", "", ""))
                conn.execute(
                    "INSERT INTO requirements (requirement_uid, task_id, req_id, text, acceptance_json, priority, "
                    "status, created_at, updated_at, obligation_kind, verification_applicability, provenance_json, "
                    "classification_json) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?)",
                    ("uid-" + task, task, "REQ-001", "The task is scoped", '["check scope"]', "must",
                     "captured", "2026-12-01T00:00:00Z", "2026-12-01T00:00:00Z", "requirement", "current",
                     '{"mode":"semantic","status":"complete"}', '{"kind":"requirement"}'))
            conn.execute(
                "INSERT INTO runs (run_id, session_id, task_id, status, started_at, project_scope_id, "
                "workspace_id, request_hash, schema_version, plugin_version) VALUES (?,?,?,?,?,?,?,?,?,?)",
                ("fixture-run", "fixture-session", "fixture-task", "active", "2026-12-01T00:00:00Z",
                 "fixture-scope", "fixture-scope", "hash-fixture-task", 29, "1.0"))
            conn.execute(
                "INSERT INTO evidence (evidence_id, run_id, requirement_uid, kind, locator, detail_json, status, "
                "outcome, captured_at, retired_at, retired_reason, retired_by) VALUES (?,?,?,?,?,?,?,?,?,?,?,?)",
                ("fixture-evidence", "fixture-run", "uid-fixture-task", "test_result", "fixture-test",
                 "{}", "explicit", "pass", "2026-12-01T00:00:00Z", "", "", ""))
            conn.commit()
            plan = {"plan_id": "fixture-plan", "revision": 1, "source": "host",
                    "goal": "Verify scoped task", "steps": [{"id": "step-1", "intent": "Inspect task", "requirements": ["REQ-001"], "depends_on": []}],
                    "scope": {"read_only": True}, "completion_conditions": ["Scoped read succeeds"]}
            EventStore(conn).append(event_types.EventType.PLAN_CREATED, task_id="fixture-task",
                payload={"plan_id": plan["plan_id"], "revision": 1, "plan": plan})
            EventStore(conn).append(event_types.EventType.PLAN_ACCEPTED, task_id="fixture-task",
                status="accepted", payload={"plan_id": plan["plan_id"], "revision": 1})
            issued = CredentialAuthority(conn, backend=vault_crypto.resolve_backend()).issue(
                project_scope_id="fixture-scope", mutation_authority="read")
            credential = issued.pop("credential")
            # The isolated fixture has no host planner. Use the documented ledger fallback.
            mcp_tools._host_plan_request = lambda *_args, **_kwargs: {"ok": False, "reason": "fixture has no host"}
            server = mcp_http.build_server(mcp_http.HttpConfig(host="127.0.0.1", port=0, db_path=str(ledger)))
            server.start_background()
            try:
                env = os.environ.copy()
                env.update(DOOFUS_TEST_ENDPOINT=f"http://127.0.0.1:{server.server_address[1]}/mcp",
                           DOOFUS_TEST_SCOPE="fixture-scope", DOOFUS_TEST_CREDENTIAL=credential)
                result = subprocess.run(["cargo", "test", "--locked", "--jobs", "1", "-p", "hermes-native",
                    "--features", "agent-automation", "hermes_doofus_client::tests::isolated_real_bridge_round_trip",
                    "--", "--ignored", "--exact", "--test-threads=1"],
                    cwd=Path(__file__).resolve().parents[3], env=env, check=False)
                return result.returncode
            finally:
                server.begin_drain()
                server.drain_and_stop(timeout=15)
                del credential
        finally:
            conn.close()


if __name__ == "__main__":
    raise SystemExit(main())
