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
  .\hermes-native.exe --doofus-memory-urne $root
```

Use a quiescent project store or authorized snapshot. By default, the command
reads only `<root>/.doofus/memory/records/<class>/<id>.json`. It does not open
the profile store, journal, advisory manifest, or SQLite. The project ID is required. Every
populated record scope dimension (including repository, workspace, branch,
task, role, or user) must also match the operator-supplied context. There is
no automatic discovery of the active worktree. A matching checksum detects corruption,
not authorship or permission; operate only on the selected, trusted local store.
Store inputs are bounded;
malformed, tampered, linked, or incomplete inputs refuse the preview. A
single LF or CRLF terminator is outside the record checksum.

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

This does not yet port memory writes, writing recovery changes or replaying edges,
automatic cross-source session links, SQLite FTS, code indexing,
embeddings, or automatic recall inside chat. JSON remains authoritative;
future indexes and URNE views derive from it.


## Related memory and task evidence

The same request can include a `neighbors` object, for example
`{"record_id":"known-memory-id","max_hops":2}`. The result adds
`related_memory` with shortest distances and the original directed edges
among the returned memory records. The default is one hop, with a maximum
of three hops and 64 neighbors. An unknown or out-of-scope anchor receives
the same unavailable result. The traversal never widens the supplied scope.

Set `include_task_links` to true and provide an exact `scope.task` to
project connections from task-scoped visible memories to the corresponding
task. The task comes from the selected project's existing
`.doofus/task-ledger.json`, not from memory text. The reader only follows
that task's canonical provenance receipt references. It checks the receipt
hash before attaching the evidence node and does not open arbitrary
evidence paths. The output exposes the identities and typed relationships,
not the task title, raw memory, or receipt contents. Unavailable or
corrupt referenced records fail closed. There is no new task or memory
writer.


## Recall explanations and declared disagreements

Every lexical hit includes `match_explanation`, with the number of distinct
query terms matched in the subject or only in the content. More weight goes
to subject matches. No memory text is returned, and a record's authority
labels are not used as ranking signals or promoted into current instructions.

Set `include_conflicts` to true to get `declared_conflicts`. It returns
visible pairs explicitly connected by legacy `conflicts_with` or
`contradicts` declarations, with the direction of each declaration. It
deduplicates pairs and returns at most 128 in stable ID order. Records
outside the result's scope do not count or appear. These are stored
declarations, not new semantic determinations: the preview neither chooses a
winner nor changes memory or automatically inserts it into chat.


## Optional project journal audit

Set `audit_journal` to true to also verify the project store's existing
`events/events.jsonl`. It must be a quiescent snapshot of the original
writer's canonical project journal. The Rust command checks its sequence,
previous-event links, and both event and payload hashes without changing
any files. LF and Windows CRLF line endings are accepted without relaxing
the canonical event bytes. A broken, truncated-line, or missing journal
refuses the audit.
Other preview requests do not open the journal.

The `journal_audit` field reports only already-visible records. Each is
`matched`, `different_from_recorded_write`, or `no_recorded_write`. A match
compares the record version and checksum against its highest recorded
version. The audit never returns journal content, hidden record IDs, or
writer details. Journal consistency is not authentication or an instruction
source. It does not prove an entire valid suffix wasn't removed without an
external trusted tip, and it does not replay or repair the journal.


## Read-only journal recovery preview

To inspect interrupted record writes, add this to the same request:

```json
{"recovery_preview":{"expected_tip":"sha256:<64 lowercase hexadecimal digits>"}}
```

Supply the exact final event hash from an independently trusted backup or
receipt of the journal being inspected. Do not obtain it from the potentially
damaged snapshot itself. A valid prefix without that exact tip refuses
recovery preview; ordinary audit can still inspect the unanchored prefix.

The result contains up to 128 entries in stable record-ID order, with a
`truncated` flag. `missing_record` and `journal_version_ahead` identify
potential record work after an interrupted write. `same_version_conflict`
requires manual review, not an overwrite. Matching and newer disk records
are not proposed. Scope and recall-eligibility checks apply to the newest
journal version and any existing disk record; an older, less restricted
payload is never substituted. Use an otherwise readable, quiescent project
store layout. A malformed record file still refuses the command.

No files are created, overwritten, or repaired. The preview returns only
IDs and versions, does not populate recall or URNE from the journal, and
does not apply edge events or restore from snapshots. A matching tip anchors
the inspected journal to the caller's supplied checkpoint, not the truth or
authority of any individual memory.


## Scoped memory history

Add `"history":{"record_id":"known-memory-id","limit":8}` to inspect a
currently readable record. `memory_history` contains newest-first journal
metadata: record version, write operation, stored status and update time,
and whether its version and checksum match the current file. The optional
limit defaults to 16 and accepts 1–32. `truncated` reflects only eligible
versions that did not fit; exact duplicate writes are counted once.

History verifies the full journal before returning any rows. Each displayed
version must pass current scope and recall eligibility, match the disk
record's class and exact stored scope, and not be newer than the disk file.
If the latest journal write is no longer eligible for this view, the
history is empty even if an older disk version is still readable. Missing
and out-of-scope anchors fail with the same message.

The history does not expose text, writer identities, raw scope data,
checksums, or pending journal-only versions. For an anchored comparison
with pending record writes use the recovery preview above. History never
restores files or changes the URNE graph.


## Journal-backed recall

Add `"journal_backing":{}` to require an exact match with the latest
journaled **record** write for each otherwise eligible disk memory. The
Rust reader compares version and checksum before search, URNE projection,
neighbors, conflicts, task links, or history. Missing, stale, newer, and
divergent disk copies are omitted without an omitted-ID list or count.
Even with `audit_journal`, the strict view reports backing only for records
that passed the filter. Explicit recovery preview remains a separate
diagnostic and does not put its candidates into recall or the graph.

A corrupt or missing journal fails the request instead of falling back.
Use `"journal_backing":{"expected_tip":"sha256:<64 lowercase hexadecimal digits>"}`
if you have a final event hash from an independently trusted source.
`journal_backing.checkpoint_verified` tells you whether it was checked.
Without a checkpoint, a complete valid suffix could have been removed
without detection. If also requesting recovery, both options must use
the same checkpoint when both specify one.

The mode is optional, read-only, and does not apply standalone journal
edge events, authenticate writers, or grant authority to memory text.
