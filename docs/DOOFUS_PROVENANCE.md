# Native Doofus provenance: first Rust slice

This is the read-only attribution slice of the original Doofus Hermes plugin. It
starts with evidence, keeps disagreement visible, and never turns an observation
into permission or a completion claim. The native app runs it before opening a
window, without a Gateway, Python, or a model call.

| Legacy behavior | Native implementation | Scope |
| --- | --- | --- |
| [Source header collection](https://github.com/robertheadley/Hermes-Doofus/blob/0278571393b0ae98fd016b67cfd32f66cee986ee/doofus_hermes/services/attribution_collect.py) | `provenance_headers.rs` | SPDX declarations from bounded, caller-supplied source prefixes. No repository walk. |
| [Deterministic attribution conclusion](https://github.com/robertheadley/Hermes-Doofus/blob/0278571393b0ae98fd016b67cfd32f66cee986ee/doofus_hermes/services/attribution_conclusion.py) | `provenance.rs` | Independent detectors, cited observations, conflict preservation, and explicit uncertainty. Not the legacy persisted claim schema. |
| [Policy and ledger](https://github.com/robertheadley/Hermes-Doofus/blob/0278571393b0ae98fd016b67cfd32f66cee986ee/docs/provenance.md) | Not activated | This command does not write a ledger, grant permissions, infer license compliance, or replace an existing plugin decision. |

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
