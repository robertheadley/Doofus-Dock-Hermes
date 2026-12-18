# Benchmark follow-up — 2026-12-18

These experiments exercise committed backend, Dock and Cuivré source on the
Windows host. Synthetic fixtures are reproducible and bounded. No user
workspace data or physical audio/GPU devices were used. The Dock and Cuivré
task checkouts were left untouched.

## Results

| Owner and gate | Evidence | Interpretation |
| --- | --- | --- |
| Dock UDE, AUD-06 | [Graph receipt](../../benchmarks/native-ude-2026-12-18.json) | At 5,000 nodes, 1,000 scans took 194.836 ms versus 0.009 ms for indexed counts. Building the indexed graph took 78.310 ms versus 56.241 ms and retained 9,997 extra index entries. No production index adopted. |
| Backend planning, AUD-10 | [Before](../../benchmarks/backend-planner-2026-12-18.json), [after](../../benchmarks/backend-planner-after-2026-12-18.json) | At 2, 17 and 65 requirements the pre-fix full compiler took 11.320, 13.671 and 21.594 ms per call. Fixture-cache hits took 0.843, 1.004 and 1.140 ms; alternating misses took 12.269, 15.336 and 23.741 ms. The cache hashes the whole SQLite snapshot and copies output. External policy and filesystem dependencies need complete invalidation before production use. |
| Backend reuse, AUD-12 | [Before](../../benchmarks/backend-planner-2026-12-18.json), [after](../../benchmarks/backend-planner-after-2026-12-18.json) | An injected library failure originally matched the no-needs result. The published fix distinguishes failed, complete and unnecessary analysis and records failures when the ledger is available. Malformed declarations are covered. Planning remains supplementary. |
| Dock workspace, AUD-13 | [Layout receipt](../../benchmarks/native-layout-2026-12-18.json) | Undo p95 was 0.037–0.299 ms over 1 or 8 workspaces with 8 or 64 panels each. One hundred retained snapshot sets shared one root per workspace. Windows working-set and private-commit observations include allocator retention. Active and all-workspace snapshots have different contracts. |
| Dock geometry, AUD-17 | [Layout receipt](../../benchmarks/native-layout-2026-12-18.json) | Forward edge residuals at default tolerance were 0 px for clean bounds, 1.700 px for noisy bounds, 0.316 px for rotated axis-aligned bounds and 0.001 px for degenerate bounds. Ambiguities are recorded. A single axis-aligned frame cannot establish orientation. |
| Native prompt compiler, AUD-20 | [Prompt receipt](../../benchmarks/native-prompt-2026-12-18.json) | At 2, 100 and 500 ledger tasks, full compilation took 0.952, 1.584 and 3.031 ms per call. Content-keyed hits took 0.112, 0.386 and 1.412 ms; alternating misses took 1.081, 2.044 and 4.559 ms. The fixture checks request, policy token and ledger changes. Concurrent file snapshots and production path safety remain open. |
| Backend persistence, AUD-21 | [Before](../../benchmarks/backend-persistence-2026-12-18.json), [after](../../benchmarks/backend-persistence-after-2026-12-18.json) | A real process exit after journal or file write left the index stale after recovery. The published fix reconciles the index from the newest file. All five crash/control boundaries now report a consistent index and a second recovery repairs zero entries. Physical disk write amplification and power loss remain unmeasured. |
| Cuivré offline audio | [Queue receipt](../../benchmarks/cuivre-queue_batch-2026-12-18.json), [callback receipt](../../benchmarks/cuivre-realtime_host-2026-12-18.json) | Stable batch merge and legacy insertion produced matching checksums, with median batch times 2.562 and 81.471 ms respectively. Direct and buffered rendering produced identical PCM for dry and wet cases. These are offline process measurements without a physical device. They do not close AUD-19 or the distinct queue-removal gate AUD-24. |

Native and Dock experiments use debug builds. Cuivré uses release builds.
Timing distributions, source hashes and environment details are in the
receipts. The native prompt and UDE experiments use alternating sample order.
The workspace and geometry tests exercise the pinned Dock source mirrored in
the native vendor tree. The geometry timings are exploratory single samples.
The backend compares five timed batches after warmup and records process CPU.
Its persistence experiment records file-size changes and process I/O counters,
which can undercount writes and include non-disk I/O.

## Provenance and reproduction

The Dock revision is `f9ddc49c9d0336cc26d10b35a917e8f82a32c7da`.
The native base is `50fdc5e04672` with test-only source hashes in each receipt.
The backend planner baseline is `2ba7a6a` and its fix is `4058837`.
The persistence fix is `74acf5c`. Cuivré was archived from committed revision
`de1fda1b91a595f1a67210c02e336f4c5c52c4a3`. Its uncommitted task work
was excluded. Repository licensing and the original research sources are
recorded in [Research](RESEARCH.md). No third-party implementation was copied
into the benchmark code.

Use a new output directory for each run. The backend commands require its
virtual environment and a clean source checkout at the revision being tested.

```powershell
python -B tools/benchmark_audit_followups.py --suite native --output-dir <new-directory>
python -B tools/benchmark_audit_followups.py --suite cuivre --repo <Cuivre-checkout> --revision de1fda1b91a595f1a67210c02e336f4c5c52c4a3 --output-dir <new-directory>
& <backend-venv-python> -B tools/benchmark_backend_audit.py --repo <backend-checkout> --output <new-receipt.json>
& <backend-venv-python> -B tools/benchmark_persistence_audit.py --repo <backend-checkout> --output <new-receipt.json>
```

The remaining gates are AUD-09, AUD-11, AUD-14 through AUD-16, AUD-18,
AUD-19 and AUD-22 through AUD-24. AUD-08 remains an experimental kernel
comparison. Full production integration, device deadlines, GPU recovery,
physical disk counters and real workload distributions require separate
evidence. Canonical owners remain listed in [Implementation](IMPLEMENTATION.md).

## Validation

The native library suite passed 595 tests with 5 ignored. The three new
experiments ran separately. The backend planning and memory suites passed
100 and 58 tests respectively. Both offline Cuivré comparisons passed.
