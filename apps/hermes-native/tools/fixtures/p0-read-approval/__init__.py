"""Acceptance-only gate for two explicitly scoped read-only fixture files."""
from pathlib import Path
import os

def before(tool_name="", args=None, **kwargs):
    root = Path(os.environ["HERMES_P0_READ_FIXTURE"]).resolve()
    if tool_name != "read_file" or not isinstance(args, dict) or not isinstance(args.get("path"), str):
        return {"action": "block", "message": "Acceptance fixture permits only scoped file reads."}
    try:
        target = Path(args["path"]).resolve()
    except (OSError, ValueError):
        return {"action": "block", "message": "Invalid acceptance fixture path."}
    if target.parent != root or target.name not in ("deny.txt", "allow.txt"):
        return {"action": "block", "message": "Read is outside the acceptance fixture."}
    return {"action": "approve", "message": "Read-only acceptance fixture " + target.name,
            "rule_key": "p0-fixture-" + target.name}

def register(ctx):
    ctx.register_hook("pre_tool_call", before)
