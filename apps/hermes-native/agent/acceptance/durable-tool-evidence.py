#!/usr/bin/env python3
"""Extract redacted tool evidence from one pinned Hermes Gateway session."""

from __future__ import annotations

import json
import ntpath
import re
import sqlite3
import sys
from pathlib import Path
from urllib.parse import quote


def parse_object(value: object) -> dict:
    if isinstance(value, dict):
        return value
    if isinstance(value, str):
        try:
            parsed = json.loads(value)
        except json.JSONDecodeError:
            return {}
        return parsed if isinstance(parsed, dict) else {}
    return {}


def extract(profile: Path, session_id: str) -> dict:
    database = (profile / "state.db").resolve(strict=True)
    uri = f"file:{quote(str(database), safe='/:\\')}?mode=ro"
    connection = sqlite3.connect(uri, uri=True, timeout=3)
    try:
        rows = connection.execute(
            "SELECT role, content, tool_call_id, tool_calls, tool_name "
            "FROM messages WHERE session_id = ? ORDER BY id",
            (session_id,),
        ).fetchall()
    finally:
        connection.close()
    if not rows:
        raise ValueError("session has no persisted transcript rows")

    declared: dict[str, tuple[int, str, dict]] = {}
    for index, (role, _content, _call_id, tool_calls, _tool_name) in enumerate(rows):
        if role != "assistant":
            continue
        try:
            calls = json.loads(tool_calls or "[]")
        except json.JSONDecodeError:
            continue
        if not isinstance(calls, list):
            continue
        for call in calls:
            if not isinstance(call, dict) or not isinstance(call.get("id"), str):
                continue
            function = call.get("function") if isinstance(call.get("function"), dict) else call
            arguments = parse_object(function.get("arguments"))
            name = function.get("name")
            if isinstance(name, str):
                declared[call["id"]] = (index, name, arguments)

    evidence = []
    for index, (role, content, call_id, _tool_calls, stored_tool_name) in enumerate(rows):
        if role != "tool" or not isinstance(call_id, str) or call_id not in declared:
            continue
        _call_index, name, arguments = declared[call_id]
        result = parse_object(content)
        record = {"index": index, "tool": name}
        if name == "read_file":
            raw_path = arguments.get("path")
            record["file"] = ntpath.basename(str(raw_path).replace("/", "\\")) if raw_path else None
            total = result.get("total_lines")
            body = result.get("content")
            numbers = []
            if isinstance(body, str):
                numbers = [
                    int(match.group(1))
                    for line in body.splitlines()
                    for match in [re.match(r"^\s*(\d+)\|", line)]
                    if match
                ]
            record["total_lines"] = total if isinstance(total, int) and not isinstance(total, bool) else None
            record["first_line"] = min(numbers) if numbers else None
            record["last_line"] = max(numbers) if numbers else None
            record["line_count"] = len(numbers)
            record["page_contiguous"] = bool(numbers) and sorted(numbers) == list(range(min(numbers), max(numbers) + 1))
            record["truncated"] = result.get("truncated") if isinstance(result.get("truncated"), bool) else None
            record["success"] = (
                bool(numbers)
                and result.get("not_found") is not True
                and result.get("is_binary") is not True
            )
        elif name == "patch":
            raw_path = arguments.get("path")
            record["file"] = ntpath.basename(str(raw_path).replace("/", "\\")) if raw_path else None
            record["success"] = result.get("success") is True
        elif name == "terminal":
            command = arguments.get("command")
            record["command"] = command if isinstance(command, str) else None
            exit_code = result.get("exit_code")
            record["exit_code"] = exit_code if isinstance(exit_code, int) and not isinstance(exit_code, bool) else None
        else:
            record["success"] = not bool(result.get("error"))
        if stored_tool_name and stored_tool_name != name:
            record["tool_name_mismatch"] = True
        evidence.append(record)

    return {"calls": evidence}


def main() -> int:
    if len(sys.argv) != 3:
        print("usage: durable-tool-evidence.py PROFILE SESSION_ID", file=sys.stderr)
        return 2
    try:
        print(json.dumps(extract(Path(sys.argv[1]), sys.argv[2]), separators=(",", ":")))
    except Exception as error:  # keep database content and local secrets out of diagnostics
        print(f"could not extract persisted tool evidence ({type(error).__name__})", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
