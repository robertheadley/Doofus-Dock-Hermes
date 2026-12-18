Source: https://github.com/robertheadley/doofusdock
Source revision: f9ddc49c9d0336cc26d10b35a917e8f82a32c7da
Local Hermes additions: `tests/group_minimize_contract.rs` and a three-way overlay in `src/a2ui.rs` that adds host-owned capabilities to the shared UCM A2UI catalog for permission-checked proposal rendering. The overlay is merged with upstream changes by `tools/doofusdock_sync.py`; do not replace it with a local-only overlay or overwrite it during refresh.
License: LICENSE (MIT).
Test-only theme fixtures are mirrored under apps/hermes-native/themes because the upstream core test modules use repository-root-relative include_str! paths; see that directory README for source provenance.
