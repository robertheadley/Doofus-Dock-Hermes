"""Loopback-only WebSocket fixture for packaged Hermes approval acceptance."""

from __future__ import annotations

import asyncio
import json
import os
import sys
from pathlib import Path

import websockets


PROFILE_ID = os.environ["HERMES_MOCK_PROFILE_ID"]
INSTANCE_ID = "approval-fixture-instance"
RECORD_PATH = Path(os.environ["HERMES_MOCK_RECORD_PATH"])
APPROVAL_GATE_PATH = Path(os.environ["HERMES_MOCK_APPROVAL_GATE_PATH"])
APPROVAL_WIRE_ID = "approval-fixture-wire"
CLARIFY_WIRE_ID = "clarify-fixture-wire"
SYNTHETIC_TICKET = "hermes-native-approval-fixture-ticket"
COMPLETE = asyncio.Event()

RECORD: dict[str, object] = {
    "schema_version": 1,
    "kind": "hermes_native_mock_approval_gateway",
    "loopback_only": True,
    "ticket_offered": False,
    "methods": [],
    "session_resumed": False,
    "session_owner_ready": False,
    "approval_response_error": None,
    "approval_choice": None,
    "clarify_lock_question": None,
    "clarify_lock_answer": None,
    "clarify_lock_acknowledged": False,
}


def record_update(**values: object) -> None:
    RECORD.update(values)
    temporary = RECORD_PATH.with_suffix(".tmp")
    temporary.write_text(json.dumps(RECORD, separators=(",", ":")), encoding="utf-8")
    os.replace(temporary, RECORD_PATH)


def runtime_description() -> dict[str, object]:
    return {
        "instance_id": INSTANCE_ID,
        "profile_id": PROFILE_ID,
        "authority_epoch": 1,
        "capabilities": ["session-authority-v1"],
        "session_create": {"sources": ["gui"], "parameters": []},
    }


def session_row() -> dict[str, object]:
    return {
        "id": "stored-session",
        "profile": PROFILE_ID,
        "title": "Approval Fixture",
        "preview": "Disposable local Gateway session",
        "message_count": 0,
        "source": "desktop",
        "started_at": 1764500000.0,
        "last_active": 1764500000.0,
        "pinned": False,
        "unread": False,
        "archived": False,
    }


def response_for(method: str, params: dict[str, object]) -> dict[str, object]:
    if method == "client.capabilities":
        return {"accepted": True}
    if method == "runtime.describe":
        return runtime_description()
    if method == "session.list":
        if params.get("scope") == "stored":
            return {"scope": "stored", "sessions": []}
        return {"scope": "live", "sessions": [session_row()]}
    if method == "session.resume":
        return {
            "session_id": "runtime-session",
            "stored_session_id": "stored-session",
            "message_count": 0,
            "messages": [],
        }
    if method == "session.events.since":
        return {
            "events": [],
            "open_requests": [],
            "latest_seq": 0,
            "replay_epoch": "approval-fixture-epoch",
            "snapshot_required": False,
        }
    if method == "model.options":
        return {"providers": [], "provider": None, "model": None}
    return {}


async def send_server_request(websocket, request_id: str, method: str, params: dict[str, object]) -> None:
    await websocket.send(
        json.dumps(
            {"jsonrpc": "2.0", "id": request_id, "method": method, "params": params},
            separators=(",", ":"),
        )
    )


async def handler(websocket) -> None:
    offered = ""
    request = getattr(websocket, "request", None)
    if request is not None:
        offered = request.headers.get("Sec-WebSocket-Protocol", "")
    record_update(
        ticket_offered=(
            "hermes-gateway-v1" in offered
            and f"hermes-gateway-ticket.{SYNTHETIC_TICKET}" in offered
        ),
        websocket_protocol=websocket.subprotocol,
    )
    if websocket.subprotocol != "hermes-gateway-v1" or not RECORD["ticket_offered"]:
        await websocket.close(code=1008, reason="fixture protocol mismatch")
        return

    await websocket.send(
        json.dumps(
            {
                "jsonrpc": "2.0",
                "method": "event",
                "params": {"type": "gateway.ready"},
            },
            separators=(",", ":"),
        )
    )
    async for raw in websocket:
        frame = json.loads(raw)
        method = frame.get("method")
        if method is None:
            if frame.get("id") == APPROVAL_WIRE_ID:
                if isinstance(frame.get("error"), dict):
                    record_update(approval_response_error=frame["error"].get("message", "request rejected"))
                    continue
                choice = frame.get("result", {}).get("choice")
                record_update(approval_choice=choice)
                if choice != "once":
                    await websocket.close(code=1008, reason="unexpected approval choice")
                    return
                await send_server_request(
                    websocket,
                    CLARIFY_WIRE_ID,
                    "clarify",
                    {
                        "session_id": "runtime-session",
                        "profile": PROFILE_ID,
                        "questions": [
                            {
                                "qid": "target-interface",
                                "question": "Which interface should this fixture use?",
                                "choices": ["Desktop", "CLI"],
                            }
                        ],
                    },
                )
            continue

        methods = list(RECORD["methods"])
        methods.append(method)
        record_update(methods=methods)
        params = frame.get("params") if isinstance(frame.get("params"), dict) else {}
        wire_id = frame.get("id")

        if method == "clarify.lock":
            request_id = params.get("request_id")
            question_id = params.get("question_id")
            answer = params.get("answer")
            record_update(
                clarify_lock_question=question_id,
                clarify_lock_answer=answer,
            )
            await websocket.send(
                json.dumps(
                    {"jsonrpc": "2.0", "id": wire_id, "result": {"status": "ok"}},
                    separators=(",", ":"),
                )
            )
            record_update(
                clarify_lock_acknowledged=(
                    request_id == CLARIFY_WIRE_ID
                    and question_id == "target-interface"
                    and answer == "Desktop"
                )
            )
            if RECORD["clarify_lock_acknowledged"]:
                COMPLETE.set()
            continue

        await websocket.send(
            json.dumps(
                {"jsonrpc": "2.0", "id": wire_id, "result": response_for(method, params)},
                separators=(",", ":"),
            )
        )

        if method == "session.resume":
            record_update(session_resumed=True)
            deadline = asyncio.get_running_loop().time() + 30
            while not APPROVAL_GATE_PATH.is_file():
                if asyncio.get_running_loop().time() >= deadline:
                    raise TimeoutError("UI did not confirm the active resumed session")
                await asyncio.sleep(0.025)
            record_update(session_owner_ready=True)
            await send_server_request(
                websocket,
                APPROVAL_WIRE_ID,
                "approval",
                {
                    "session_id": "runtime-session",
                    "profile": PROFILE_ID,
                    "request_id": "approval-fixture",
                    "command": "python -m unittest -q",
                    "choices": ["once", "deny"],
                    "allow_permanent": False,
                },
            )


async def main() -> None:
    record_update(server_ready=False)
    async with websockets.serve(
        handler,
        "127.0.0.1",
        0,
        subprotocols=["hermes-gateway-v1"],
        max_size=64 * 1024,
        ping_interval=None,
    ) as server:
        port = server.sockets[0].getsockname()[1]
        record_update(server_ready=True, port=port)
        print(f"READY {port}", flush=True)
        await COMPLETE.wait()
        await asyncio.Event().wait()


if __name__ == "__main__":
    try:
        asyncio.run(main())
    except Exception as error:  # redact exceptions and protect acceptance logs
        print(f"MOCK_GATEWAY_ERROR {type(error).__name__}", file=sys.stderr, flush=True)
        raise SystemExit(2)
