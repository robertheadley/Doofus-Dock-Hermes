from __future__ import annotations

import importlib.util
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).with_name("doofusdock_sync.py")
SPEC = importlib.util.spec_from_file_location("doofusdock_sync", SCRIPT)
assert SPEC and SPEC.loader
sync = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(sync)


def run_git(repo: Path, *args: str) -> str:
    return subprocess.check_output(["git", "-C", str(repo), *args], text=True).strip()


class DoofusDockSyncAuditTests(unittest.TestCase):
    def setUp(self) -> None:
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)
        self.hermes = self.root / "hermes"
        self.upstream = self.root / "upstream"
        self.hermes.mkdir()
        self.upstream.mkdir()
        run_git(self.upstream, "init", "-b", "main")
        run_git(self.upstream, "config", "user.email", "sync-test@example.invalid")
        run_git(self.upstream, "config", "user.name", "Sync Test")
        (self.upstream / "Cargo.toml").write_text(
            '[workspace.dependencies]\ndoofusdock-core = { path = "crates/doofusdock-core", version = "0.2.0" }\n',
            encoding="utf-8",
        )
        for package, source_prefix in sync.PACKAGES.items():
            package_root = self.upstream / source_prefix
            source = package_root / "src" / "lib.rs"
            source.parent.mkdir(parents=True, exist_ok=True)
            source.write_text("// source\n\npub fn value() -> u8 { 1 }\n\npub fn stable() {}\n", encoding="utf-8")
            if package == "doofusdock-core":
                (source.parent / "a2ui.rs").write_text("// A2UI source\npub fn export_catalog() {}\n", encoding="utf-8")
            (package_root / "Cargo.toml").write_text(
                f'[package]\nname = "{package}"\nversion = "0.2.0"\n', encoding="utf-8"
            )
        run_git(self.upstream, "add", ".")
        run_git(self.upstream, "commit", "-m", "fixture")
        self.revision = run_git(self.upstream, "rev-parse", "HEAD")
        for relative in sync.MANIFESTS:
            path = self.hermes / relative
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(f'doofusdock-core = {{ git = "{sync.UPSTREAM_URL}", rev = "{self.revision}" }}\n', encoding="utf-8")
        for relative in sync.LOCKFILES:
            lock = self.hermes / relative
            lock.parent.mkdir(parents=True, exist_ok=True)
            lock.write_text(
                f'source = "git+https://github.com/robertheadley/doofusdock?rev={self.revision}#{self.revision}"\n',
                encoding="utf-8",
            )
        for package, source_prefix in sync.PACKAGES.items():
            vendor = self.hermes / "apps/hermes-native/vendor" / package
            source_relative = Path("src/lib.rs")
            file = vendor / source_relative
            file.parent.mkdir(parents=True, exist_ok=True)
            source = (self.upstream / source_prefix / "src/lib.rs").read_bytes()
            file.write_bytes(source)
            if package == "doofusdock-core":
                a2ui = vendor / "src/a2ui.rs"
                a2ui.write_bytes((self.upstream / source_prefix / "src/a2ui.rs").read_bytes())
            upstream_manifest = (self.upstream / source_prefix / "Cargo.toml").read_text(encoding="utf-8")
            (vendor / "Cargo.toml").write_text(
                upstream_manifest + f'\n[package.metadata.doofusdock-vendor]\nsource_revision = "{self.revision}"\n',
                encoding="utf-8",
            )
        capabilities_path = self.hermes / "apps/hermes-native/docs/integration/doofusdock-capabilities.json"
        capabilities_path.parent.mkdir(parents=True, exist_ok=True)
        capabilities_path.write_text("[]\n", encoding="utf-8")

    def tearDown(self) -> None:
        self.temp.cleanup()

    def test_audit_reports_one_consistent_pin_and_matching_vendor(self) -> None:
        report = sync.audit(self.hermes, self.upstream, "HEAD")
        self.assertEqual(report["consumed_revision"], self.revision)
        self.assertFalse(report["update_available"])
        self.assertTrue(all(row["matches_pin"] for row in report["vendor"].values()))
        self.assertTrue(all(not row["mismatches"] for row in report["vendor"].values()))

    def test_remote_pin_check_reports_current_main_without_mutating_checkout(self) -> None:
        before = {relative: (self.hermes / relative).read_bytes() for relative in sync.MANIFESTS + sync.LOCKFILES}
        report = sync.check_remote_pin(self.hermes, str(self.upstream), "refs/heads/main")
        self.assertEqual(report["check"], "remote_pin_only")
        self.assertEqual(report["consumed_revision"], self.revision)
        self.assertEqual(report["upstream"]["available_revision"], self.revision)
        self.assertFalse(report["full_source_audit_required"])
        self.assertEqual(before, {relative: (self.hermes / relative).read_bytes() for relative in before})

    def test_remote_pin_check_detects_advance_for_startup_refresh(self) -> None:
        source = self.upstream / "crates/doofusdock-core/src/new.rs"
        source.write_text("pub fn new_api() {}\n", encoding="utf-8")
        run_git(self.upstream, "add", ".")
        run_git(self.upstream, "commit", "-m", "advance")
        report = sync.check_remote_pin(self.hermes, str(self.upstream), "refs/heads/main")
        self.assertTrue(report["update_available"])
        self.assertTrue(report["full_source_audit_required"])
        self.assertEqual(report["consumed_revision"], self.revision)

    def test_audit_fails_closed_when_manifests_disagree(self) -> None:
        path = self.hermes / "apps/hermes-native/Cargo.toml"
        path.write_text('doofusdock-core = { git = "x", rev = "' + "0" * 40 + '" }\n', encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "pins disagree"):
            sync.audit(self.hermes, self.upstream, "HEAD")

    def test_excluded_rev1_snapshot_does_not_block_active_workspace_audit(self) -> None:
        historical = self.hermes / "apps/hermes-native-rev1/Cargo.toml"
        historical.parent.mkdir(parents=True, exist_ok=True)
        historical.write_text('doofusdock-core = { git = "x", rev = "' + "0" * 40 + '" }\n', encoding="utf-8")
        report = sync.audit(self.hermes, self.upstream, "HEAD")
        self.assertEqual(report["consumed_revision"], self.revision)
        self.assertNotIn("apps/hermes-native-rev1/Cargo.toml", report["manifest_pins"])

    def test_lockfile_revision_must_match_manifest_pin(self) -> None:
        lock = self.hermes / "Cargo.lock"
        lock.write_text('source = "git+https://github.com/robertheadley/doofusdock?rev=' + "0" * 40 + "#" + "0" * 40 + '"\n', encoding="utf-8")
        report = sync.audit(self.hermes, self.upstream, "HEAD")
        self.assertFalse(report["lockfiles"]["Cargo.lock"]["matches_pin"])

    def test_local_overlay_is_preserved_and_not_classified_as_drift(self) -> None:
        overlay = self.hermes / "apps/hermes-native/vendor/doofusdock-core/tests/group_minimize_contract.rs"
        overlay.parent.mkdir(parents=True, exist_ok=True)
        overlay.write_text("// Hermes contract\n", encoding="utf-8")
        row = sync.vendor_audit(self.hermes, self.revision, self.upstream)["doofusdock-core"]
        self.assertEqual(row["upstream_comparison"], "matched_with_declared_overlays")
        self.assertNotIn("tests/group_minimize_contract.rs", row["mismatches"])

    def test_core_a2ui_capability_extension_is_a_three_way_overlay(self) -> None:
        relative = "src/a2ui.rs"
        self.assertIn(relative, sync.THREE_WAY_OVERLAYS["doofusdock-core"])
        self.assertNotIn(relative, sync.OVERLAYS["doofusdock-core"])

        local = self.hermes / "apps/hermes-native/vendor/doofusdock-core" / relative
        local.write_text(
            local.read_text(encoding="utf-8") + "pub fn export_with_host_capabilities() {}\n",
            encoding="utf-8",
        )
        row = sync.vendor_audit(self.hermes, self.revision, self.upstream)["doofusdock-core"]
        self.assertEqual(row["upstream_comparison"], "matched_with_declared_overlays")
        self.assertNotIn(relative, row["mismatches"])

        upstream = self.upstream / "crates/doofusdock-core" / relative
        upstream.write_text(
            "// Updated upstream A2UI source\n" + upstream.read_text(encoding="utf-8"),
            encoding="utf-8",
        )
        run_git(self.upstream, "add", ".")
        run_git(self.upstream, "commit", "-m", "upstream A2UI maintenance")
        target = run_git(self.upstream, "rev-parse", "HEAD")

        result = sync.prepare_update(self.hermes, self.upstream, target)

        self.assertEqual(result["result"], "prepared")
        updated = local.read_text(encoding="utf-8")
        self.assertIn("// Updated upstream A2UI source", updated)
        self.assertIn("pub fn export_with_host_capabilities() {}", updated)

    def test_new_upstream_revision_is_visible_without_mutation(self) -> None:
        source = self.upstream / "crates/doofusdock-core/src/new.rs"
        source.write_text("pub fn new_api() {}\n", encoding="utf-8")
        run_git(self.upstream, "add", ".")
        run_git(self.upstream, "commit", "-m", "advance")
        report = sync.audit(self.hermes, self.upstream, "HEAD")
        self.assertTrue(report["update_available"])
        self.assertEqual(report["consumed_revision"], self.revision)
        changed = [row["path"] for row in report["source_changes"]["changed_paths"]]
        self.assertIn("crates/doofusdock-core/src/new.rs", changed)
        declarations = report["source_changes"]["public_declarations"]
        self.assertIn({"change": "added", "path": "crates/doofusdock-core/src/new.rs", "declaration": "pub fn new_api() {}"}, declarations)

    def test_prepare_update_merges_known_hermes_overlay_and_updates_pins(self) -> None:
        presentation = self.hermes / "apps/hermes-native/vendor/doofusdock-presentation/src/lib.rs"
        presentation.write_text(presentation.read_text(encoding="utf-8") + "pub fn hermes_extension() {}\n", encoding="utf-8")
        (self.upstream / "crates/doofusdock-core/src/lib.rs").write_text(
            "// source\n\npub fn value() -> u8 { 2 }\n\npub fn stable() {}\n", encoding="utf-8"
        )
        (self.upstream / "crates/doofusdock-presentation/src/lib.rs").write_text(
            "// source\n\npub fn value() -> u8 { 2 }\n\npub fn stable() {}\n", encoding="utf-8"
        )
        run_git(self.upstream, "add", ".")
        run_git(self.upstream, "commit", "-m", "compatible update")
        target = run_git(self.upstream, "rev-parse", "HEAD")

        result = sync.prepare_update(self.hermes, self.upstream, target)

        self.assertEqual(result["result"], "prepared")
        self.assertEqual(sync.source_revision((self.hermes / "Cargo.toml").read_text(encoding="utf-8"), "root"), target)
        updated = presentation.read_text(encoding="utf-8")
        self.assertIn("pub fn value() -> u8 { 2 }", updated)
        self.assertIn("pub fn hermes_extension() {}", updated)
        self.assertIn(f'source_revision = "{target}"', (self.hermes / "apps/hermes-native/vendor/doofusdock-core/Cargo.toml").read_text(encoding="utf-8"))

    def test_vendor_manifest_merge_keeps_resolved_dependencies_and_adds_upstream_feature(self) -> None:
        base = b'''[package]
name = "doofusdock-core"
version.workspace = true
edition.workspace = true

[dependencies]
serde.workspace = true
'''
        current = b'''[package]
name = "doofusdock-core"
version = "0.2.0"
edition = "2024"

[dependencies]
serde = { version = "1", features = ["derive"] }

[package.metadata.doofusdock-vendor]
source_revision = "1111111111111111111111111111111111111111"

[workspace]
'''
        target = b'''[package]
name = "doofusdock-core"
version.workspace = true
edition.workspace = true

[features]
default = []
markdown-rushdown = ["dep:rushdown"]

[dependencies]
serde.workspace = true
rushdown = { version = "=0.19.0", optional = true }
'''

        merged = sync.merge_vendor_manifest(current, base, target, "doofusdock-core/Cargo.toml").decode("utf-8")

        self.assertIn('version = "0.2.0"', merged)
        self.assertIn('serde = { version = "1", features = ["derive"] }', merged)
        self.assertIn('markdown-rushdown = ["dep:rushdown"]', merged)
        self.assertIn('rushdown = { version = "=0.19.0", optional = true }', merged)
        self.assertIn('source_revision = "1111111111111111111111111111111111111111"', merged)
        self.assertIn("[workspace]", merged)

    def test_vendor_manifest_merge_resolves_new_workspace_dependencies(self) -> None:
        base = b'''[package]
name = "doofusdock-presentation"

[dependencies]
serde.workspace = true
'''
        current = b'''[package]
name = "doofusdock-presentation"

[dependencies]
serde = { version = "1", features = ["derive"] }

[workspace]
'''
        target = b'''[package]
name = "doofusdock-presentation"

[dependencies]
serde.workspace = true
taffy.workspace = true
egui-wgpu = { workspace = true, optional = true }
'''
        workspace = b'''[workspace.dependencies]
taffy = { version = "0.16.1", default-features = false, features = ["std", "grid"] }
egui-wgpu = { version = "0.37", default-features = false }
'''

        merged = sync.merge_vendor_manifest(
            current,
            base,
            target,
            "doofusdock-presentation/Cargo.toml",
            workspace,
        ).decode("utf-8")

        self.assertIn(
            'taffy = { version = "0.16.1", default-features = false, features = ["std", "grid"] }',
            merged,
        )
        self.assertIn(
            'egui-wgpu = { version = "0.37", default-features = false, optional = true }',
            merged,
        )
        self.assertNotIn("workspace = true", merged)
        import tomllib

        parsed = tomllib.loads(merged)
        self.assertEqual(parsed["dependencies"]["taffy"]["features"], ["std", "grid"])
        self.assertTrue(parsed["dependencies"]["egui-wgpu"]["optional"])

    def test_vendor_manifest_merge_fails_closed_for_unresolved_workspace_dependency(self) -> None:
        base = b"[package]\nname = \"doofusdock-presentation\"\n"
        current = base + b"[workspace]\n"
        target = base + b"[dependencies]\nmissing.workspace = true\n"
        workspace = b"[workspace.dependencies]\n"

        with self.assertRaisesRegex(ValueError, "missing workspace.dependencies.missing"):
            sync.merge_vendor_manifest(
                current,
                base,
                target,
                "doofusdock-presentation/Cargo.toml",
                workspace,
            )

    def test_vendor_manifest_merge_rejects_same_key_divergence(self) -> None:
        base = b"[package]\nname = \"doofusdock-core\"\nversion = \"0.2.0\"\n"
        current = b"[package]\nname = \"doofusdock-core\"\nversion = \"0.2.1\"\n"
        target = b"[package]\nname = \"doofusdock-core\"\nversion = \"0.2.2\"\n"

        with self.assertRaisesRegex(ValueError, "Cargo manifest conflict for package.version"):
            sync.merge_vendor_manifest(current, base, target, "doofusdock-core/Cargo.toml")

    def test_prepare_update_cli_succeeds_before_following_lock_refresh_phase(self) -> None:
        source = self.upstream / "crates/doofusdock-core/src/new.rs"
        source.write_text("pub fn new_api() {}\n", encoding="utf-8")
        run_git(self.upstream, "add", ".")
        run_git(self.upstream, "commit", "-m", "advance")

        result = subprocess.run(
            [
                sys.executable,
                str(SCRIPT),
                "--repo",
                str(self.hermes),
                "--upstream-repo",
                str(self.upstream),
                "--upstream-ref",
                "HEAD",
                "--prepare-update",
            ],
            text=True,
            capture_output=True,
            check=False,
        )

        self.assertEqual(result.returncode, 0, result.stderr)
        prepared = json.loads(result.stdout)
        self.assertEqual(prepared["result"], "prepared")
        target = prepared["target_revision"]
        self.assertEqual(sync.source_revision((self.hermes / "Cargo.toml").read_text(encoding="utf-8"), "root"), target)
        lock_status = sync.lockfile_audit(self.hermes, target)
        self.assertFalse(lock_status["Cargo.lock"]["matches_pin"])

    def test_prepare_update_rejects_unclassified_changes_without_writing(self) -> None:
        local = self.hermes / "apps/hermes-native/vendor/doofusdock-core/src/lib.rs"
        local.write_text(local.read_text(encoding="utf-8") + "// unclassified local edit\n", encoding="utf-8")
        original = local.read_bytes()
        source = self.upstream / "crates/doofusdock-core/src/new.rs"
        source.write_text("pub const NEW: bool = true;\n", encoding="utf-8")
        run_git(self.upstream, "add", ".")
        run_git(self.upstream, "commit", "-m", "advance")
        target = run_git(self.upstream, "rev-parse", "HEAD")

        with self.assertRaisesRegex(ValueError, "unclassified local vendor change"):
            sync.prepare_update(self.hermes, self.upstream, target)

        self.assertEqual(local.read_bytes(), original)
        self.assertEqual(sync.source_revision((self.hermes / "Cargo.toml").read_text(encoding="utf-8"), "root"), self.revision)


if __name__ == "__main__":
    unittest.main()
