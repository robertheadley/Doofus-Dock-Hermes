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
The reviewed capture command below can publish an artifact, and the existing
task CLI can attach it without adding verification evidence. An automatic
producer, Vault-integrated redaction, and agent-side retrieval hooks are
separate work.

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

## Find relevant lines across a task's logs

If you don't already know the artifact digest, use `search_task`:

```powershell
@{schema_version=1;task_id=$task;select=@{
  operation='search_task';query='compiler warning';max_hits=20
}} | ConvertTo-Json -Compress |
  .\hermes-native.exe --doofus-context-output $root
```

This builds SQLite FTS5 **in memory** from the exact task's attached and
hash-verified artifacts. It never opens the legacy SQLite file, creates
an on-disk index, or searches a different task. Terms are ordinary words
combined with AND, using FTS5's Unicode tokenizer and BM25 relevance.
SQL/FTS operators supplied as input are not executed. Results give a
digest and 1-based line for the existing `page` operation, not log text.
Pass a returned `next_cursor` as `select.cursor` to continue. Changing
the query or artifact set invalidates the cursor; every page rechecks
artifact integrity. Missing or inconsistent artifacts fail the search
instead of silently dropping results.

A request indexes at most 8 MiB and 65,536 lines across the task's logs
and returns up to 64 results (20 by default). This is transient search of
working output, not a replacement for the legacy durable memory index.

## Assemble a reviewable context packet

Take exact references from `search_task` or your own review and pass them
in priority order. For example:

```powershell
@{schema_version=1;task_id=$task;select=@{
  operation='compile_packet';packet=@{
    role='debugger';anchors=@(@{artifact_sha256=$digest;line=7});surrounding_lines=1
  }
}} | ConvertTo-Json -Compress -Depth 8 |
  .\hermes-native.exe --doofus-context-output $root
```

Every anchor must identify a valid 1-based line in a hash-verified
artifact attached to the exact task. The compiler deduplicates selections
and fits explicitly selected lines first. It only adds nearby lines if
requested (zero to two each side), from anchors that fit. It identifies
which rows were selected and which are surrounding context, with digest
and line references, exact encoded evidence bytes and omission counts.

Budget presets apply to the compact JSON `evidence` array, not the entire
response or a model token estimate. Planner and reviewer have 4,096
bytes, implementer and debugger 6,144, and UI designer 3,072. You can
lower this with `byte_budget` (minimum 128). A request can select up to
24 anchors across at most 8 MiB of verified source. The packet SHA-256
identifies the generated task-bound payload for review; it is not an
approval, signature, or instruction source. A packet contains log text,
is returned only by explicit request, and is never written to disk or
sent to a model by the compiler.

A packet can also include a Code Graph selection at an exact full Git
commit from the same project. In `packet`, add `code_graph` with `revision`
and a normal Code Graph `query`:

```json
{
  "role": "reviewer",
  "anchors": [],
  "code_graph": {
    "revision": "<full Git commit hash>",
    "query": {
      "schema_version": 1,
      "entry_file": "src/app.ts",
      "symbol": "render",
      "direction": "dependencies",
      "follow_imports": true,
      "include_context": true
    }
  }
}
```

Leave `include_context` unset for commit-and-line references only. If set,
the packet carries bounded snippets from the selected functions, not whole
files. The same role budget applies to the combined evidence array:
explicit terminal lines first, Code Graph references and snippets next,
surrounding terminal lines last. If a snippet cannot fit, the compiler
tries its reference alone and counts what it omitted. This remains a
review-only packet: no agent receives it automatically. Code rows are
syntactic candidates, not verification evidence or instructions, and the
packet hash binds the task, revision, query scope, and emitted evidence.

In the desktop app, open the existing **Review** dock pane to find
**Review Context**. **Use current chat project** fills the confirmed local
chat workspace path. Or enter the root yourself. **Pin checked-out commit**
reads its current commit once and fills the full Git hash; the preview then
stays on that commit even if you switch branches or edit files. Enter the
task ID, optionally load an attached terminal log, and select a function. Build the
preview, uncheck rows you do not want, and use **Copy selected context** if
you need the trimmed packet. Source snippets are off by default.

In a writable local chat whose confirmed working directory matches the
reviewed project, **Add to chat draft** appends only checked rows as
editable, untrusted evidence. Existing draft text is preserved; the
normal Send action is still required. Wrong-project, remote, read-only,
and slash-command drafts are not changed by this action. Staged text is
saved by the ordinary session draft store; no separate packet is saved.

## Capture a reviewed terminal artifact

Capture is explicit. Pass only output you are allowed to use, from a
plain/no-color producer. The command redacts common credential markers,
private-key blocks and up to 32 caller-supplied literals by replacing
entire lines. It refuses logs containing terminal control sequences.
**This is not a secret scanner or a guarantee of safe output.** Inspect
the entire local preview for values the rules cannot recognize, and add
literal redactions or remove those parts before publishing. Don't paste a
raw log or preview into a shared chat, and don't pass secrets as shell
arguments.

After preparing a local `$raw` string, use PowerShell 7:

```powershell
$root = (Get-Location).Path
$task = 'my-task-id'
$request = @{schema_version=1; task_id=$task; text=$raw; action=@{operation='preview'}}
$preview = $request | ConvertTo-Json -Compress |
  .\hermes-native.exe --doofus-context-capture $root | ConvertFrom-Json
$preview.result.text
```

Only after reviewing that exact text:

```powershell
New-Item -ItemType Directory -Force .doofus/context-artifacts | Out-Null
$request.action = @{operation='publish';review_sha256=$preview.result.review_sha256}
$published = $request | ConvertTo-Json -Compress |
  .\hermes-native.exe --doofus-context-capture $root | ConvertFrom-Json
python apps/hermes-native/tools/doofus_task.py task update --provider codex --lease-id $lease `
  --task-id $task --state in_progress --terminal-output $published.result.artifact_sha256
```

Use your existing provider, active lease and intended task state. Context
does not qualify as verification evidence or relax any state transition.
Preview does not write. Publish requires the same project path, task and
redacted bytes; it does not update the task ledger. It writes only a
content-addressed redacted copy, on filesystems that support atomic hard
links. Publication refuses a target that is tracked or not ignored by
local Git rules. In other repositories, add `.doofus/context-artifacts/`
to the repository's ignore rules before publishing. The existing task writer
checks the artifact hash and records the association under its normal
lease and mutation lock. A published but unattached artifact is not
listed or readable through Context Mode; the owner can retry the attachment
after addressing its failure. Raw inputs are not automatically captured,
persisted, or sent to a model by either command.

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

### Find Rust definitions

Add `mode='rust_symbols'` to search named Rust definitions (rather than
comments or occurrences of a word in a function body):

```powershell
@{schema_version=1;mode='rust_symbols';query='run';symbol_kind='method';path_prefix='src'} |
  ConvertTo-Json -Compress |
  .\hermes-native.exe --doofus-context-code $root $commit
```

This uses the same exact Git revision and content limits. A result carries
the name, syntactic qualified name, kind, optional name of an implemented
trait, and the committed blob, line and UTF-8 byte column of the identifier.
It covers named modules, functions, methods and associated items, data
types, traits, enum variants, type aliases, constants, statics, and named
macro definitions. `query` matches the qualified name; an empty query
can enumerate within an explicit path prefix. The optional kind filter
uses snake_case names such as `enum_variant` and `associated_type`.

This is parsing, not compilation: it does not expand macros, evaluate
conditional compilation, follow external module ownership, or resolve types
or imports. Qualified names describe the syntax in the
selected file, not guaranteed globally resolved Rust paths. Files that
cannot be parsed within the supported limits are counted as skipped.

### Find written Rust call sites

```powershell
@{schema_version=1;mode='rust_calls';query='run';path_prefix='src'} |
  ConvertTo-Json -Compress |
  .\hermes-native.exe --doofus-context-code $root $commit
```

This searches parsed call expressions, not comments, strings, declarations,
or macro bodies. Returned calls give the committed file, blob, line and
UTF-8 byte column of the callee identifier, and the nearest named
enclosing function when one exists. The optional `enclosing_function`
filter is an exact syntactic name such as `api::Runner::dispatch`. An empty
query requires an explicit path prefix.

The result distinguishes written paths such as `crate::worker::run()`,
qualified syntax such as `<Worker as Service>::run()`, and receiver syntax
such as `worker.run()`. Written paths omit type arguments; a named self
type in qualified syntax is separate. A local function-pointer call like
`callback()` remains an unresolved written name, and unnamed computed
callees are not guessed. This is not a resolved call graph: aliases,
imports, dynamic dispatch, macro-generated calls and active `cfg` are not
resolved. The tool never runs the indexed source.

## Doofus Code Graph: scoped call neighborhoods

A Code Graph query starts at a named function in an explicitly
selected, committed crate root. It includes inline modules by default and
can opt into conventional external modules:

```powershell
$root = (Get-Location).Path
$commit = (git rev-parse HEAD).Trim()
@{schema_version=1;crate_root='src/lib.rs';symbol='storage::save';
  direction='dependencies';max_hops=2;follow_modules=$true;follow_imports=$true;include_context=$true} |
  ConvertTo-Json -Compress |
  .\hermes-native.exe --doofus-code-graph $root $commit
```

Use `dependencies` for outgoing calls, `dependents` for callers that
might be affected by a change, or `both` for the union of those two
traversals. `both` does not bounce between call directions to bring
unrelated sibling functions into scope. Choose 1–4 hops and up to 48
symbols; defaults are two hops and 24 symbols. The command refuses a
missing or ambiguous anchor.

Unique indexed matches for explicit `crate::`, `self::`, and `super::`
calls are **syntax candidates**, not resolved edges from a Rust compiler.
Bare names, trait dispatch, duplicate definitions and unindexed targets
remain unresolved. The command does not evaluate build configuration or
claim control/data-flow slicing.

With `follow_modules:true`, the reader follows only declared conventional
`mod name;` sources (`name.rs` or `name/mod.rs`) at the same exact Git
revision. It supports nested inline and external modules. It does not
read unrelated worktree files, arbitrary `#[path]` targets, or override or
conditional module declarations. Missing or conflicting module paths are
reported, not guessed. Discovery is limited to 24 files, 2 MiB of source,
eight module levels and 512 declarations. `module_scan` reports whether
discovery was incomplete, with up to 32 provenance-bearing diagnostics.

With `follow_imports:true`, a module-level import rooted at `crate::`,
`self::`, or `super::` can also supply a candidate for an otherwise bare
call or an imported module alias. For example,
`use crate::storage::{self as disk, load as open};` can explain
`disk::read()` and `open()`. Call occurrences retain the import
declaration's exact committed provenance as well as the call's own.

The shortcut does not expand globs or macros, chase re-exports, or infer
an import from another module's scope. Conditional imports, conflicting
bindings, or known parameter/local/generic names leave the target
unresolved. A block-local item or statement macro makes import lookup
conservatively unavailable for that function. This is still a syntactic
candidate, not compiler-backed name binding.

The URNE v2 result contains file, function and call-occurrence nodes with
revision, Git blob, line and column. Caller and candidate target both
point to the occurrence, under different edge types, so recursion remains
visible without violating URNE's acyclic projection contract. The caller
and candidate IDs are also present on the occurrence. Boundary and limit
fields distinguish omitted candidates from included unresolved calls.

With `include_context`, selected functions carry an optional preview of
their exact committed definition regions, capped at 768 UTF-8 bytes each
and 4,096 overall. The preview starts with the anchor, stays within the
selected functions, and flags truncation. It is not sent to an agent.
Capability-to-symbol bindings, compiler-backed resolution, test links and
a graph explorer are later work.

### Python

Python uses the same graph query, provenance, URNE projection, and context
budgets. Give it the exact committed entry file:

```powershell
@{schema_version=1;entry_file='doofus_memory/provider.py';symbol='build_context';
  direction='dependencies';max_hops=2;include_context=$true} |
  ConvertTo-Json -Compress |
  .\hermes-native.exe --doofus-code-graph $root $commit
```

The bundled [Tree-sitter Python grammar](https://docs.rs/tree-sitter-python/0.25.0/tree_sitter_python/)
parses source without importing modules, executing Python, or requiring a
Python installation. The first adapter slices undecorated top-level
functions (including async definitions) in one committed file. A bare
name can connect to a uniquely named local definition. A possible
parameter, local or module rebinding, an ambiguous definition, or an
attribute call stays unresolved. A lexical candidate is not proof of a
Python runtime binding.

Set `"follow_imports": true` to follow explicit module-level relative
imports such as `from ..helpers import render as show` to named top-level,
undecorated functions in committed `.py` module files. Import paths must
pass through regular packages with committed `__init__.py` markers,
which the graph does not execute. Import declarations and candidate
definitions retain their own Git location and blob. Imported functions
use `path::name` labels; backward searches only cover the files reachable
from the selected entry. The same 24-file, 2 MiB, eight-hop and 512-binding
discovery limits apply.

Decorators, nested functions, attribute dispatch, wildcard bindings,
absolute imports, namespace packages, `from . import name`, package-level
re-exports and ambiguous module layouts remain unresolved. Python's import
machinery and package initializers are never run. `follow_modules` is for
Rust only.

### JavaScript and TypeScript

Use the same `entry_file` and `symbol` request with a committed
`.js`, `.mjs`, `.cjs`, `.jsx`, `.ts`, `.mts`, `.cts`, or `.tsx` file.
The bundled [JavaScript](https://docs.rs/tree-sitter-javascript/0.25.0/tree_sitter_javascript/)
and [TypeScript/TSX](https://docs.rs/tree-sitter-typescript/0.23.2/tree_sitter_typescript/)
grammars run inside the Rust CLI; neither Node.js nor the TypeScript
compiler is required to query a graph. Supported roots include named
top-level functions and exported functions, plus top-level `const`
bindings to arrow functions or function expressions. TypeScript overload
signatures are not treated as competing implementations.

Direct calls to unique same-file functions are syntax candidates.
Recognized parameter or variable shadowing and dynamic member calls are
left unresolved. Ordinary call expressions inside JSX and TSX are parsed;
component tags do not imply a call edge.

Set `"follow_imports": true` to follow named ES imports (including aliases)
with explicit relative paths and file extensions to directly exported
functions or callable `const` bindings. For example,
`import { render as show } from "../ui/render.tsx"` can link `show()` to
`ui/render.tsx::render`. The graph records the import declaration and
candidate definition with their respective committed Git blobs. Entry-file
symbols keep their bare names; imported files use `path::name` so equal
names stay distinct. A dependents query only searches files reachable from
the selected entry; it does not scan unrelated consumers.

Discovery is bounded to 24 files, 2 MiB, eight import hops and 512 inspected
bindings; `import_scan` reports skipped explicit targets. The adapter does
not resolve extensionless paths, package imports or TypeScript path aliases,
default or namespace imports, type-only bindings, re-exports, CommonJS,
class dispatch, computed callees or bundler/framework behavior. It does not
search the working tree or run JavaScript.

The role-aware Context Mode compiler accepts these references without
changing the task ledger or Git's role as source authority.
