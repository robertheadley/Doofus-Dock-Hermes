# Downstream Integration Request Queue

Downstream development agents (such as Codex for `Doofus-Dock-Hermes`) and maintainers submit structured, deduplicated framework requests using [request-template.json](request-template.json) and append validated entries to [queue.json](queue.json).

## Scope Rules

- **`general_framework`**: Reusable docking, UCM/URNE, theming, A2UI runtime, packaging, rendering, or persistence capabilities belonging in DoofusDock.
- **`consumer_specific`**: Domain UI or app-local workflows belonging in the consumer repository (`Doofus-Dock-Hermes`, `DoofusImage`, etc.). Requests in this category stay outside core crates (`status: "rejected_consumer_specific"` if filed).

## Validation & Deduplication

Validate `queue.json` before submitting a PR or release gate:

```powershell
cargo run --locked -p doofus-explorer -- validate-requests docs/ecosystem/requests/queue.json
```

`doofus_ucm::deduplicate_request` automatically cross-checks incoming requests against existing `queue.json` entries, `FrameworkCapabilityManifest.capabilities`, and tracked backlog IDs.
