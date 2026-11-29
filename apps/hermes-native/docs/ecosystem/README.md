# DoofusDock Downstream Ecosystem Coordination

Machine-readable coordination contracts shared between **DoofusDock** (Antigravity) and downstream applications such as **Doofus-Dock-Hermes** (Codex) and **DoofusImage**.

## Generated & Versioned Artifacts

- [framework-capability-manifest.json](framework-capability-manifest.json) — Canonical capability manifest projected directly from `doofus-ucm` (`discover_doofusdock_capabilities()` + `default_functional_capability_library()`) and `export_doofusdock_a2ui_catalog()`. Never hand-edited or duplicated outside UCM.
- [consumers/doofus-dock-hermes.json](consumers/doofus-dock-hermes.json) — Downstream compatibility contract and isolated validation receipt for `Doofus-Dock-Hermes`.
- [consumers/doofusimage.json](consumers/doofusimage.json) — Downstream compatibility contract and isolated validation receipt for `DoofusImage`.
- [requests/queue.json](requests/queue.json) & [requests/request-template.json](requests/request-template.json) — Deduplicated upstream request queue.
- [release-compatibility-receipt.json](release-compatibility-receipt.json) — Most recently committed upstream framework release-gate receipt; inspect its embedded revision and timestamp before treating it as current. Hermes downstream validation for the consumed pin is tracked separately in [integration/doofusdock-status.json](../integration/doofusdock-status.json) and this consumer contract.

## Agent Workflow (Codex & Antigravity)

1. **Inspect current capabilities without scanning the entire repo:**
   ```powershell
   cargo run --locked -p doofus-explorer -- export-manifest --revision HEAD
   ```
2. **Compute deterministic capability & schema diff between two revisions:**
   ```powershell
   python tools/framework_ecosystem.py diff-revisions <from-rev> <to-rev>
   ```
3. **Validate a downstream checkout in an isolated temporary directory (original checkout & lockfile remain untouched):**
   ```powershell
   python tools/framework_ecosystem.py validate-consumer doofus-dock-hermes --checkout "d:\AI\AIProjects\Doofus Dock Doofus Hermes"
   python tools/framework_ecosystem.py validate-consumer doofusimage --checkout "d:\AI\AIProjects\DoofusImage"
   ```
4. **Validate request queue / consumer contract JSONs:**
   ```powershell
   cargo run --locked -p doofus-explorer -- validate-consumer-contract docs/ecosystem/consumers/doofus-dock-hermes.json
   cargo run --locked -p doofus-explorer -- validate-requests docs/ecosystem/requests/queue.json
   ```
5. **Run the release gate and seal the compatibility receipt:**
   ```powershell
   python tools/framework_ecosystem.py release-gate
   ```
