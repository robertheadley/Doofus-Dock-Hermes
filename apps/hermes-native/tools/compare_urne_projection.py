#!/usr/bin/env python3
"""Validate and compare deterministic DoofusDock URNE projection snapshots."""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import tempfile
from pathlib import Path
from typing import Any


PROJECTION_VERSION = 2
ENVELOPE_SCHEMA_VERSION = 1
REVISION_RE = re.compile(r"^[0-9a-f]{40}$")


class ProjectionError(ValueError):
    """Raised when a projection or baseline envelope is malformed."""


def _reject_constant(value: str) -> None:
    raise ProjectionError(f"non-finite JSON number is not allowed: {value}")


def _json_bytes(value: Any) -> bytes:
    try:
        return json.dumps(
            value,
            sort_keys=True,
            separators=(",", ":"),
            ensure_ascii=False,
            allow_nan=False,
        ).encode("utf-8")
    except (TypeError, ValueError) as exc:
        raise ProjectionError(f"value is not canonical JSON: {exc}") from exc


def projection_sha256(projection: dict[str, Any]) -> str:
    return hashlib.sha256(_json_bytes(projection)).hexdigest()


def _require_revision(value: Any, field: str) -> str:
    if not isinstance(value, str) or not REVISION_RE.fullmatch(value):
        raise ProjectionError(f"{field} must be a 40-character lowercase Git revision")
    return value


def validate_projection(value: Any) -> dict[str, Any]:
    """Validate the URNE v2 envelope and enforce unique stable identities."""
    if not isinstance(value, dict):
        raise ProjectionError("projection must be a JSON object")
    if value.get("version") != PROJECTION_VERSION or isinstance(value.get("version"), bool):
        raise ProjectionError(f"projection.version must be {PROJECTION_VERSION}")
    for field in ("nodes", "edges", "diagnostics"):
        if not isinstance(value.get(field), list):
            raise ProjectionError(f"projection.{field} must be an array")
    sources = value.get("sources")
    if not isinstance(sources, dict) or any(
        not isinstance(key, str) or not isinstance(item, str)
        for key, item in sources.items()
    ):
        raise ProjectionError("projection.sources must be an object mapping source names to labels")

    node_ids: set[str] = set()
    for index, node in enumerate(value["nodes"]):
        if not isinstance(node, dict):
            raise ProjectionError(f"projection.nodes[{index}] must be an object")
        identity = node.get("id")
        if not isinstance(identity, str) or not identity:
            raise ProjectionError(f"projection.nodes[{index}].id must be a non-empty string")
        if identity in node_ids:
            raise ProjectionError(f"duplicate node identity: {identity}")
        node_ids.add(identity)

    edge_ids: set[tuple[str, str, str]] = set()
    for index, edge in enumerate(value["edges"]):
        if not isinstance(edge, dict):
            raise ProjectionError(f"projection.edges[{index}] must be an object")
        identity_parts = tuple(edge.get(field) for field in ("source", "target", "type"))
        if any(not isinstance(part, str) or not part for part in identity_parts):
            raise ProjectionError(
                f"projection.edges[{index}] requires non-empty source, target, and type strings"
            )
        identity = identity_parts  # type: ignore[assignment]
        if identity in edge_ids:
            raise ProjectionError(f"duplicate edge identity: {identity!r}")
        edge_ids.add(identity)

    _json_bytes(value)
    return value


def make_baseline_envelope(projection: Any, framework_revision: str) -> dict[str, Any]:
    clean = validate_projection(projection)
    return {
        "schema_version": ENVELOPE_SCHEMA_VERSION,
        "framework_revision": _require_revision(framework_revision, "framework_revision"),
        "projection_sha256": projection_sha256(clean),
        "projection": clean,
    }


def validate_baseline(value: Any) -> dict[str, Any]:
    if not isinstance(value, dict):
        raise ProjectionError("baseline envelope must be a JSON object")
    if value.get("schema_version") != ENVELOPE_SCHEMA_VERSION or isinstance(
        value.get("schema_version"), bool
    ):
        raise ProjectionError(f"baseline.schema_version must be {ENVELOPE_SCHEMA_VERSION}")
    revision = _require_revision(value.get("framework_revision"), "baseline.framework_revision")
    projection = validate_projection(value.get("projection"))
    digest = value.get("projection_sha256")
    expected = projection_sha256(projection)
    if not isinstance(digest, str) or digest != expected:
        raise ProjectionError("baseline.projection_sha256 does not match its projection")
    return {
        "schema_version": ENVELOPE_SCHEMA_VERSION,
        "framework_revision": revision,
        "projection_sha256": digest,
        "projection": projection,
    }


def _node_map(projection: dict[str, Any]) -> dict[str, dict[str, Any]]:
    return {item["id"]: item for item in projection["nodes"]}


def _edge_key(edge: dict[str, Any]) -> tuple[str, str, str]:
    return edge["source"], edge["target"], edge["type"]


def _edge_map(projection: dict[str, Any]) -> dict[tuple[str, str, str], dict[str, Any]]:
    return {_edge_key(item): item for item in projection["edges"]}


def _edge_identity(key: tuple[str, str, str]) -> dict[str, str]:
    return {"source": key[0], "target": key[1], "type": key[2]}


def compare_projections(
    baseline_envelope: Any,
    candidate_projection: Any,
    candidate_revision: str,
) -> dict[str, Any]:
    baseline = validate_baseline(baseline_envelope)
    candidate = validate_projection(candidate_projection)
    candidate_revision = _require_revision(candidate_revision, "candidate_revision")
    old_projection = baseline["projection"]

    old_nodes, new_nodes = _node_map(old_projection), _node_map(candidate)
    old_node_ids, new_node_ids = set(old_nodes), set(new_nodes)
    node_added = sorted(new_node_ids - old_node_ids)
    node_removed = sorted(old_node_ids - new_node_ids)
    node_changed = sorted(
        identity
        for identity in old_node_ids & new_node_ids
        if _json_bytes(old_nodes[identity]) != _json_bytes(new_nodes[identity])
    )

    old_edges, new_edges = _edge_map(old_projection), _edge_map(candidate)
    old_edge_ids, new_edge_ids = set(old_edges), set(new_edges)
    edge_added = sorted(new_edge_ids - old_edge_ids)
    edge_removed = sorted(old_edge_ids - new_edge_ids)
    edge_changed = sorted(
        identity
        for identity in old_edge_ids & new_edge_ids
        if _json_bytes(old_edges[identity]) != _json_bytes(new_edges[identity])
    )
    baseline_hash = baseline["projection_sha256"]
    candidate_hash = projection_sha256(candidate)
    return {
        "schema_version": ENVELOPE_SCHEMA_VERSION,
        "baseline_revision": baseline["framework_revision"],
        "candidate_revision": candidate_revision,
        "baseline_projection_sha256": baseline_hash,
        "candidate_projection_sha256": candidate_hash,
        "changed": baseline_hash != candidate_hash,
        "nodes": {
            "added": node_added,
            "removed": node_removed,
            "changed": node_changed,
        },
        "edges": {
            "added": [_edge_identity(item) for item in edge_added],
            "removed": [_edge_identity(item) for item in edge_removed],
            "changed": [_edge_identity(item) for item in edge_changed],
        },
    }


def _read_json(path: Path) -> Any:
    try:
        with path.open("r", encoding="utf-8") as handle:
            return json.load(handle, parse_constant=_reject_constant)
    except (OSError, json.JSONDecodeError) as exc:
        raise ProjectionError(f"cannot read JSON from {path}: {exc}") from exc


def atomic_write_json(path: Path, value: Any) -> None:
    """Write validated JSON through a sibling temp and atomic replacement."""
    encoded = json.dumps(value, indent=2, ensure_ascii=False, allow_nan=False) + "\n"
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary: str | None = None
    try:
        with tempfile.NamedTemporaryFile(
            mode="w", encoding="utf-8", newline="\n", dir=path.parent,
            prefix=f".{path.name}.", suffix=".tmp", delete=False
        ) as handle:
            temporary = handle.name
            handle.write(encoded)
            handle.flush()
            os.fsync(handle.fileno())
        with open(temporary, "r", encoding="utf-8") as handle:
            staged = json.load(handle, parse_constant=_reject_constant)
        if staged != value:
            raise ProjectionError("staged JSON did not round-trip to the requested value")
        os.replace(temporary, path)
        temporary = None
    finally:
        if temporary is not None:
            try:
                os.unlink(temporary)
            except FileNotFoundError:
                pass


def atomic_update_baseline(path: Path, projection: Any, framework_revision: str) -> dict[str, Any]:
    """Validate then atomically replace a baseline file via a sibling temporary."""
    envelope = make_baseline_envelope(projection, framework_revision)
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary: str | None = None
    try:
        with tempfile.NamedTemporaryFile(
            mode="w", encoding="utf-8", newline="\n", dir=path.parent,
            prefix=f".{path.name}.", suffix=".tmp", delete=False
        ) as handle:
            temporary = handle.name
            json.dump(envelope, handle, indent=2, ensure_ascii=False, allow_nan=False)
            handle.write("\n")
            handle.flush()
            os.fsync(handle.fileno())
        staged = validate_baseline(_read_json(Path(temporary)))
        if staged != envelope:
            raise ProjectionError("staged baseline did not round-trip to the validated envelope")
        os.replace(temporary, path)
        temporary = None
        return envelope
    finally:
        if temporary is not None:
            try:
                os.unlink(temporary)
            except FileNotFoundError:
                pass


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline", type=Path, required=True, help="baseline envelope JSON")
    parser.add_argument("--candidate", type=Path, required=True, help="raw candidate URNE JSON")
    parser.add_argument("--candidate-revision", required=True, help="40-character framework Git SHA")
    parser.add_argument("--output", type=Path, help="atomically write the comparison JSON report")
    parser.add_argument("--update-baseline", action="store_true", help="atomically replace baseline with candidate")
    args = parser.parse_args(argv)
    try:
        baseline = validate_baseline(_read_json(args.baseline))
        candidate = validate_projection(_read_json(args.candidate))
        result = compare_projections(baseline, candidate, args.candidate_revision)
        if args.update_baseline:
            atomic_update_baseline(args.baseline, candidate, args.candidate_revision)
            result["baseline_updated"] = True
        if args.output:
            atomic_write_json(args.output, result)
        print(json.dumps(result, indent=2, ensure_ascii=False, sort_keys=True))
    except ProjectionError as exc:
        parser.error(str(exc))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
