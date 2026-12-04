# Native Doofus provenance

This ports deterministic attribution from the original Doofus Hermes plugin.
The native commands run before opening a window, without a Gateway, Python,
or a model call. They separate evidence, conclusions, and policy. The optional
completion check is consumed by the existing task-state command; the Rust
commands never write task state or grant permissions.

| Legacy behavior | Native implementation | Scope |
| --- | --- | --- |
| [Source header collection](https://github.com/robertheadley/Hermes-Doofus/blob/0278571393b0ae98fd016b67cfd32f66cee986ee/doofus_hermes/services/attribution_collect.py) | `provenance_headers.rs` | SPDX declarations from bounded, caller-supplied source prefixes. No repository walk. |
| [Deterministic attribution conclusion](https://github.com/robertheadley/Hermes-Doofus/blob/0278571393b0ae98fd016b67cfd32f66cee986ee/doofus_hermes/services/attribution_conclusion.py) | `provenance.rs` | Independent detectors, cited observations, conflict preservation, and explicit uncertainty. Not the legacy persisted claim schema. |
| [Manifest declarations](https://github.com/robertheadley/Hermes-Doofus/blob/0278571393b0ae98fd016b67cfd32f66cee986ee/doofus_hermes/services/attribution_collect.py) | `provenance_manifests.rs` | Project license observations from caller-supplied npm and Composer JSON; no dependency walk. |
| [License and notice observations](https://github.com/robertheadley/Hermes-Doofus/blob/0278571393b0ae98fd016b67cfd32f66cee986ee/doofus_hermes/services/attribution_collect.py) | `provenance_license_files.rs` | A bounded subset of text signatures, plus notice presence without treating a notice as the subject's license. |
| [Policy decisions](https://github.com/robertheadley/Hermes-Doofus/blob/0278571393b0ae98fd016b67cfd32f66cee986ee/doofus_hermes/services/attribution_policy.py) | `provenance_policy.rs` | Opt-in advisory recommendations and evidence-linked obligations. No authorization or completion gate. |
| [Repository collection and durable receipts](https://github.com/robertheadley/Hermes-Doofus/blob/0278571393b0ae98fd016b67cfd32f66cee986ee/docs/provenance.md) | `provenance_scan.rs`, `provenance_receipt.rs` | Exact committed sources and content-addressed artifacts. No import of the historical SQLite store. |
| [Completion check](https://github.com/robertheadley/Hermes-Doofus/blob/0278571393b0ae98fd016b67cfd32f66cee986ee/doofus_hermes/services/attribution_gate.py) | `provenance_gate.rs`; existing task-state adapter | Exact committed change scope and opt-in task enforcement. Not a global gate. |

## Run a read-only report

Supply exactly one JSON request to the portable executable. In PowerShell:

```powershell
Get-Content -Raw .\provenance-input.json | .\hermes-native.exe --doofus-provenance
```

```json
{
  "schema_version": 1,
  "subject_id": "component:example",
  "observations": [
    {
      "id": "ev:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
      "kind": "manifest_declaration",
      "assertion": "license:MIT"
    }
  ],
  "source_prefixes": [
    {
      "source_id": "src/lib.rs",
      "text": "// SPDX-License-Identifier: MIT\n"
    }
  ]
}
```

Only supply observations for the same subject. A manifest declaration plus a
source header can establish `confirmed` within the supplied evidence; repeating
a single detector family establishes at most `supported`. `conflicting` retains
the disagreeing claims and their evidence IDs. `ambiguous` and `unknown` do not
select a license. Confirmation here does not establish compliance, authorship,
or the scope of a license.

The adapter reads at most 1 MiB, evaluates at most 128 observations, and
accepts no more than 4096 bytes per source prefix. It never opens the supplied
source identifier as a file. New header IDs are deterministic, scoped to the
subject and source label, and not aliases for historical Python ledger IDs.
Invalid requests fail without a report. Report data can be captured as evidence;
this slice does not automatically persist it. Follow the existing
[host integration order](DOOFUS_HOST_INTEGRATION.md) for rule reconciliation,
migration, and eventual release gating instead of creating a second authority.

## Supply a real manifest and request an advisory decision

For example, from a project that owns the manifest:

```powershell
$request = @{
  schema_version = 1
  subject_id = "component:my-app"
  manifests = @(@{
    source_id = "package.json"
    format = "package_json"
    text = Get-Content -Raw -Encoding utf8 .\package.json
  })
  evaluate_policy = $true
  policy = @{ review = @("MPL-2.0"); prohibited = @("GPL-3.0-only") }
}
$request | ConvertTo-Json -Depth 8 -Compress | .\hermes-native.exe --doofus-provenance
```

Use `composer_json` for Composer. The command receives text, not a path to
open. Omit `policy` to use the conservative built-in rules when
`evaluate_policy` is true. A supplied policy automatically requests a
recommendation. Existing requests that omit both fields keep the original
report shape. Input policy can specify `prohibited`, `review`,
`obligations`, `default_obligations`, and `notice_required` as structured
JSON, not a path to the legacy YAML. An invalid explicit policy refuses the
report instead of falling back to an accidentally permissive configuration.

The `policy_recommendation` result is advice for the report's subject and
inputs. It distinguishes `allow`, `allow_with_obligations`, `review`, and
`block`, cites the underlying evidence for obligations, and is not an action
approval. Conflicting or unknown evidence still calls for review. The
original policy file, recorded review state, project-wide scanning, and
completion enforcement are outside this command.


The optional `license_documents` array accepts entries with `source_id`,
`kind` (`license_file`, `copying_file`, or `notice_file`), and `text` (at most
32 KiB per document). For example, add this to the PowerShell request above
before converting it to JSON:

```powershell
$request.license_documents = @(@{
  source_id = "LICENSE"
  kind = "license_file"
  text = Get-Content -Raw -Encoding utf8 .\LICENSE
})
```

LICENSE and COPYING files count as one detector family. An unmatched or
mixed license document records presence without choosing a license. NOTICE
records presence only, and retain-notice recommendations cite the observed
notice IDs. Document bodies and unrelated manifest fields are not returned.

## Committed repository scan and completion decision

The same executable can now read selected provenance files from an exact
local Git commit. It scans regular committed npm/Composer manifests and
LICENSE, COPYING, and NOTICE documents, grouped by their containing directory.
It does not read working-tree versions, follow symlinks or submodules, fetch
missing objects, or crawl source files. The single-subject command still
accepts explicit SPDX source prefixes. Exceeding a scan budget refuses the
report rather than silently omitting evidence.

```powershell
$root = (Get-Location).Path
$revision = (git rev-parse HEAD).Trim()
$base = "<full commit ID recorded at the start of the task>"
$receipts = Join-Path $root ".doofus\\provenance-receipts"
New-Item -ItemType Directory -Force $receipts | Out-Null
@{ schema_version = 1; receipt_directory = $receipts } |
  ConvertTo-Json -Compress |
  .\\hermes-native.exe --doofus-provenance-repo $root $revision $base
```

Omit the base for just a scan. With a base, Git must prove that it is an
ancestor and the command derives the changed paths from the two committed
trees, including deletions. The check uses the relevant project/component
reports and refuses missing coverage, prohibitions, reviews, and unresolved
obligations. It returns exit **0** for a passing gate (or scan-only success),
**3** for a blocked gate with a report, and **2** for an invalid or unavailable
check. Exit 0 from a scan without a base is not a completion decision.

Receipts are optional for standalone commands. The named directory must
already exist on a hard-link-capable filesystem and must be controlled by the
caller. Published content is immutable by this writer and named
`<sha256>.json`; repeating identical input reuses the record, corruption is
refused, and the JSON output references the digest. Payloads retain typed
observations, conclusions, and decisions, not full manifest or legal text.
The receipts are not an authorization token or an import of the Python
SQLite ledger. Supersession and obligation-resolution records are not yet
ported. Thus an applicable obligation is still unresolved; there is no
command-line flag to bypass it.

### Existing task ledger integration

A task may opt in through its authoritative `inputs.provenance_gate` field:

```json
{"base_revision":"<exact Git commit at task intake>","policy":{"review":["MPL-2.0"]}}
```

An operator supplies the trusted absolute path to `hermes-native.exe` in
`DOOFUS_PROVENANCE_EXE`. Before writing a configured task's `tested`,
`verified`, or `accepted` transition, the existing task CLI calls the
Rust command, requires committed project changes and the exact Git range, and
records the matching receipt in that task's evidence. A blocked, missing, or
invalid result leaves task state unchanged. This is an opt-in production
path, not a change to task leases, provider permissions, or defaults for
existing tasks. The executable and the configuration in the task ledger must
be under operator control, as with the rest of the task tooling.

The [capability reuse contract](DOOFUS_CAPABILITY_REUSE.md#reuse-and-attribution-are-one-routing-decision)
defines how future routing should consume exact provenance receipts and
preserve open-source credit. This is not yet automatic in the native host.
