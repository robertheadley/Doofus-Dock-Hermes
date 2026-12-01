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
RECOVERY_MODE = os.environ.get("HERMES_MOCK_ENABLE_RECOVERY") == "1"
DISCONNECT_TARGET_PATH = Path(os.environ["HERMES_MOCK_DISCONNECT_TARGET_PATH"]) if RECOVERY_MODE else None
OPEN_REQUESTS: list[dict[str, object]] = []
CONNECTION_COUNT = 0
APPROVAL_WIRE_ID = "approval-fixture-wire"
CLARIFY_WIRE_ID = "clarify-fixture-wire"
SYNTHETIC_TICKET = "hermes-native-approval-fixture-ticket"
COMPLETE = asyncio.Event()
SEND_LOCKS: dict[int, asyncio.Lock] = {}

RECORD: dict[str, object] = {
    "schema_version": 1,
    "kind": "hermes_native_mock_approval_gateway",
    "loopback_only": True,
    "ticket_offered": False,
    "methods": [],
    "session_resumed": False,
    "connection_count": 0,
    "disconnection_count": 0,
    "replayed_open_request_ids": [],
    "replay_count": 0,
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


def response_for(method: str, params: dict[str, object], connection_index: int) -> dict[str, object]:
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
        open_requests = list(OPEN_REQUESTS) if RECOVERY_MODE and connection_index > 1 else []
        if RECOVERY_MODE and connection_index > 1:
            replayed = list(RECORD.get("replayed_open_request_ids", []))
            replayed.extend(item["id"] for item in open_requests if item["id"] not in replayed)
            record_update(
                replay_count=int(RECORD.get("replay_count", 0)) + 1,
                replayed_open_request_ids=replayed,
            )
        return {
            "events": [],
            "open_requests": open_requests,
            "latest_seq": 0,
            "replay_epoch": "approval-fixture-epoch",
            "snapshot_required": False,
        }
    if method == "model.options":
        return {"providers": [], "provider": None, "model": None}
    return {}


async def send_json(websocket, payload: dict[str, object]) -> None:
    lock = SEND_LOCKS.setdefault(id(websocket), asyncio.Lock())
    async with lock:
        await websocket.send(json.dumps(payload, separators=(",", ":")))


async def send_server_request(websocket, request_id: str, method: str, params: dict[str, object]) -> None:
    await send_json(
        websocket,
        {"jsonrpc": "2.0", "id": request_id, "method": method, "params": params},
    )


async def send_approval_after_gate(websocket) -> None:
    deadline = asyncio.get_running_loop().time() + 30
    while not APPROVAL_GATE_PATH.is_file():
        if asyncio.get_running_loop().time() >= deadline:
            raise TimeoutError("UI did not confirm the active resumed session")
        await asyncio.sleep(0.025)
    if websocket.close_code is not None:
        return
    record_update(session_owner_ready=True)
    await send_json(
        websocket,
        {
            "jsonrpc": "2.0",
            "method": "event",
            "params": {
                "type": "message.delta",
                "session_id": "runtime-session",
                "profile": PROFILE_ID,
                "seq": 1,
                "replay_epoch": "approval-fixture-epoch",
                "payload": {"text": "Tool approval is waiting."},
            },
        },
    )
    approval_request = {
        "id": APPROVAL_WIRE_ID,
        "method": "approval",
        "params": {
            "session_id": "runtime-session",
            "profile": PROFILE_ID,
            "request_id": "approval-fixture",
            "command": "python -m unittest -q",
            "choices": ["once", "deny"],
            "allow_permanent": False,
        },
    }
    OPEN_REQUESTS.append(approval_request)
    await send_server_request(websocket, APPROVAL_WIRE_ID, "approval", approval_request["params"])


async def receive_frames(websocket):
    while True:
        if RECOVERY_MODE and DISCONNECT_TARGET_PATH is not None:
            try:
                requested = int(DISCONNECT_TARGET_PATH.read_text(encoding="ascii").strip())
            except (FileNotFoundError, ValueError):
                requested = 0
            completed = int(RECORD.get("disconnection_count", 0))
            if requested > completed:
                record_update(disconnection_count=requested)
                await websocket.close(code=1012, reason="acceptance disconnect")
                return
        try:
            yield await asyncio.wait_for(websocket.recv(), timeout=0.05)
        except asyncio.TimeoutError:
            continue
        except websockets.ConnectionClosed:
            return


async def handler(websocket) -> None:
    global CONNECTION_COUNT
    CONNECTION_COUNT += 1
    connection_index = CONNECTION_COUNT
    record_update(connection_count=connection_index)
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

    await send_json(
        websocket,
        {"jsonrpc": "2.0", "method": "event", "params": {"type": "gateway.ready"}},
    )
    async for raw in receive_frames(websocket):
        frame = json.loads(raw)
        method = frame.get("method")
        if method is None:
            if frame.get("id") == APPROVAL_WIRE_ID:
                if isinstance(frame.get("error"), dict):
                    record_update(approval_response_error=frame["error"].get("message", "request rejected"))
                    continue
                choice = frame.get("result", {}).get("choice")
                record_update(approval_choice=choice)
                OPEN_REQUESTS[:] = [item for item in OPEN_REQUESTS if item.get("id") != APPROVAL_WIRE_ID]
                if choice != "once":
                    await websocket.close(code=1008, reason="unexpected approval choice")
                    return
                clarify_request = {
                    "id": CLARIFY_WIRE_ID,
                    "method": "clarify",
                    "params": {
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
                }
                OPEN_REQUESTS.append(clarify_request)
                await send_server_request(websocket, CLARIFY_WIRE_ID, "clarify", clarify_request["params"])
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
                OPEN_REQUESTS[:] = [item for item in OPEN_REQUESTS if item.get("id") != CLARIFY_WIRE_ID]
                COMPLETE.set()
            continue

        await send_json(
            websocket,
            {"jsonrpc": "2.0", "id": wire_id, "result": response_for(method, params, connection_index)},
        )

        if method == "session.resume":
            record_update(session_resumed=True)
            asyncio.create_task(send_approval_after_gate(websocket))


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
