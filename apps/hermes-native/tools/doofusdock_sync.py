#!/usr/bin/env python3
"""Deterministic audit of Hermes' pinned and vendored DoofusDock source."""

from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
UPSTREAM_URL = "https://github.com/robertheadley/doofusdock.git"
MANIFESTS = (
    "Cargo.toml",
    "apps/hermes-native/Cargo.toml",
    "apps/hermes-native-rev1/Cargo.toml",
)
PACKAGES = {
    "doofusdock-core": "crates/doofusdock-core",
    "doofusdock-presentation": "crates/doofusdock-presentation",
    "doofusdock-render-egui": "crates/doofusdock-render-egui",
    "doofus-ucm": "crates/doofus-ucm",
}
LOCKFILES = ("Cargo.lock", "apps/hermes-native-rev1/Cargo.lock")
IGNORED_VENDOR_FILES = {"Cargo.toml", "Cargo.lock", "VENDOR_NOTES.md", "LICENSE"}
OVERLAYS = {
    "doofusdock-core": ["tests/group_minimize_contract.rs"],
    "doofusdock-presentation": ["tests/group_minimize_projection.rs"],
    "doofusdock-render-egui": [],
    "doofus-ucm": [],
}
THREE_WAY_OVERLAYS = {
    "doofusdock-core": ["src/a2ui.rs"],
    "doofusdock-presentation": ["src/lib.rs", "src/motion_blur.rs"],
    "doofusdock-render-egui": [],
    "doofus-ucm": [],
}


def git(repo: Path, *args: str, binary: bool = False):
    result = subprocess.run(
        ["git", "-C", str(repo), *args],
        check=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
    )
    return result.stdout if binary else result.stdout.decode("utf-8").strip()


def source_revision(text: str, label: str) -> str:
    found = re.findall(r"\brev\s*=\s*\"([0-9a-f]{40})\"", text)
    if not found or len(set(found)) != 1:
        raise ValueError(f"{label} must contain one consistent 40-character DoofusDock pin; found {sorted(set(found))}")
    return found[0]


def normalized(data: bytes) -> bytes:
    return data.replace(b"\r\n", b"\n")


def upstream_file(repo: Path, revision: str, path: str) -> bytes | None:
    result = subprocess.run(
        ["git", "-C", str(repo), "show", f"{revision}:{path}"],
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
    )
    return result.stdout if result.returncode == 0 else None


def vendor_audit(repo: Path, revision: str, upstream_repo: Path | None) -> dict:
    result = {}
    for package, source_prefix in PACKAGES.items():
        vendor_root = repo / "apps" / "hermes-native" / "vendor" / package
        metadata = vendor_root / "Cargo.toml"
        metadata_revision = None
        if metadata.exists():
            match = re.search(r'^source_revision\s*=\s*"([0-9a-f]{40})"', metadata.read_text(encoding="utf-8"), re.M)
            metadata_revision = match.group(1) if match else None
        row = {
            "source_revision": metadata_revision,
            "matches_pin": metadata_revision == revision,
            "upstream_comparison": "not_checked",
            "mismatches": [],
            "preserved_hermes_overlays": sorted(set(OVERLAYS[package]) | set(THREE_WAY_OVERLAYS[package])),
        }
        if upstream_repo is not None:
            names = git(upstream_repo, "ls-tree", "-r", "--name-only", revision, "--", source_prefix).splitlines()
            upstream_names = {
                name[len(source_prefix) + 1 :]
                for name in names
                if name.startswith(source_prefix + "/") and Path(name).name not in IGNORED_VENDOR_FILES
            }
            local_names = {
                path.relative_to(vendor_root).as_posix()
                for path in vendor_root.rglob("*")
                if path.is_file() and path.name not in IGNORED_VENDOR_FILES and "target" not in path.parts
            }
            overlays = set(OVERLAYS[package])
            mismatches = []
            for relative in sorted(upstream_names | local_names):
                if relative in overlays or relative in THREE_WAY_OVERLAYS[package]:
                    continue
                local_path = vendor_root / relative
                remote = upstream_file(upstream_repo, revision, f"{source_prefix}/{relative}") if relative in upstream_names else None
                local = normalized(local_path.read_bytes()) if local_path.exists() else None
                if remote is None or local is None or normalized(remote) != local:
                    mismatches.append(relative)
            row["upstream_comparison"] = "matched_with_declared_overlays" if not mismatches else "mismatch"
            row["mismatches"] = mismatches
            row["upstream_file_count"] = len(upstream_names)
            row["vendored_file_count"] = len(local_names)
        result[package] = row
    return result


def lockfile_audit(repo: Path, revision: str) -> dict:
    result = {}
    lockfiles = list(LOCKFILES)
    lockfiles.extend(
        str(path.relative_to(repo)).replace("\\", "/")
        for path in sorted((repo / "apps/hermes-native/vendor").glob("*/Cargo.lock"))
    )
    pattern = re.compile(r'^source\s*=\s*"git\+https://github\.com/robertheadley/doofusdock(?:\.git)?[^"]*#([0-9a-f]{40})"', re.M)
    for relative in lockfiles:
        path = repo / relative
        refs = sorted(set(pattern.findall(path.read_text(encoding="utf-8")))) if path.exists() else []
        result[relative] = {"source_revisions": refs, "has_git_source": bool(refs), "matches_pin": not refs or refs == [revision]}
    return result


def merge_file(current: bytes, base: bytes, target: bytes, label: str) -> bytes:
    with tempfile.TemporaryDirectory(prefix="doofusdock-merge-") as directory:
        paths = [Path(directory) / name for name in ("current", "base", "target")]
        for path, data in zip(paths, (normalized(current), normalized(base), normalized(target))):
            path.write_bytes(data)
        result = subprocess.run(
            ["git", "merge-file", "--stdout", str(paths[0]), str(paths[1]), str(paths[2])],
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
        )
        if result.returncode != 0:
            detail = result.stderr.decode("utf-8", errors="replace").strip()
            raise ValueError(f"three-way vendor merge failed for {label}: {detail or 'conflict'}")
        return result.stdout


def _manifest_assignment(document: str, table: str, key: str) -> str:
    lines = document.splitlines()
    table_header = f"[{table}]"
    start = next((index for index, line in enumerate(lines) if line.strip() == table_header), None)
    if start is None:
        return ""
    end = next(
        (index for index in range(start + 1, len(lines)) if re.match(r"^\s*\[\[?[^]]+\]\]?\s*$", lines[index])),
        len(lines),
    )
    assignment = re.compile(rf"^\s*{re.escape(key)}\s*=")
    matches = [lines[index] for index in range(start + 1, end) if assignment.match(lines[index])]
    if len(matches) > 1:
        raise ValueError(f"Cargo manifest has duplicate {table}.{key} assignments")
    if not matches:
        return ""
    if matches[0].rstrip().endswith("{"):
        raise ValueError(f"multiline Cargo manifest assignment is not supported for {table}.{key}")
    return matches[0]


def _toml_value(value: object) -> str:
    if isinstance(value, str):
        return json.dumps(value, ensure_ascii=False)
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, int):
        return str(value)
    if isinstance(value, float):
        if not value.is_integer():
            return repr(value)
        return str(int(value))
    if isinstance(value, list):
        return "[" + ", ".join(_toml_value(item) for item in value) + "]"
    if isinstance(value, dict):
        entries = []
        for key, item in value.items():
            name = key if re.fullmatch(r"[A-Za-z0-9_-]+", key) else json.dumps(key, ensure_ascii=False)
            entries.append(f"{name} = {_toml_value(item)}")
        return "{ " + ", ".join(entries) + " }"
    raise ValueError(f"unsupported TOML value type: {type(value).__name__}")


def _resolved_workspace_dependency(
    key: str,
    target_value: object,
    workspace_dependencies: dict,
    label: str,
) -> str:
    if not isinstance(target_value, dict) or target_value.get("workspace") is not True:
        raise ValueError(f"invalid workspace dependency declaration for {key} in {label}")
    workspace_value = workspace_dependencies.get(key)
    if isinstance(workspace_value, str):
        resolved: dict = {"version": workspace_value}
    elif isinstance(workspace_value, dict):
        resolved = dict(workspace_value)
    else:
        raise ValueError(f"missing workspace.dependencies.{key} in upstream root manifest for {label}")

    for override, value in target_value.items():
        if override == "workspace":
            continue
        if override == "features" and isinstance(value, list) and isinstance(resolved.get(override), list):
            resolved[override] = list(dict.fromkeys([*resolved[override], *value]))
        else:
            resolved[override] = value

    path = resolved.get("path")
    if path is not None:
        crate = Path(path).name
        if crate not in PACKAGES:
            raise ValueError(f"unmapped workspace path dependency {path!r} in {label}")
        resolved["path"] = f"../{crate}"
    return f"{key} = {_toml_value(resolved)}"


def _set_manifest_assignment(document: str, table: str, key: str, assignment: str | None) -> str:
    lines = document.splitlines()
    table_header = f"[{table}]"
    start = next((index for index, line in enumerate(lines) if line.strip() == table_header), None)
    table_pattern = re.compile(rf"^\s*{re.escape(key)}\s*=")
    if start is None:
        if assignment is None:
            return document
        if lines and lines[-1].strip():
            lines.append("")
        lines.extend((table_header, assignment))
        return "\n".join(lines) + "\n"

    end = next(
        (index for index in range(start + 1, len(lines)) if re.match(r"^\s*\[\[?[^]]+\]\]?\s*$", lines[index])),
        len(lines),
    )
    matches = [index for index in range(start + 1, end) if table_pattern.match(lines[index])]
    if len(matches) > 1:
        raise ValueError(f"Cargo manifest has duplicate {table}.{key} assignments")
    if matches:
        if assignment is None:
            del lines[matches[0]]
        else:
            lines[matches[0]] = assignment
    elif assignment is not None:
        lines.insert(end, assignment)
    return "\n".join(lines) + "\n"


def merge_vendor_manifest(
    current: bytes,
    base: bytes,
    target: bytes,
    label: str,
    workspace_manifest: bytes | None = None,
) -> bytes:
    """Merge upstream Cargo table edits into a standalone Hermes vendor manifest.

    Vendored Cargo.toml files resolve workspace references to concrete versions,
    local paths and an empty workspace, so line-based merges collide when the
    upstream adds another key to an already-resolved table. Merge changed TOML
    table entries independently and fail closed when both sides changed a key.
    """
    current_text = normalized(current).decode("utf-8")
    base_text = normalized(base).decode("utf-8")
    target_text = normalized(target).decode("utf-8")
    current_data = tomllib.loads(current_text)
    base_data = tomllib.loads(base_text)
    target_data = tomllib.loads(target_text)
    workspace_dependencies = {}
    if workspace_manifest is not None:
        workspace_data = tomllib.loads(normalized(workspace_manifest).decode("utf-8"))
        workspace_dependencies = workspace_data.get("workspace", {}).get("dependencies", {})
    merged = current_text
    missing = object()

    for table in sorted(set(base_data) | set(target_data)):
        base_values = base_data.get(table, {})
        target_values = target_data.get(table, {})
        current_values = current_data.get(table, {})
        if not isinstance(base_values, dict) or not isinstance(target_values, dict) or not isinstance(current_values, dict):
            if base_values != target_values:
                raise ValueError(f"cannot safely merge non-table Cargo manifest value {table} in {label}")
            continue
        for key in sorted(set(base_values) | set(target_values)):
            before = base_values.get(key, missing)
            after = target_values.get(key, missing)
            if before == after:
                continue
            local = current_values.get(key, missing)
            if local != before and local != after:
                raise ValueError(f"Cargo manifest conflict for {table}.{key} in {label}")
            if after is missing:
                assignment = None
            elif (
                table in {"dependencies", "dev-dependencies", "build-dependencies"}
                and isinstance(after, dict)
                and after.get("workspace") is True
            ):
                assignment = _resolved_workspace_dependency(key, after, workspace_dependencies, label)
            else:
                assignment = _manifest_assignment(target_text, table, key)
                if not assignment:
                    raise ValueError(f"cannot find single-line upstream assignment for {table}.{key} in {label}")
            merged = _set_manifest_assignment(merged, table, key, assignment)
            current_data = tomllib.loads(merged)
            current_values = current_data.get(table, {})

    tomllib.loads(merged)
    return merged.encode("utf-8")


def atomic_write(path: Path, data: bytes) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_name(path.name + ".doofusdock-sync.tmp")
    with temporary.open("wb") as stream:
        stream.write(data)
        stream.flush()
        os.fsync(stream.fileno())
    temporary.replace(path)


def prepare_update(repo: Path, upstream_repo: Path, target_revision: str) -> dict:
    manifests = {name: (repo / name).read_text(encoding="utf-8") for name in MANIFESTS}
    pins = {name: source_revision(text, name) for name, text in manifests.items()}
    if len(set(pins.values())) != 1:
        raise ValueError(f"cannot prepare update while manifest pins disagree: {pins}")
    base_revision = next(iter(pins.values()))
    if base_revision == target_revision:
        return {"base_revision": base_revision, "target_revision": target_revision, "changed_files": [], "result": "already_current"}
    git(upstream_repo, "cat-file", "-e", f"{base_revision}^{{commit}}")
    git(upstream_repo, "cat-file", "-e", f"{target_revision}^{{commit}}")

    writes: dict[Path, bytes | None] = {}
    changed = []
    for package, source_prefix in PACKAGES.items():
        vendor_root = repo / "apps" / "hermes-native" / "vendor" / package
        metadata = vendor_root / "Cargo.toml"
        metadata_text = metadata.read_text(encoding="utf-8")
        metadata_match = re.search(r'^source_revision\s*=\s*"([0-9a-f]{40})"', metadata_text, re.M)
        if not metadata_match or metadata_match.group(1) != base_revision:
            raise ValueError(f"vendor metadata for {package} does not match consumed revision {base_revision}")

        manifest_rel = f"{source_prefix}/Cargo.toml"
        old_manifest = upstream_file(upstream_repo, base_revision, manifest_rel)
        new_manifest = upstream_file(upstream_repo, target_revision, manifest_rel)
        workspace_manifest = upstream_file(upstream_repo, target_revision, "Cargo.toml")
        if old_manifest is None or new_manifest is None:
            raise ValueError(f"upstream package manifest missing for {package}")
        if workspace_manifest is None:
            raise ValueError("upstream root Cargo.toml missing")
        local_manifest = metadata.read_bytes()
        merged_manifest = (
            merge_vendor_manifest(
                local_manifest,
                old_manifest,
                new_manifest,
                f"{package}/Cargo.toml",
                workspace_manifest,
            )
            if normalized(local_manifest) != normalized(old_manifest)
            and normalized(old_manifest) != normalized(new_manifest)
            else normalized(new_manifest)
            if normalized(local_manifest) == normalized(old_manifest)
            else normalized(local_manifest)
        )
        manifest_text = merged_manifest.decode("utf-8")
        manifest_text, revision_count = re.subn(
            r'(?m)^(source_revision\s*=\s*")[0-9a-f]{40}("\s*)$',
            rf'\g<1>{target_revision}\2',
            manifest_text,
        )
        if revision_count != 1:
            raise ValueError(f"expected one source_revision in {metadata}; found {revision_count}")
        writes[metadata] = manifest_text.encode("utf-8")

        source_names = {}
        for revision in (base_revision, target_revision):
            names = git(upstream_repo, "ls-tree", "-r", "--name-only", revision, "--", source_prefix).splitlines()
            source_names[revision] = {
                name[len(source_prefix) + 1 :]
                for name in names
                if name.startswith(source_prefix + "/") and Path(name).name not in IGNORED_VENDOR_FILES
            }
        base_names, target_names = source_names[base_revision], source_names[target_revision]
        local_names = {
            path.relative_to(vendor_root).as_posix()
            for path in vendor_root.rglob("*")
            if path.is_file() and path.name not in IGNORED_VENDOR_FILES and "target" not in path.parts
        }
        local_only_overlays = set(OVERLAYS[package])
        for relative in sorted((base_names | target_names | local_names) - local_only_overlays):
            local_path = vendor_root / relative
            current = normalized(local_path.read_bytes()) if local_path.exists() else None
            base = upstream_file(upstream_repo, base_revision, f"{source_prefix}/{relative}") if relative in base_names else None
            target = upstream_file(upstream_repo, target_revision, f"{source_prefix}/{relative}") if relative in target_names else None
            if base is not None and current is None:
                raise ValueError(f"vendored file is missing before update: {package}/{relative}")
            if base is None and current is not None:
                raise ValueError(f"untracked local vendor file is not a declared overlay: {package}/{relative}")
            if target is None:
                if current == base:
                    writes[local_path] = None
                    changed.append(local_path)
                    continue
                raise ValueError(f"upstream removed locally modified vendor file: {package}/{relative}")
            if relative in THREE_WAY_OVERLAYS[package] and base is not None and current != base and target != base:
                merged = merge_file(current, base, target, f"{package}/{relative}")
            elif current == base:
                merged = normalized(target)
            elif current == target:
                merged = current
            elif relative in THREE_WAY_OVERLAYS[package] and base is not None:
                merged = merge_file(current, base, target, f"{package}/{relative}")
            else:
                raise ValueError(f"unclassified local vendor change; refusing overwrite: {package}/{relative}")
            if current != merged:
                writes[local_path] = merged
                changed.append(local_path)

        notes_path = vendor_root / "VENDOR_NOTES.md"
        if notes_path.exists():
            notes = notes_path.read_text(encoding="utf-8")
            notes, count = re.subn(r"(?m)^(Source revision:\s*)[0-9a-f]{40}", rf"\g<1>{target_revision}", notes)
            if count != 1:
                raise ValueError(f"expected one Source revision in {notes_path}; found {count}")
            writes[notes_path] = notes.encode("utf-8")

    pin_pattern = re.compile(r'(\brev\s*=\s*")[0-9a-f]{40}("\s*[,}])')
    for relative, text in manifests.items():
        updated, count = pin_pattern.subn(rf"\g<1>{target_revision}\2", text)
        if count < 1:
            raise ValueError(f"no DoofusDock revision pin found in {relative}")
        path = repo / relative
        if updated != text:
            writes[path] = updated.encode("utf-8")
            changed.append(path)

    # Validate every prepared write before replacing any destination.
    for path, data in writes.items():
        if data is None:
            continue
        if not data:
            raise ValueError(f"refusing empty prepared vendor output: {path}")
    backups = {path: path.read_bytes() if path.exists() else None for path in writes}
    applied = []
    try:
        for path, data in writes.items():
            if data is None:
                path.unlink()
            else:
                atomic_write(path, data)
            applied.append(path)
    except Exception:
        for path in reversed(applied):
            prior = backups[path]
            if prior is None:
                path.unlink(missing_ok=True)
            else:
                atomic_write(path, prior)
        raise
    return {
        "base_revision": base_revision,
        "target_revision": target_revision,
        "changed_files": sorted(str(path.relative_to(repo)) for path in set(changed)),
        "result": "prepared",
    }


def capability_status(repo: Path, upstream_repo: Path | None, revision: str) -> list[dict]:
    source = repo / "apps" / "hermes-native" / "docs" / "integration" / "doofusdock-capabilities.json"
    capabilities = json.loads(source.read_text(encoding="utf-8"))
    for item in capabilities:
        item["upstream_available"] = None
        if upstream_repo is not None:
            item["upstream_available"] = all(
                upstream_file(upstream_repo, revision, path) is not None for path in item["upstream_sources"]
            )
        evidence = item.get("hermes_evidence", [])
        item["hermes_evidence_exists"] = all((repo / path.split("#", 1)[0]).exists() for path in evidence)
    return capabilities


def compare_revisions(upstream_repo: Path, consumed: str, available: str) -> dict:
    result = subprocess.run(
        ["git", "-C", str(upstream_repo), "diff", "--name-status", f"{consumed}...{available}"],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
    )
    if result.returncode != 0:
        raise ValueError(f"cannot compare consumed and available DoofusDock revisions: {result.stderr.decode('utf-8', errors='replace').strip()}")
    paths = []
    public_declarations = []
    categories = {
        "public_interfaces": [],
        "ucm_catalogs_and_capabilities": [],
        "urne_and_debug_bridge": [],
        "persistence_and_migrations": [],
        "themes_and_rendering": [],
        "other": [],
    }
    for line in result.stdout.decode("utf-8").splitlines():
        fields = line.split("\t")
        status = fields[0]
        path = fields[-1]
        paths.append({"status": status, "path": path})
        lowered = path.lower()
        if lowered.startswith("crates/") and "/src/" in lowered and lowered.endswith(".rs"):
            key = "public_interfaces"
            diff = subprocess.run(
                ["git", "-C", str(upstream_repo), "diff", "--no-ext-diff", "--unified=0", f"{consumed}...{available}", "--", path],
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
            )
            if diff.returncode != 0:
                raise ValueError(f"cannot inspect public declarations in {path}: {diff.stderr.decode('utf-8', errors='replace').strip()}")
            for diff_line in diff.stdout.decode("utf-8").splitlines():
                match = re.match(r"^([+-])\s*(pub(?:\([^)]*\))?\s+(?:(?:async|unsafe|const)\s+)*(?:fn|struct|enum|trait|type|const|static|mod|use)\b.*)$", diff_line)
                if match:
                    public_declarations.append({"change": "added" if match.group(1) == "+" else "removed", "path": path, "declaration": match.group(2).strip()})
        elif any(token in lowered for token in ("ucm", "catalog", "capability")):
            key = "ucm_catalogs_and_capabilities"
        elif "urne" in lowered or "debug_bridge" in lowered:
            key = "urne_and_debug_bridge"
        elif any(token in lowered for token in ("migration", "persistence", "schema")):
            key = "persistence_and_migrations"
        elif any(token in lowered for token in ("theme", "render", "animation", "surface")):
            key = "themes_and_rendering"
        else:
            key = "other"
        categories[key].append(path)
    return {"changed_paths": paths, "public_declarations": public_declarations, "review_categories": categories}


def audit(repo: Path, upstream_repo: Path | None, upstream_ref: str) -> dict:
    pins = {name: source_revision((repo / name).read_text(encoding="utf-8"), name) for name in MANIFESTS}
    unique_pins = sorted(set(pins.values()))
    if len(unique_pins) != 1:
        raise ValueError(f"DoofusDock pins disagree across manifests: {pins}")
    pinned = unique_pins[0]
    head = git(upstream_repo, "rev-parse", f"{upstream_ref}^{{commit}}") if upstream_repo else None
    source_changes = compare_revisions(upstream_repo, pinned, head) if upstream_repo and head != pinned else {"changed_paths": [], "public_declarations": [], "review_categories": {key: [] for key in ("public_interfaces", "ucm_catalogs_and_capabilities", "urne_and_debug_bridge", "persistence_and_migrations", "themes_and_rendering", "other")}}
    return {
        "schema_version": 1,
        "upstream": {"repository": UPSTREAM_URL, "available_revision": head},
        "consumed_revision": pinned,
        "update_available": head is not None and head != pinned,
        "manifest_pins": pins,
        "lockfiles": lockfile_audit(repo, pinned),
        "source_changes": source_changes,
        "vendor": vendor_audit(repo, pinned, upstream_repo),
        "capabilities": capability_status(repo, upstream_repo, pinned),
    }


def check_remote_pin(repo: Path, remote: str = UPSTREAM_URL, remote_ref: str = "refs/heads/main") -> dict:
    pins = {name: source_revision((repo / name).read_text(encoding="utf-8"), name) for name in MANIFESTS}
    unique_pins = sorted(set(pins.values()))
    if len(unique_pins) != 1:
        raise ValueError(f"DoofusDock pins disagree across manifests: {pins}")
    result = subprocess.run(
        ["git", "ls-remote", "--exit-code", remote, remote_ref],
        check=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    )
    matches = [line.split()[0] for line in result.stdout.splitlines() if len(line.split()) == 2 and line.split()[1] == remote_ref]
    if len(matches) != 1 or not re.fullmatch(r"[0-9a-f]{40}", matches[0]):
        raise ValueError(f"expected one 40-character revision for {remote_ref}; found {matches}")
    consumed = unique_pins[0]
    available = matches[0]
    locks = lockfile_audit(repo, consumed)
    vendor = vendor_audit(repo, consumed, None)
    return {
        "schema_version": 1,
        "check": "remote_pin_only",
        "upstream": {"repository": remote, "ref": remote_ref, "available_revision": available},
        "consumed_revision": consumed,
        "update_available": available != consumed,
        "manifest_pins": pins,
        "lockfiles": locks,
        "vendor_metadata": {
            name: {"source_revision": row["source_revision"], "matches_pin": row["matches_pin"]}
            for name, row in vendor.items()
        },
        "full_source_audit_required": available != consumed or any(not row["matches_pin"] for row in vendor.values()) or any(not row["matches_pin"] for row in locks.values()),
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", type=Path, default=ROOT)
    parser.add_argument("--upstream-repo", type=Path, help="Fetched DoofusDock checkout; it is read-only.")
    parser.add_argument("--upstream-ref", default="origin/main")
    parser.add_argument("--output", type=Path, help="Write deterministic JSON status atomically.")
    parser.add_argument("--fail-on-update", action="store_true")
    parser.add_argument("--check-remote", action="store_true", help="Compare pinned manifests with a remote ref without cloning or mutating sources.")
    parser.add_argument("--remote-url", default=UPSTREAM_URL, help="Remote repository used by --check-remote.")
    parser.add_argument("--remote-ref", default="refs/heads/main", help="Exact remote ref used by --check-remote.")
    parser.add_argument("--prepare-update", action="store_true", help="Three-way refresh pinned/vendor sources in this isolated checkout.")
    args = parser.parse_args()
    try:
        if args.check_remote:
            if args.upstream_repo is not None or args.prepare_update or args.fail_on_update:
                raise ValueError("--check-remote cannot be combined with --upstream-repo, --prepare-update, or --fail-on-update")
            report = check_remote_pin(args.repo.resolve(), args.remote_url, args.remote_ref)
            encoded = json.dumps(report, indent=2, sort_keys=True) + "\n"
            if args.output:
                destination = args.output if args.output.is_absolute() else args.repo / args.output
                destination.parent.mkdir(parents=True, exist_ok=True)
                temporary = destination.with_suffix(destination.suffix + ".tmp")
                temporary.write_text(encoded, encoding="utf-8", newline="\n")
                temporary.replace(destination)
            print(encoded, end="")
            return 2 if report["full_source_audit_required"] else 0
        if args.prepare_update:
            if args.upstream_repo is None:
                raise ValueError("--prepare-update requires --upstream-repo")
            upstream_repo = args.upstream_repo.resolve()
            target = git(upstream_repo, "rev-parse", f"{args.upstream_ref}^{{commit}}")
            prepared = prepare_update(args.repo.resolve(), upstream_repo, target)
            print(json.dumps(prepared, indent=2, sort_keys=True))
            # Cargo.lock files intentionally still reference the previous pin
            # at this point. The integration workflow refreshes them in its
            # next, separate phase, so auditing them here would reject the
            # expected intermediate candidate state before that phase runs.
            return 0
        report = audit(args.repo.resolve(), args.upstream_repo.resolve() if args.upstream_repo else None, args.upstream_ref)
        encoded = json.dumps(report, indent=2, sort_keys=True) + "\n"
        if args.output:
            destination = args.output if args.output.is_absolute() else args.repo / args.output
            destination.parent.mkdir(parents=True, exist_ok=True)
            temporary = destination.with_suffix(destination.suffix + ".tmp")
            temporary.write_text(encoded, encoding="utf-8", newline="\n")
            temporary.replace(destination)
        print(encoded, end="")
        mismatch = any(row["mismatches"] for row in report["vendor"].values())
        stale_vendor = any(not row["matches_pin"] for row in report["vendor"].values())
        stale_lock = any(not row["matches_pin"] for row in report["lockfiles"].values())
        return 2 if mismatch or stale_vendor or stale_lock or (args.fail_on_update and report["update_available"]) else 0
    except (OSError, ValueError, subprocess.CalledProcessError, json.JSONDecodeError) as error:
        print(f"doofusdock_sync: audit failed: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
