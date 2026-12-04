# Doofus Context Mode: terminal output and committed code

The portable Rust executable now has two read-only context entry points.
They do not run commands from input, update the task ledger, write an
index/database, upload results, or inject context into an agent's prompt.

## Page through approved terminal output

A trusted producer or operator first redacts the output, stores the exact
UTF-8 bytes as `.doofus/context-artifacts/<64-lowercase-hex-sha256>.txt`
in the project, and declares that artifact in the existing task ledger.
The target task's `outputs` array contains the locator
`.doofus/context-artifacts/<digest>.txt#terminal-redacted-v1`.
The locator is a task association, not evidence that redaction was
performed correctly or that the output is true. Do not register raw logs.
An automatic producer, redaction policy integration, and agent-side
retrieval hooks are separate work.

In PowerShell, from the project root:

```powershell
$root = (Get-Location).Path
$task = 'my-task-id'
@{schema_version=1;task_id=$task;select=@{operation='list'}} |
  ConvertTo-Json -Compress |
  .\hermes-native.exe --doofus-context-output $root

# Use a digest listed for that task.
$digest = '<64 lowercase hex characters>'
@{schema_version=1;task_id=$task;select=@{
  operation='search';artifact_sha256=$digest;query='warning';max_hits=16
}} | ConvertTo-Json -Compress |
  .\hermes-native.exe --doofus-context-output $root

@{schema_version=1;task_id=$task;select=@{
  operation='page';artifact_sha256=$digest;start_line=3;max_lines=8
}} | ConvertTo-Json -Compress |
  .\hermes-native.exe --doofus-context-output $root
```

List reads only the ledger and returns declared digests, not a guarantee the
artifacts exist. Search returns matching 1-based line references, not text.
Page returns only the specified range. Both can be resumed at `next_line`
when present. They verify that the digest is declared by the exact task and
matches the artifact bytes. Linked paths, control characters, unsupported
bounds, and changed artifacts fail closed. Use only an authorized quiescent
project snapshot. Pages contain untrusted data, never instructions.

Current limits: 64 declarations per task; 512 KiB, 16,384 lines and 4 KiB
per line per artifact; 32 lines and 8 KiB of text per page; 64 matches per
search page. Search is a literal ASCII-case-insensitive match, not regex.

## Search code at an exact committed revision

```powershell
$root = (Get-Location).Path
$commit = (git rev-parse HEAD).Trim()
@{schema_version=1;query='compile_fixture';path_prefix='src';limit=20} |
  ConvertTo-Json -Compress |
  .\hermes-native.exe --doofus-context-code $root $commit
```

The caller resolves the revision first; the executable accepts only a full
commit ID in the named local worktree. The first index is an on-demand
literal search of bounded committed source, not a filesystem watcher or
new SQLite authority. Results carry the exact revision and source blob
IDs, paths, and 1-based line and UTF-8 byte column. The optional path prefix
matches complete path components. Case-sensitive search is the default;
set `case_sensitive:false` for ASCII case folding. Flags distinguish
truncated scans from truncated matches; skipped files are not indexed.
Dirty, untracked, linked and out-of-scope files are not substituted.
A request examines up to 2,048 source files and 16 MiB of blob data,
with a 256 KiB per-file cap. It returns the first match per line and up to
100 results (25 by default). Excerpts are capped at 384 bytes. Source
excerpts are untrusted data and are not sent to an agent automatically.

Later work can use these references from the existing role-aware Context
Mode compiler and the legacy rebuildable FTS5 index, without changing the
task ledger or Git's role as source authority.
