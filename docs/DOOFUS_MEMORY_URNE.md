# Native project memory and URNE preview

Doofus Code can read the original plugin's project memory JSON files and
project a bounded, metadata-only subset to the existing DoofusDock URNE v2
envelope. There is no migration write, second memory store, or new graph
format. This is an explicit operator command, not automatic agent context.

```powershell
$root = (Get-Location).Path
@{
  schema_version = 1
  scope = @{ project = "<legacy project ID>"; repository = "<legacy repository ID>"; branch = "main" }
  query = "package evidence"
} | ConvertTo-Json -Compress |
  .\\hermes-native.exe --doofus-memory-urne $root
```

Use a quiescent project store or authorized snapshot. The command reads only
`<root>/.doofus/memory/records/<class>/<id>.json`, never the profile store,
journal, advisory manifest, or SQLite. The project ID is required. Every
populated record scope dimension (including repository, workspace, branch,
task, role, or user) must also match the operator-supplied context. There is
no automatic discovery of the active worktree. A matching checksum detects corruption,
not authorship or permission; operate only on the selected, trusted local store.
Store inputs are bounded;
malformed, tampered, linked, or incomplete inputs refuse the preview.

Only accepted or reaffirmed records inside their validity window are
eligible. Quarantined, invalidated, or TTL-bearing records are excluded; this
first adapter does not evaluate live evidence freshness or legacy TTL
semantics. The optional query does deterministic literal term matching.
Hits contain IDs, scores, and recorded authority, not memory text. The graph
retains visible identities and safe relationship metadata only. Edges to
records outside the visible scope are not projected. Existing source IDs
stay stable across repeated previews from the same eligible records.

The implementation follows the plugin's pinned
[authoritative record model](https://github.com/robertheadley/Hermes-Doofus/blob/0278571393b0ae98fd016b67cfd32f66cee986ee/doofus_memory/domain/record.py),
[JSON store](https://github.com/robertheadley/Hermes-Doofus/blob/0278571393b0ae98fd016b67cfd32f66cee986ee/doofus_memory/store/json_store.py),
and [memory projection](https://github.com/robertheadley/Hermes-Doofus/blob/0278571393b0ae98fd016b67cfd32f66cee986ee/doofus_hermes/services/node_projection.py).
The packaged fixture was generated using that Python record implementation
from synthetic values, including its exponent-form confidence checksum.

This does not yet port memory writes, the hash-chained journal/recovery,
cross-source task/session/provenance edges, SQLite FTS, code indexing,
embeddings, or automatic recall inside chat. JSON remains authoritative;
future indexes and URNE views derive from it.
